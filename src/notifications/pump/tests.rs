use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::notifications::item::Content;
use crate::theme::notifications as tuning;

pub(super) const CALM: Option<u64> = Some(tuning::POLL_MS);
const RARE: Option<u64> = Some(tuning::SAFETY_POLL_MS);
pub(super) const TIMER: Wake = Wake {
    event: false,
    refresh: false,
};
pub(super) const EVENT: Wake = Wake {
    event: true,
    refresh: false,
};
pub(super) const REFRESH: Wake = Wake {
    event: false,
    refresh: true,
};

fn note(id: u64) -> Notification {
    Notification {
        id,
        app_id: "app".to_owned(),
        app_name: "App".to_owned(),
        title: Content::new(format!("title {id}")),
        body: Content::new("body"),
        arrived_unix_ms: 1_000 + id,
    }
}

pub(super) struct State {
    pub(super) access: Access,
    pub(super) list: Result<Vec<Notification>, ListenError>,
    /// Whether asking for change reports works.
    pub(super) reports: bool,
    subscriptions: usize,
    /// How often the list was asked for.
    fetches: usize,
    on_change: Option<Box<dyn Fn() + Send>>,
}

/// A source the test can change while the pump owns it.
#[derive(Clone)]
pub(super) struct Fake(Arc<Mutex<State>>);

impl Fake {
    pub(super) fn new(access: Access, reports: bool) -> Self {
        Self(Arc::new(Mutex::new(State {
            access,
            list: Ok(Vec::new()),
            reports,
            subscriptions: 0,
            fetches: 0,
            on_change: None,
        })))
    }

    pub(super) fn set(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.0.lock().unwrap());
    }

    pub(super) fn list(&self, ids: &[u64]) {
        self.set(|state| state.list = Ok(ids.iter().copied().map(note).collect()));
    }

    pub(super) fn subscriptions(&self) -> usize {
        self.0.lock().unwrap().subscriptions
    }

    pub(super) fn fetches(&self) -> usize {
        self.0.lock().unwrap().fetches
    }

    /// Reports a change, the way Windows would.
    fn report(&self) {
        let state = self.0.lock().unwrap();
        (state.on_change.as_ref().unwrap())();
    }
}

impl Source for Fake {
    type Subscription = ();

    fn access(&self) -> Access {
        self.0.lock().unwrap().access
    }

    fn fetch(&self) -> Result<Vec<Notification>, ListenError> {
        let mut state = self.0.lock().unwrap();
        state.fetches += 1;
        state.list.clone()
    }

    fn subscribe(&self, on_change: Box<dyn Fn() + Send>) -> Option<()> {
        let mut state = self.0.lock().unwrap();
        state.subscriptions += 1;
        state.reports.then(|| state.on_change = Some(on_change))
    }
}

/// A pump with a clock. A round that nothing asked for comes when the
/// wait of the round before is over, the way the thread runs it; a report
/// or a refresh comes at once.
pub(super) struct Timed {
    pub(super) pump: Pump<Fake>,
    pub(super) now_ms: u64,
    wait_ms: Option<u64>,
}

impl Timed {
    pub(super) fn round(&mut self, wake: Wake) -> Round {
        if wake == TIMER {
            self.now_ms += self.wait_ms.unwrap_or(0);
        }
        let round = self.pump.round(wake, self.now_ms);
        self.wait_ms = round.wait_ms;
        round
    }
}

/// A pump for notifications that are on screen.
fn pump(fake: &Fake) -> Timed {
    pump_for(fake, Demand::Shown)
}

pub(super) fn pump_for(fake: &Fake, demand: Demand) -> Timed {
    Timed {
        pump: Pump::new(fake.clone(), demand, || {}),
        now_ms: 0,
        wait_ms: None,
    }
}

pub(super) fn notes(ids: &[u64]) -> Update {
    Update::Notifications(ids.iter().copied().map(note).collect())
}

