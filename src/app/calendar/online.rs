//! The accounts of the user while the app runs: when each is brought up to
//! date, and what came of it. The thread that talks to the servers is only
//! there once there is an account.

mod arrive;
mod edit;
mod manage;

pub use manage::{AccountAct, AccountEntry, AccountState, JoinState, LinkedEntry};

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{Calendars, desk};
use crate::accounts::Credential;
use crate::accounts::saved::{Account, Accounts, Linked};
use crate::accounts::shelf::Shelf;
use crate::accounts::worker::{Copy, Done, Job, Worker};
use crate::calendar::date::{Date, Timestamp};
use crate::calendar::sync::{Due, Failure, FeedState, due, wake};
use crate::net::{Fetcher, HttpsUrl, Purpose};

/// A calendar that is on.
struct Kept {
    shelf: Arc<Shelf>,
    /// The last job that was given out before this calendar was put on. What
    /// comes of that one or an earlier one is about another calendar.
    since: u64,
}

/// How an account stands.
#[derive(Default)]
struct State {
    feed: FeedState,
    ticket: u64,
    /// Where its calendars are, once that was found out.
    home: Option<HttpsUrl>,
    failure: Option<Failure>,
}

/// An account that is being added.
struct Joining {
    account: Account,
    ticket: u64,
}

pub(super) struct Online {
    accounts: Accounts,
    shelves: BTreeMap<u32, Kept>,
    states: BTreeMap<u32, State>,
    joining: Option<Joining>,
    /// Why the last account that was to be added was not.
    refused: Option<Failure>,
    /// The calendar and the path of an event that was deleted a moment ago.
    held: Option<(u32, String)>,
    tickets: u64,
    worker: Option<Worker>,
    network: Arc<dyn Fetcher + Send + Sync>,
    notify: Arc<dyn Fn() + Send + Sync>,
}

