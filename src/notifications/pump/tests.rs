use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::notifications::inbox::fake::FakeInbox;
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

/// Puts notifications with these numbers in the inbox.
pub(super) fn list(inbox: &FakeInbox, ids: &[u64]) {
    inbox.put(Ok(ids.iter().copied().map(note).collect()));
}

/// A pump with a clock. A round that nothing asked for comes when the
/// wait of the round before is over, the way the thread runs it; a report
/// or a refresh comes at once.
pub(super) struct Timed {
    pub(super) pump: Pump<FakeInbox>,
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
fn pump(fake: &FakeInbox) -> Timed {
    pump_for(fake, Demand::Shown)
}

pub(super) fn pump_for(fake: &FakeInbox, demand: Demand) -> Timed {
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
    let fake = FakeInbox::new(Access::NotAsked, true);
    list(&fake, &[1]);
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
    let fake = FakeInbox::new(Access::Allowed, false);
    list(&fake, &[1, 2]);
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
    let fake = FakeInbox::new(Access::Allowed, false);
    list(&fake, &[1]);
    let mut pump = pump(&fake);
    pump.round(TIMER);
    assert_eq!(pump.round(TIMER).updates, []);

    list(&fake, &[1, 2]);
    assert_eq!(pump.round(TIMER).updates, [notes(&[1, 2])]);
    list(&fake, &[]);
    assert_eq!(pump.round(TIMER).updates, [notes(&[])]);

    // The same notification with other words is a change too.
    fake.put(Ok(vec![Notification {
        body: Content::new("edited"),
        ..note(1)
    }]));
    assert_eq!(pump.round(TIMER).updates.len(), 1);
}

#[test]
fn a_refresh_passes_the_same_list_on_again() {
    let fake = FakeInbox::new(Access::Allowed, false);
    list(&fake, &[1]);
    let mut pump = pump(&fake);
    pump.round(TIMER);
    assert_eq!(pump.round(REFRESH).updates, [notes(&[1])]);
}

#[test]
fn access_granted_later_starts_the_reading() {
    let fake = FakeInbox::new(Access::NotAsked, false);
    list(&fake, &[1]);
    let mut pump = pump(&fake);
    assert_eq!(pump.round(TIMER).wait_ms, None);

    fake.allow(Access::Allowed);
    let round = pump.round(REFRESH);
    assert_eq!(
        round.updates,
        [Update::Access(Access::Allowed), notes(&[1])]
    );
    assert_eq!(round.wait_ms, CALM);

    // Taken away again: the reading stops, and a later yes starts over.
    fake.allow(Access::Denied);
    let round = pump.round(TIMER);
    assert_eq!(round.updates, [Update::Access(Access::Denied)]);
    assert_eq!(round.wait_ms, None);
    fake.allow(Access::Allowed);
    assert_eq!(
        pump.round(REFRESH).updates,
        [Update::Access(Access::Allowed), notes(&[1])]
    );
    assert_eq!(fake.subscriptions(), 2);
}

#[test]
fn reports_slow_the_looks_down_once_one_arrived() {
    let fake = FakeInbox::new(Access::Allowed, true);
    let mut pump = pump(&fake);
    assert_eq!(pump.round(TIMER).wait_ms, CALM);
    assert_eq!(fake.subscriptions(), 1);

    list(&fake, &[1]);
    let round = pump.round(EVENT);
    assert_eq!(round.updates, [notes(&[1])]);
    assert_eq!(round.wait_ms, RARE);
    assert_eq!(pump.round(TIMER).wait_ms, RARE);
    assert_eq!(fake.subscriptions(), 1);
}

#[test]
fn a_subscription_that_stays_silent_keeps_the_calm_pace() {
    let fake = FakeInbox::new(Access::Allowed, true);
    let mut pump = pump(&fake);
    pump.round(TIMER);
    for id in 1..6 {
        list(&fake, &[id]);
        let round = pump.round(TIMER);
        assert_eq!(round.updates, [notes(&[id])]);
        assert_eq!(round.wait_ms, CALM);
    }
}

#[test]
fn a_refused_subscription_is_not_asked_for_again() {
    let fake = FakeInbox::new(Access::Allowed, false);
    let mut pump = pump(&fake);
    for _ in 0..3 {
        assert_eq!(pump.round(TIMER).wait_ms, CALM);
    }
    assert_eq!(fake.subscriptions(), 1);
}

#[test]
fn a_failure_is_told_once_until_reading_works_again() {
    let fake = FakeInbox::new(Access::Allowed, false);
    list(&fake, &[1]);
    let mut pump = pump(&fake);
    pump.round(TIMER);

    let broken = ListenError::Unavailable(-1);
    fake.put(Err(broken));
    let round = pump.round(TIMER);
    assert_eq!(round.updates, [Update::Failed(broken)]);
    assert_eq!(round.wait_ms, CALM);
    assert_eq!(pump.round(TIMER).updates, []);

    list(&fake, &[1]);
    assert_eq!(pump.round(TIMER).updates, []);
    fake.put(Err(broken));
    assert_eq!(pump.round(TIMER).updates, [Update::Failed(broken)]);
}

#[test]
fn the_pump_wires_reports_to_its_owner() {
    let fake = FakeInbox::new(Access::Allowed, true);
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
fn watcher(fake: &FakeInbox) -> (Watcher, Receiver<Update>) {
    watcher_for(fake, Demand::Shown)
}

pub(super) fn watcher_for(fake: &FakeInbox, demand: Demand) -> (Watcher, Receiver<Update>) {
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
    let fake = FakeInbox::new(Access::Allowed, true);
    list(&fake, &[1]);
    let (watcher, received) = watcher(&fake);
    assert_eq!(
        received.recv_timeout(PATIENCE),
        Ok(Update::Access(Access::Allowed))
    );
    assert_eq!(received.recv_timeout(PATIENCE), Ok(notes(&[1])));

    // A change that is reported is picked up without waiting for a timer.
    list(&fake, &[1, 2]);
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
    let fake = FakeInbox::new(Access::NotAsked, false);
    list(&fake, &[1]);
    let (watcher, received) = watcher(&fake);
    assert_eq!(
        received.recv_timeout(PATIENCE),
        Ok(Update::Access(Access::NotAsked))
    );

    fake.allow(Access::Allowed);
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
        move || Err::<FakeInbox, _>(broken),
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