#[test]
fn without_access_nothing_is_read_and_nothing_is_asked_again() {
    let fake = Fake::new(Access::NotAsked, true);
    fake.list(&[1]);
    let mut pump = pump(&fake);
    let round = pump.round(TIMER);
    assert_eq!(round.updates, [Update::Access(Access::NotAsked)]);
    assert_eq!(round.wait_ms, None);
    assert_eq!(fake.subscriptions(), 0);

    // Told once, not at every look.
    assert_eq!(pump.round(REFRESH).updates, []);
}

#[test]
fn the_first_look_with_access_passes_the_list_on() {
    let fake = Fake::new(Access::Allowed, false);
    fake.list(&[1, 2]);
    let mut pump = pump(&fake);
    let round = pump.round(TIMER);
    assert_eq!(
        round.updates,
        [Update::Access(Access::Allowed), notes(&[1, 2])]
    );
    assert_eq!(round.wait_ms, CALM);
}

#[test]
fn only_a_list_that_differs_is_passed_on() {
    let fake = Fake::new(Access::Allowed, false);
    fake.list(&[1]);
    let mut pump = pump(&fake);
    pump.round(TIMER);
    assert_eq!(pump.round(TIMER).updates, []);

    fake.list(&[1, 2]);
    assert_eq!(pump.round(TIMER).updates, [notes(&[1, 2])]);
    fake.list(&[]);
    assert_eq!(pump.round(TIMER).updates, [notes(&[])]);

    // The same notification with other words is a change too.
    fake.set(|state| {
        state.list = Ok(vec![Notification {
            body: Content::new("edited"),
            ..note(1)
        }]);
    });
    assert_eq!(pump.round(TIMER).updates.len(), 1);
}

#[test]
fn a_refresh_passes_the_same_list_on_again() {
    let fake = Fake::new(Access::Allowed, false);
    fake.list(&[1]);
    let mut pump = pump(&fake);
    pump.round(TIMER);
    assert_eq!(pump.round(REFRESH).updates, [notes(&[1])]);
}

#[test]
fn access_granted_later_starts_the_reading() {
    let fake = Fake::new(Access::NotAsked, false);
    fake.list(&[1]);
    let mut pump = pump(&fake);
    assert_eq!(pump.round(TIMER).wait_ms, None);

    fake.set(|state| state.access = Access::Allowed);
    let round = pump.round(REFRESH);
    assert_eq!(
        round.updates,
        [Update::Access(Access::Allowed), notes(&[1])]
    );
    assert_eq!(round.wait_ms, CALM);

    // Taken away again: the reading stops, and a later yes starts over.
    fake.set(|state| state.access = Access::Denied);
    let round = pump.round(TIMER);
    assert_eq!(round.updates, [Update::Access(Access::Denied)]);
    assert_eq!(round.wait_ms, None);
    fake.set(|state| state.access = Access::Allowed);
    assert_eq!(
        pump.round(REFRESH).updates,
        [Update::Access(Access::Allowed), notes(&[1])]
    );
    assert_eq!(fake.subscriptions(), 2);
}

#[test]
fn reports_slow_the_looks_down_once_one_arrived() {
    let fake = Fake::new(Access::Allowed, true);
    let mut pump = pump(&fake);
    assert_eq!(pump.round(TIMER).wait_ms, CALM);
    assert_eq!(fake.subscriptions(), 1);

    fake.list(&[1]);
    let round = pump.round(EVENT);
    assert_eq!(round.updates, [notes(&[1])]);
    assert_eq!(round.wait_ms, RARE);
    assert_eq!(pump.round(TIMER).wait_ms, RARE);
    assert_eq!(fake.subscriptions(), 1);
}

#[test]
fn a_subscription_that_stays_silent_keeps_the_calm_pace() {
    let fake = Fake::new(Access::Allowed, true);
    let mut pump = pump(&fake);
    pump.round(TIMER);
    for id in 1..6 {
        fake.list(&[id]);
        let round = pump.round(TIMER);
        assert_eq!(round.updates, [notes(&[id])]);
        assert_eq!(round.wait_ms, CALM);
    }
}

#[test]
fn a_refused_subscription_is_not_asked_for_again() {
    let fake = Fake::new(Access::Allowed, false);
    let mut pump = pump(&fake);
    for _ in 0..3 {
        assert_eq!(pump.round(TIMER).wait_ms, CALM);
    }
    assert_eq!(fake.subscriptions(), 1);
}

