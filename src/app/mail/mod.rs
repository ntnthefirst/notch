//! The app behind the mail page: the accounts, a connection for each
//! while somebody looks, and the messages they bring, in memory only.
//!
//! What the run loop does with it, all on the thread of the window:
//!
//! - It makes one with [`MailApp::start`]. The `wake` it gives is called
//!   on another thread; on that the loop calls [`MailApp::take_in`].
//! - [`MailApp::set_wanted`] says whether somebody looks. Without that
//!   there is no connection and no thread, a minute later.
//! - [`MailApp::due`] gives the next moment [`MailApp::tick`] has to be
//!   called at, for a next attempt or to let go.
//!
//! The time here is that of the app, in milliseconds. Nothing of a
//! message goes to the disk, to a log or to an AI tool.

mod inbox;
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;
mod worker;

use std::sync::Arc;

use crate::mail::MailKey;
use crate::mail::account::{Accounts, Entry, NotAdded, Standing, Wish};
use crate::mail::imap::Ask;
use crate::mail::port::Dial;
use crate::pages::mail::{Listed, MailEffect, MailModel, Opened, State};
use crate::pages::{Effect, Link};
use crate::storage::DataDir;
use crate::theme::mail::LINGER_MS;
use inbox::Inbox;
use worker::{Letterbox, Told, Wake, Worker};

pub struct MailApp {
    accounts: Accounts,
    dial: Arc<dyn Dial>,
    wake: Wake,
    inboxes: Vec<Inbox>,
    /// The messages of all inboxes, in the order they show.
    messages: Vec<Listed>,
    open: Option<MailKey>,
    /// Somebody looks.
    wanted: bool,
    /// Until when the connections stay without anyone looking.
    until: u64,
    runs: u64,
    /// Where the connections leave what they have to tell.
    news: Arc<Letterbox>,
}

impl MailApp {
    /// Reads which accounts there are. Connects to none of them yet.
    pub fn start(data: DataDir, dial: Arc<dyn Dial>, wake: Wake) -> Self {
        let accounts = Accounts::load(data);
        Self {
            inboxes: accounts
                .list()
                .iter()
                .map(|one| Inbox::new(one.id))
                .collect(),
            accounts,
            dial,
            wake,
            messages: Vec::new(),
            open: None,
            wanted: false,
            until: 0,
            runs: 0,
            news: Arc::default(),
        }
    }

    /// The accounts, for the window with the settings.
    pub fn entries(&self) -> Vec<Entry> {
        let both = self.accounts.list().iter().zip(&self.inboxes);
        let entry = both.map(|(account, inbox)| Entry {
            id: account.id,
            provider: account.provider,
            address: account.address.clone(),
            standing: inbox.standing,
        });
        entry.collect()
    }

