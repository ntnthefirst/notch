//! What the settings window does with the accounts.

use crate::accounts::saved::{Account, MAX_ACCOUNTS};
use crate::accounts::secret::MAX_USER_BYTES;
use crate::accounts::worker::Job as Work;
use crate::accounts::{Credential, Provider, Secret};
use crate::app::calendar::Calendars;
use crate::app::calendar::desk::Job;
use crate::calendar::clock::Clock;
use crate::calendar::date::{DateTime, Timestamp};
use crate::calendar::sync::Failure;
use crate::storage::fingerprint;
use crate::strings::Text;

use super::{Joining, Online, ids};

/// What the user wants of an account.
#[derive(Clone, PartialEq, Eq)]
pub enum AccountAct {
    Add {
        provider: Provider,
        server: String,
        user: String,
        secret: Secret,
    },
    /// Never mind the one that is being added.
    Cancel,
    /// Another password for this account.
    Renew(u32, Secret),
    /// Out of Notch, with everything kept of it. Nothing changes on the
    /// server.
    Remove(u32),
    /// Show this calendar or not.
    Switch(u64, bool),
    /// New events go to this calendar, or stay in Notch.
    Target(Option<u32>),
}

/// Without who it is about.
impl std::fmt::Debug for AccountAct {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Add { provider, .. } => write!(f, "Add({provider:?})"),
            Self::Cancel => f.write_str("Cancel"),
            Self::Renew(id, _) => write!(f, "Renew({id})"),
            Self::Remove(id) => write!(f, "Remove({id})"),
            Self::Switch(_, on) => write!(f, "Switch({on})"),
            Self::Target(target) => write!(f, "Target({target:?})"),
        }
    }
}

/// How an account stands, for the settings window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountState {
    Busy,
    /// When it was last brought up to date, on the clock of the user.
    /// `None` when that was not yet done since the app started.
    Fresh(Option<DateTime>),
    Failed(Failure),
}

#[derive(Clone, PartialEq, Eq)]
pub struct AccountEntry {
    pub id: u32,
    pub provider: Provider,
    pub user: String,
    pub state: AccountState,
    pub calendars: Vec<LinkedEntry>,
}

/// Without who it belongs to.
impl std::fmt::Debug for AccountEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountEntry")
            .field("id", &self.id)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct LinkedEntry {
    /// Stays the same for as long as it is the same calendar.
    pub key: u64,
    pub name: String,
    pub colour: u8,
    pub writable: bool,
    /// Its number among the calendars while it is on.
    pub calendar: Option<u32>,
    /// New events go to it.
    pub is_target: bool,
}

/// How adding an account stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JoinState {
    #[default]
    Idle,
    Busy,
    Failed(Failure),
}

impl Online {
    /// The user gave a calendar another name or colour.
    pub(in crate::app::calendar) fn restyle(&mut self, id: u32, name: &str, colour: u8) {
        if let Some(linked) = self.linked_mut(id) {
            name.clone_into(&mut linked.name);
            linked.colour = colour;
        }
    }
}

impl Calendars {
    pub fn joining(&self) -> JoinState {
        if self.online.joining.is_some() {
            JoinState::Busy
        } else {
            self.online
                .refused
                .map_or(JoinState::Idle, JoinState::Failed)
        }
    }

    /// The accounts and their calendars. The password stays here.
    pub fn accounts(&self) -> Vec<AccountEntry> {
        let accounts = self.online.accounts.all.iter();
        let entries = accounts.map(|account| AccountEntry {
            id: account.id,
            provider: account.provider,
            user: account.user.clone(),
            state: self.state_of(account),
            calendars: self.calendars_of(account),
        });
        entries.collect()
    }

    fn state_of(&self, account: &Account) -> AccountState {
        let Some(state) = self.online.states.get(&account.id) else {
            return AccountState::Fresh(None);
        };
        if state.feed.busy {
            return AccountState::Busy;
        }
        if let Some(failure) = state.failure {
            return AccountState::Failed(failure);
        }
        let clock = Clock::new(&*self.zones, &self.zone_name);
        let fetched = state.feed.fetched;
        AccountState::Fresh(fetched.map(|at| clock.local(at)))
    }

    fn calendars_of(&self, account: &Account) -> Vec<LinkedEntry> {
        let calendars = account.calendars.iter().map(|linked| LinkedEntry {
            key: fingerprint(linked.url.as_bytes()),
            name: linked.name.clone(),
            colour: linked.colour,
            writable: linked.writable,
            calendar: linked.calendar,
            is_target: linked.calendar.is_some() && linked.calendar == self.online.accounts.target,
        });
        calendars.collect()
    }