#[test]
fn a_failure_is_told_once_until_reading_works_again() {
    let fake = Fake::new(Access::Allowed, false);
    fake.list(&[1]);
    let mut pump = pump(&fake);
    pump.round(TIMER);

    let broken = ListenError::Unavailable(-1);
    fake.set(|state| state.list = Err(broken));
    let round = pump.round(TIMER);
    assert_eq!(round.updates, [Update::Failed(broken)]);
    assert_eq!(round.wait_ms, CALM);
    assert_eq!(pump.round(TIMER).updates, []);

    fake.list(&[1]);
    assert_eq!(pump.round(TIMER).updates, []);
    fake.set(|state| state.list = Err(broken));
    assert_eq!(pump.round(TIMER).updates, [Update::Failed(broken)]);
}

#[test]
fn the_pump_wires_reports_to_its_owner() {
    let fake = Fake::new(Access::Allowed, true);
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let mut pump = Pump::new(fake.clone(), Demand::Shown, move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    pump.round(TIMER, 0);
    fake.report();
    fake.report();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

/// Long enough for a thread to answer on a busy machine. Only a failing
/// test ever waits this long.
pub(super) const PATIENCE: Duration = Duration::from_secs(120);

/// A thread for notifications that are on screen.
fn watcher(fake: &Fake) -> (Watcher, Receiver<Update>) {
    watcher_for(fake, Demand::Shown)
}

pub(super) fn watcher_for(fake: &Fake, demand: Demand) -> (Watcher, Receiver<Update>) {
    let (updates, received) = mpsc::channel();
    let source = fake.clone();
    let watcher = spawn(
        move || Ok(source),
        demand,
        move |update| {
            let _ = updates.send(update);
        },
    )
    .unwrap();
    (watcher, received)
}

#[test]
fn the_thread_reads_reports_and_stops_when_dropped() {
    let fake = Fake::new(Access::Allowed, true);
    fake.list(&[1]);
    let (watcher, received) = watcher(&fake);
    assert_eq!(
        received.recv_timeout(PATIENCE),
        Ok(Update::Access(Access::Allowed))
    );
    assert_eq!(received.recv_timeout(PATIENCE), Ok(notes(&[1])));

    // A change that is reported is picked up without waiting for a timer.
    fake.list(&[1, 2]);
    fake.report();
    assert_eq!(received.recv_timeout(PATIENCE), Ok(notes(&[1, 2])));

    watcher.refresh();
    assert_eq!(received.recv_timeout(PATIENCE), Ok(notes(&[1, 2])));

    drop(watcher);
    // The thread is gone, and with it the sending end.
    assert!(received.recv_timeout(PATIENCE).is_err());
}

#[test]
fn the_thread_sleeps_without_access_until_it_is_woken() {
    let fake = Fake::new(Access::NotAsked, false);
    fake.list(&[1]);
    let (watcher, received) = watcher(&fake);
    assert_eq!(
        received.recv_timeout(PATIENCE),
        Ok(Update::Access(Access::NotAsked))
    );

    fake.set(|state| state.access = Access::Allowed);
    watcher.refresh();
    assert_eq!(
        received.recv_timeout(PATIENCE),
        Ok(Update::Access(Access::Allowed))
    );
    assert_eq!(received.recv_timeout(PATIENCE), Ok(notes(&[1])));
}

#[test]
fn a_source_that_cannot_be_opened_is_reported_and_the_thread_ends() {
    let (updates, received) = mpsc::channel();
    let broken = ListenError::Unavailable(-7);
    let watcher = spawn(
        move || Err::<Fake, _>(broken),
        Demand::Shown,
        move |update| {
            let _ = updates.send(update);
        },
    )
    .unwrap();
    assert_eq!(received.recv_timeout(PATIENCE), Ok(Update::Failed(broken)));
    assert!(received.recv_timeout(PATIENCE).is_err());
    // Refreshing and dropping a watcher whose thread is gone is harmless.
    watcher.refresh();
}