    /// What the page shows, or `None` without an account.
    pub fn model(&self) -> Option<MailModel<'_>> {
        if self.inboxes.is_empty() {
            return None;
        }
        let open = self.open.map(|key| (key, self.opened(key)));
        let account = self.open.and_then(|key| self.accounts.get(key.account));
        let several = self.inboxes.len() > 1;
        Some(MailModel {
            messages: &self.messages,
            open,
            account: account.filter(|_| several).map(|one| one.address.as_str()),
            has_web: account.is_some_and(|one| one.page_of("").is_some()),
            state: self.state(),
        })
    }

    fn opened(&self, key: MailKey) -> Opened<'_> {
        let inbox = self.inboxes.iter().find(|inbox| inbox.id == key.account);
        match inbox.and_then(|inbox| inbox.body(key.uid)) {
            None => Opened::Coming,
            Some(None) => Opened::Gone,
            Some(Some(body)) => Opened::Text(body),
        }
    }

    fn state(&self) -> State {
        let standing = || self.inboxes.iter().map(|inbox| inbox.standing);
        let failure = standing().find_map(|standing| match standing {
            Standing::Failed(why) => Some(why),
            _ => None,
        });
        match failure {
            Some(why) => State::Failed(why),
            None if standing().all(|one| one == Standing::Connected) => State::Ready,
            None => State::Coming,
        }
    }

    /// Adds or removes an account.
    pub fn wish(&mut self, wish: &Wish, now: u64) -> Result<(), NotAdded> {
        match wish {
            Wish::Add(entered) => {
                self.accounts.add(entered)?;
                // Whether the password is right is for the server to say.
                self.until = now.saturating_add(LINGER_MS);
            }
            Wish::Remove(id) => self.accounts.remove(*id)?,
        }
        let accounts = self.accounts.list();
        let mut old = std::mem::take(&mut self.inboxes);
        let same = accounts.iter().map(|account| {
            let at = old.iter().position(|inbox| inbox.id == account.id);
            at.map_or_else(|| Inbox::new(account.id), |at| old.swap_remove(at))
        });
        self.inboxes = same.collect();
        self.sort();
        self.connect(now);
        Ok(())
    }

    /// Whether somebody looks at the mail, or it is to be kept up to date
    /// in the background. Returns whether something changed on the page.
    pub fn set_wanted(&mut self, wanted: bool, now: u64) -> bool {
        if wanted == self.wanted {
            return false;
        }
        self.wanted = wanted;
        if wanted {
            self.sort();
            self.connect(now);
        } else {
            self.until = now.saturating_add(LINGER_MS);
        }
        true
    }

    /// Does what the page asked. Returns what that asks for in turn.
    pub fn carry_out(&mut self, effect: MailEffect, now: u64) -> Option<Effect> {
        match effect {
            MailEffect::Open(key) => {
                self.open = Some(key);
                self.fetch_open();
            }
            MailEffect::Seen(key) => {
                let inbox = self.inbox_mut(key.account)?;
                inbox.worker.as_ref()?.ask(Ask::Seen(key.uid));
                // The next list says so if the server thinks otherwise.
                self.mark_read(key);
            }
            MailEffect::Web(key) => {
                let listed = self.messages.iter().find(|one| one.key == key)?;
                let account = self.accounts.get(key.account)?;
                let page = account.page_of(&listed.summary.message_id)?;
                return Link::parse(&page).map(Effect::OpenLink);
            }
            MailEffect::Again => {
                self.inboxes.iter_mut().for_each(Inbox::forgive);
                self.connect(now);
            }
        }
        None
    }

    /// Takes in what the connections tell. Returns whether anything
    /// changed.
    pub fn take_in(&mut self, now: u64) -> bool {
        let mut fresh = false;
        for (run, told) in self.news.empty() {
            let inbox = self.inboxes.iter_mut();
            // A connection that was left may still have said something.
            let Some(inbox) = inbox
                .into_iter()
                .find(|inbox| inbox.run == run && inbox.worker.is_some())
            else {
                continue;
            };
            fresh = true;
            let account = inbox.id;
            match told {
                Told::Listed(list) => {
                    inbox.listed(list);
                    self.refresh();
                    self.fetch_open();
                }
                Told::Message(uid, body) => inbox.keep(uid, body),
                Told::Seen(uid) => self.mark_read(MailKey { account, uid }),
                Told::Left(why) => inbox.left(why, now),
            }
        }
        fresh
    }

    /// The next moment there is something to do.
    pub fn due(&self) -> Option<u64> {
        if !self.wanted {
            let open = self.inboxes.iter().any(|inbox| inbox.worker.is_some());
            return open.then_some(self.until);
        }
        self.inboxes.iter().filter_map(|inbox| inbox.again).min()
    }

    /// That moment has come. Returns whether the page changed.
    pub fn tick(&mut self, now: u64) -> bool {
        if self.wanted {
            return self.connect(now);
        }
        if now >= self.until {
            self.inboxes.iter_mut().for_each(Inbox::rest);
            self.open = None;
        }
        false
    }

    /// The PC was asleep. The connections are gone, though nobody told.
    pub fn awake(&mut self, now: u64) {
        for inbox in &mut self.inboxes {
            inbox.worker = None;
            inbox.forgive();
        }
        self.connect(now);
    }

    /// Connects the accounts that are not, when somebody looks.
    fn connect(&mut self, now: u64) -> bool {
        if !self.wanted && now >= self.until {
            return false;
        }
        let mut began = false;
        for inbox in &mut self.inboxes {
            let account = self.accounts.get(inbox.id).filter(|_| inbox.may_start(now));
            let Some(account) = account.cloned() else {
                continue;
            };
            self.runs += 1;
            let (dial, tell) = (Arc::clone(&self.dial), Arc::downgrade(&self.news));
            let wake = Arc::clone(&self.wake);
            inbox.worker = Worker::start(account, dial, self.runs, tell, wake);
            inbox.run = self.runs;
            inbox.again = None;
            inbox.standing = Standing::Connecting;
            if inbox.worker.is_none() {
                inbox.left(crate::mail::Failure::Unreachable, now);
            }
            began = true;
        }
        began
    }

    /// Asks for the text of the open message when it is not here.
    fn fetch_open(&mut self) {
        let Some(key) = self.open else {
            return;
        };
        let Some(inbox) = self.inbox_mut(key.account) else {
            return;
        };
        let listed = inbox.list.iter().any(|message| message.uid == key.uid);
        if inbox.body(key.uid).is_some() {
            return;
        }
        if !listed {
            inbox.keep(key.uid, None);
        } else if let Some(worker) = &inbox.worker {
            worker.ask(Ask::Read(key.uid));
        }
    }

    fn inbox_mut(&mut self, account: u32) -> Option<&mut Inbox> {
        self.inboxes.iter_mut().find(|inbox| inbox.id == account)
    }

    fn mark_read(&mut self, key: MailKey) {
        let inbox = self.inbox_mut(key.account);
        if let Some(message) = inbox.and_then(|inbox| inbox.message_mut(key.uid)) {
            message.unread = false;
        }
        if let Some(listed) = self.messages.iter_mut().find(|one| one.key == key) {
            listed.summary.unread = false;
        }
    }

    /// Puts the messages in order: unread first, and the newest first.
    fn sort(&mut self) {
        let listed = self.inboxes.iter().flat_map(|inbox| {
            inbox.list.iter().map(|summary| Listed {
                key: MailKey {
                    account: inbox.id,
                    uid: summary.uid,
                },
                summary: summary.clone(),
            })
        });
        let order = |one: &Listed| {
            let summary = &one.summary;
            (summary.unread, summary.received, one.key.uid)
        };
        self.messages = arranged(listed.collect(), &|one, other| order(one) > order(other));
    }

    /// As [`MailApp::sort`], but while nothing new came every message
    /// stays where it is: one that was just read does not jump away.
    fn refresh(&mut self) {
        let old: Vec<MailKey> = self.messages.iter().map(|one| one.key).collect();
        self.sort();
        let place = |one: &Listed| old.iter().position(|key| *key == one.key);
        if self.messages.iter().all(|one| place(one).is_some()) {
            let messages = std::mem::take(&mut self.messages);
            self.messages = arranged(messages, &|one, other| place(one) < place(other));
        }
    }
}

/// The messages with each one behind all that go `before` it. There are a
/// few hundred at most, nearly in order already, and this takes a tenth of
/// the room in the program that the sort of the library does.
fn arranged(messages: Vec<Listed>, before: &dyn Fn(&Listed, &Listed) -> bool) -> Vec<Listed> {
    let mut sorted: Vec<Listed> = Vec::with_capacity(messages.len());
    for message in messages {
        let last = sorted.iter().rposition(|other| !before(&message, other));
        sorted.insert(last.map_or(0, |at| at + 1), message);
    }
    sorted
}