impl Online {
    pub(super) fn new(
        network: Arc<dyn Fetcher + Send + Sync>,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            accounts: Accounts::default(),
            shelves: BTreeMap::new(),
            states: BTreeMap::new(),
            joining: None,
            refused: None,
            held: None,
            tickets: 0,
            worker: None,
            network,
            notify,
        }
    }

    /// Takes over what was on disk.
    pub(super) fn fill(&mut self, loaded: desk::Online) {
        self.accounts = loaded.accounts;
        // One by one: collecting into a map brings a sort along for each.
        self.states.clear();
        for account in &self.accounts.all {
            self.states.insert(account.id, State::default());
        }
        let since = self.tickets;
        self.shelves.clear();
        for (id, shelf) in loaded.shelves {
            let shelf = Arc::new(shelf);
            self.shelves.insert(id, Kept { shelf, since });
        }
    }

    /// Whether a calendar belongs to an account.
    pub(super) fn has(&self, calendar: u32) -> bool {
        self.accounts.linked(calendar).is_some()
    }

    /// Whether events in a calendar can be changed.
    pub(super) fn writes(&self, calendar: u32) -> bool {
        let linked = self.accounts.linked(calendar);
        linked.is_some_and(|linked| linked.writable)
    }

    fn account_of(&self, calendar: u32) -> Option<&Account> {
        let mut all = self.accounts.all.iter();
        all.find(|account| ids(account).any(|id| id == calendar))
    }

    /// How fetching a calendar stands: as its account does.
    pub(super) fn feed_of(&self, calendar: u32) -> Option<&FeedState> {
        let account = self.account_of(calendar)?;
        self.states.get(&account.id).map(|state| &state.feed)
    }

    fn linked_mut(&mut self, calendar: u32) -> Option<&mut Linked> {
        let accounts = self.accounts.all.iter_mut();
        let mut all = accounts.flat_map(|account| &mut account.calendars);
        all.find(|linked| linked.calendar == Some(calendar))
    }

    /// The user wants this account brought up to date.
    fn ask(&mut self, account: u32) {
        if let Some(state) = self.states.get_mut(&account) {
            state.feed.asked = true;
        }
    }

    pub(super) fn ask_all(&mut self) {
        for state in self.states.values_mut() {
            state.feed.asked = true;
        }
    }

    /// Asks for the account a calendar belongs to.
    fn ask_for(&mut self, calendar: u32) {
        if let Some(account) = self.account_of(calendar).map(|account| account.id) {
            self.ask(account);
        }
    }

    /// Starts what is due, and gives the moment to call this again.
    pub(super) fn run(&mut self, now: Timestamp, today: Date, saving: bool) -> Option<Timestamp> {
        for at in 0..self.accounts.all.len() {
            let account = &self.accounts.all[at];
            let Some(state) = self.states.get(&account.id) else {
                continue;
            };
            if !is_followed(account, state) || due(&state.feed, now, saving) != Due::Now {
                continue;
            }
            let id = account.id;
            let job = self.job(at, today);
            let sent = match job {
                Some(job) => self.send(job).ok_or(Failure::Other),
                None => Err(Failure::SignIn),
            };
            let Some(state) = self.states.get_mut(&id) else {
                continue;
            };
            state.feed.tried = Some(now);
            // What the user asks from here on is for the next time.
            state.feed.asked = false;
            match sent {
                Ok(ticket) => {
                    state.feed.busy = true;
                    state.ticket = ticket;
                }
                Err(failure) => {
                    state.feed.failures = state.feed.failures.saturating_add(1);
                    state.failure = Some(failure);
                }
            }
        }
        let accounts = self.accounts.all.iter();
        let followed = accounts.filter_map(|account| {
            let state = self.states.get(&account.id)?;
            is_followed(account, state).then_some(&state.feed)
        });
        wake(followed, now, saving)
    }

    /// What the thread needs to bring the account at this place up to date.
    /// `None` when its password is not known.
    fn job(&self, at: usize, today: Date) -> Option<Job> {
        let account = self.accounts.all.get(at)?;
        let calendars = account.calendars.iter().filter_map(|linked| {
            let calendar = linked.calendar?;
            Some(Copy {
                calendar,
                url: linked.url.clone(),
                shelf: Arc::clone(&self.shelves.get(&calendar)?.shelf),
            })
        });
        Some(Job {
            account: account.id,
            ticket: 0,
            provider: account.provider,
            server: HttpsUrl::parse(&account.server, Purpose::Source).ok()?,
            user: account.user.clone(),
            credential: Credential::Password(account.secret.clone()?),
            home: self.states.get(&account.id)?.home.clone(),
            calendars: calendars.collect(),
            today,
            held: self.held.clone(),
        })
    }

    /// Hands a job to the thread, and gives its number.
    fn send(&mut self, job: Job) -> Option<u64> {
        if self.worker.is_none() {
            let (network, notify) = (Arc::clone(&self.network), Arc::clone(&self.notify));
            self.worker = Worker::start(network, notify).ok();
        }
        self.tickets += 1;
        let ticket = self.tickets;
        let sent = self.worker.as_ref()?.send(Job { ticket, ..job });
        sent.then_some(ticket)
    }

    fn take(&self) -> Vec<Done> {
        self.worker.as_ref().map(Worker::take).unwrap_or_default()
    }
}

/// The numbers of the calendars of an account that are on.
fn ids(account: &Account) -> impl Iterator<Item = u32> {
    let calendars = account.calendars.iter();
    calendars.filter_map(|linked| linked.calendar)
}

/// Whether an account is brought up to date by itself. Not when nothing of
/// it is shown, and not while its password is wrong: asking again with that
/// one gets the user locked out.
fn is_followed(account: &Account, state: &State) -> bool {
    let refused = state.failure == Some(Failure::SignIn);
    state.feed.asked || state.feed.busy || (!refused && ids(account).next().is_some())
}

impl Calendars {
    /// Keeps the event that was deleted last from going to the server for as
    /// long as it can be put back. After that it goes right away.
    pub(super) fn hold(&mut self) {
        let place = self.undo.as_ref().and_then(|undo| undo.online.as_ref());
        let held = place.map(|place| (place.calendar, place.href.clone()));
        if held == self.online.held {
            return;
        }
        if let Some((calendar, _)) = std::mem::replace(&mut self.online.held, held) {
            self.online.ask_for(calendar);
        }
    }
}