    /// Carries out what the user wants of an account. What is to be told
    /// right away comes back; the rest shows in [`Calendars::accounts`].
    pub fn manage(&mut self, act: AccountAct) -> Result<(), Text> {
        let now = self.wall.instant();
        if !self.is_loaded || self.is_locked {
            return Err(Text::CalendarFileUnreadable);
        }
        match act {
            AccountAct::Add {
                provider,
                server,
                user,
                secret,
            } => self.join(provider, &server, user, secret)?,
            AccountAct::Cancel => {
                self.online.joining = None;
                self.online.refused = None;
            }
            AccountAct::Renew(id, secret) => {
                let mut all = self.online.accounts.all.iter_mut();
                if let Some(account) = all.find(|account| account.id == id) {
                    account.secret = Some(secret);
                    self.online.ask(id);
                    self.save_accounts();
                }
            }
            AccountAct::Remove(id) => self.leave(id, now),
            AccountAct::Switch(key, on) => return self.switch(key, on, now),
            AccountAct::Target(target) => {
                self.online.accounts.target = target.filter(|id| self.online.writes(*id));
                self.save_accounts();
            }
        }
        Ok(())
    }

    /// Asks the server for the calendars of a new account. It is there once
    /// the server answered.
    fn join(
        &mut self,
        provider: Provider,
        server: &str,
        user: String,
        secret: Secret,
    ) -> Result<(), Text> {
        let user = user.trim().to_owned();
        let server = provider
            .server(server)
            .map_err(|_| Text::AccountBadServer)?;
        // The name and the password are sent as one, with a colon between.
        if user.is_empty() || user.len() > MAX_USER_BYTES || user.contains(':') {
            return Err(Text::AccountBadUser);
        }
        let all = &self.online.accounts.all;
        if all.len() >= MAX_ACCOUNTS {
            return Err(Text::AccountTooMany);
        }
        let same = |known: &&Account| known.server == server.as_str() && known.user == user;
        if all.iter().find(same).is_some() {
            return Err(Text::AccountTwice);
        }
        let highest = all.iter().map(|account| account.id).max().unwrap_or(0);
        let account = Account {
            id: highest.saturating_add(1),
            provider,
            server: server.as_str().to_owned(),
            user: user.clone(),
            secret: Some(secret.clone()),
            calendars: Vec::new(),
        };
        let job = Work {
            account: account.id,
            ticket: 0,
            provider,
            server,
            user,
            credential: Credential::Password(secret),
            home: None,
            calendars: Vec::new(),
            today: self.wall.local.date(),
            held: None,
        };
        let ticket = self.online.send(job).ok_or(Text::CalendarSyncFailed)?;
        self.online.refused = None;
        self.online.joining = Some(Joining { account, ticket });
        Ok(())
    }

    fn leave(&mut self, id: u32, now: Timestamp) {
        let all = &mut self.online.accounts.all;
        let Some(at) = all.iter().position(|account| account.id == id) else {
            return;
        };
        let account = all.remove(at);
        for calendar in ids(&account) {
            self.take_off(calendar, now);
        }
        self.online.states.remove(&id);
        self.save_accounts();
    }

    fn switch(&mut self, key: u64, on: bool, now: Timestamp) -> Result<(), Text> {
        let place = |account: &Account| {
            let mut all = account.calendars.iter();
            all.position(|linked| fingerprint(linked.url.as_bytes()) == key)
        };
        let accounts = self.online.accounts.all.iter().enumerate();
        let mut found = accounts.filter_map(|(at, account)| Some((at, place(account)?)));
        let Some((at, which)) = found.next() else {
            return Ok(());
        };
        let linked = self.online.accounts.all[at].calendars[which].clone();
        let calendar = match linked.calendar {
            Some(calendar) if !on => {
                self.take_off(calendar, now);
                None
            }
            None if on => Some(self.put_on(&linked).ok_or(Text::CalendarTooMany)?),
            same => same,
        };
        let account = &mut self.online.accounts.all[at];
        account.calendars[which].calendar = calendar;
        let id = account.id;
        if on {
            self.online.ask(id);
        }
        self.save_accounts();
        Ok(())
    }

    /// Takes a calendar out of the app. What the user wrote in it and the
    /// server does not have stays as events of their own.
    fn take_off(&mut self, calendar: u32, now: Timestamp) {
        if let Some(kept) = self.online.shelves.remove(&calendar) {
            self.rescue(kept.shelf.unsent(), now);
        }
        // Whatever the store says, it is gone from there.
        let _ = std::sync::Arc::make_mut(&mut self.store).unsubscribe(calendar);
        self.failures.remove(&calendar);
        if self.online.accounts.target == Some(calendar) {
            self.online.accounts.target = None;
        }
        self.desk.send(Job::ForgetShelf(calendar));
    }
}
