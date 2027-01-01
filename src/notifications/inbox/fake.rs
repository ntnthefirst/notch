//! An inbox that exists only in memory, for tests and for the test
//! profile. A script says what is in it, whether the user allows reading
//! it, and when Windows reports a change.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{Inbox, OnAnswer, OnLook, OnUpdate, Shows, look_at};
use crate::notifications::{Access, Demand, ListenError, Notification, Source, Watcher, pump};

struct State {
    access: Access,
    /// What the user will say when asked.
    answer: Access,
    list: Result<Vec<Notification>, ListenError>,
    /// Whether Windows agrees to report changes.
    reports: bool,
    failure: Option<ListenError>,
    subscriptions: usize,
    /// How often the list was asked for.
    fetches: usize,
    /// How often the user was asked for access.
    requests: usize,
    on_change: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Looks are kept back until the test lets them answer.
    slow: bool,
    waiting: Vec<(Shows, OnLook)>,
}

/// A handle to the fake. Clones share one inbox, so a test keeps one while
/// a watcher reads the other.
#[derive(Clone)]
pub struct FakeInbox {
    state: Arc<Mutex<State>>,
}

impl Default for FakeInbox {
    /// An empty inbox the user was never asked about, as on a new PC.
    fn default() -> Self {
        Self::new(Access::NotAsked, false)
    }
}

impl FakeInbox {
    /// An empty inbox. `reports` says whether Windows agrees to report
    /// changes.
    pub fn new(access: Access, reports: bool) -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                access,
                answer: Access::Denied,
                list: Ok(Vec::new()),
                reports,
                failure: None,
                subscriptions: 0,
                fetches: 0,
                requests: 0,
                on_change: None,
                slow: false,
                waiting: Vec::new(),
            })),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the user allows, as if set in the settings of Windows.
    pub fn allow(&self, access: Access) {
        self.state().access = access;
    }

    /// What the user will say when asked. It is no unless told otherwise.
    pub fn answer_with(&self, answer: Access) {
        self.state().answer = answer;
    }

    /// What Windows lists now, or why it will not.
    pub fn put(&self, list: Result<Vec<Notification>, ListenError>) {
        self.state().list = list;
    }

    /// Whether Windows agrees to report changes to whoever asks from now
    /// on.
    pub fn give_reports(&self, reports: bool) {
        self.state().reports = reports;
    }

    /// Makes opening the inbox fail, until told otherwise.
    pub fn fail_with(&self, failure: Option<ListenError>) {
        self.state().failure = failure;
    }

    /// Keeps back the answer to every look from now on, as a Windows that
    /// takes its time.
    pub fn answer_slowly(&self) {
        self.state().slow = true;
    }

    /// Answers the looks that were kept back, and later ones at once.
    pub fn answer_now(&self) {
        let waiting = {
            let mut state = self.state();
            state.slow = false;
            std::mem::take(&mut state.waiting)
        };
        for (shows, on_look) in waiting {
            on_look(look_at(self, &shows));
        }
    }

    /// Reports a change, the way Windows would. Goes nowhere while nobody
    /// asked for reports.
    pub fn report(&self) {
        let on_change = self.state().on_change.clone();
        if let Some(on_change) = on_change {
            on_change();
        }
    }

    pub fn subscriptions(&self) -> usize {
        self.state().subscriptions
    }

    pub fn fetches(&self) -> usize {
        self.state().fetches
    }

    pub fn requests(&self) -> usize {
        self.state().requests
    }

    fn open(&self) -> Result<Self, ListenError> {
        self.state().failure.map_or_else(|| Ok(self.clone()), Err)
    }
}

impl Source for FakeInbox {
    type Subscription = ();

    fn access(&self) -> Access {
        self.state().access
    }

    fn fetch(&self) -> Result<Vec<Notification>, ListenError> {
        let mut state = self.state();
        state.fetches += 1;
        state.list.clone()
    }

    fn subscribe(&self, on_change: Box<dyn Fn() + Send + Sync>) -> Option<()> {
        let mut state = self.state();
        state.subscriptions += 1;
        state
            .reports
            .then(|| state.on_change = Some(Arc::from(on_change)))
    }
}

impl Inbox for FakeInbox {
    fn request_access(&self, on_answer: OnAnswer) -> Result<(), ListenError> {
        self.open()?;
        let answer = {
            let mut state = self.state();
            state.requests += 1;
            state.access = state.answer;
            state.answer
        };
        on_answer(answer);
        Ok(())
    }

    fn look(&self, shows: Shows, on_look: OnLook) -> Result<(), ListenError> {
        let inbox = self.open()?;
        let mut state = inbox.state();
        if state.slow {
            state.waiting.push((shows, on_look));
        } else {
            drop(state);
            on_look(look_at(&inbox, &shows));
        }
        Ok(())
    }

    fn watch(&self, demand: Demand, on_update: OnUpdate) -> Result<Watcher, ListenError> {
        let inbox = self.clone();
        // The thread and the pace are the ones of the real inbox; only
        // what is read is scripted.
        pump::spawn(move || inbox.open(), demand, on_update)
            .map_err(|_| ListenError::Unavailable(0))
    }
}
