//! The calendars that are kept up to date, for the owner of the store.

use std::collections::BTreeMap;

use super::outcome::{Settled, settle};
use super::policy::{Due, FeedState, due, wake};
use super::worker::{Job, Worker};
use crate::calendar::date::Timestamp;
use crate::calendar::store::Store;
use crate::platform::protect::SecretLink;

struct Entry {
    link: SecretLink,
    state: FeedState,
    /// The number of the fetch that is on its way, to tell its result
    /// from that of an earlier fetch for the same calendar number.
    ticket: u64,
}

/// What became of one fetch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub calendar: u32,
    pub settled: Settled,
}

/// Keeps calendars up to date through a [`Worker`]. Only the links handed
/// to [`Feeds::add`] are ever fetched.
pub struct Feeds {
    worker: Worker,
    feeds: BTreeMap<u32, Entry>,
    tickets: u64,
}

impl Feeds {
    pub fn new(worker: Worker) -> Self {
        Self {
            worker,
            feeds: BTreeMap::new(),
            tickets: 0,
        }
    }

    /// Starts keeping a calendar up to date, or gives it another link.
    /// Either way it counts as never fetched.
    pub fn add(&mut self, calendar: u32, link: SecretLink) {
        let entry = Entry {
            link,
            state: FeedState::default(),
            ticket: 0,
        };
        self.feeds.insert(calendar, entry);
    }

    /// Stops keeping a calendar up to date. A fetch that is on its way
    /// for it comes to nothing.
    pub fn remove(&mut self, calendar: u32) {
        self.feeds.remove(&calendar);
    }

    pub fn state(&self, calendar: u32) -> Option<&FeedState> {
        self.feeds.get(&calendar).map(|entry| &entry.state)
    }

    /// The user wants this calendar refreshed: the next [`Feeds::run`]
    /// fetches it, whatever the policy says otherwise.
    pub fn ask(&mut self, calendar: u32) {
        if let Some(entry) = self.feeds.get_mut(&calendar) {
            entry.state.asked = true;
        }
    }

    /// The user wants every calendar refreshed.
    pub fn ask_all(&mut self) {
        for entry in self.feeds.values_mut() {
            entry.state.asked = true;
        }
    }

    /// Starts the fetches that are due and gives the moment to call this
    /// again: the one value to set a timer for. `None` means there is
    /// nothing to wait for but the fetches on their way, or the end of
    /// battery saving, which `saving` reports.
    pub fn run(&mut self, now: Timestamp, saving: bool) -> Option<Timestamp> {
        for (calendar, entry) in &mut self.feeds {
            if due(&entry.state, now, saving) != Due::Now {
                continue;
            }
            self.tickets += 1;
            let job = Job {
                calendar: *calendar,
                ticket: self.tickets,
                link: entry.link.clone(),
                etag: entry.state.etag.clone(),
                modified: entry.state.modified.clone(),
            };
            entry.state.tried = Some(now);
            if self.worker.send(job) {
                entry.ticket = self.tickets;
                entry.state.busy = true;
            } else {
                // Without a worker this counts as a failed try, so the
                // policy does not ask again right away.
                entry.state.asked = false;
                entry.state.failures = entry.state.failures.saturating_add(1);
            }
        }
        wake(self.feeds.values().map(|entry| &entry.state), now, saving)
    }

    /// Picks up the fetches that ended and puts what they brought in the
    /// store. Call this when the worker says something is done, and
    /// [`Feeds::run`] after it for the next moment to wake at.
    pub fn collect(&mut self, store: &mut Store, now: Timestamp) -> Vec<Report> {
        let mut reports = Vec::new();
        for done in self.worker.take() {
            let Some(entry) = self.feeds.get_mut(&done.calendar) else {
                continue;
            };
            if !entry.state.busy || entry.ticket != done.ticket {
                continue;
            }
            let settled = settle(&mut entry.state, store, done.calendar, done.outcome, now);
            if settled == Settled::Removed {
                self.feeds.remove(&done.calendar);
            }
            reports.push(Report {
                calendar: done.calendar,
                settled,
            });
        }
        reports
    }

    /// Stops the worker and waits until its thread has ended.
    pub fn finish(self) {
        self.worker.finish();
    }
}
