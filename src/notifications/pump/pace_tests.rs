//! How often the list is asked for: not at all while notifications are
//! switched off, slowly while the panel is out of sight, and what one such
//! look costs.

use std::time::Instant;

use super::tests::{
    CALM, EVENT, PATIENCE, REFRESH, TIMER, Timed, list, notes, pump_for, watcher_for,
};
use super::*;
use crate::notifications::inbox::fake::FakeInbox;
use crate::theme::notifications as tuning;

const SLOW: Option<u64> = Some(tuning::POLL_HIDDEN_MS);

/// A round at a time of the test's choosing, for which nothing asked.
fn round_at(timed: &mut Timed, now_ms: u64) -> Round {
    timed.now_ms = now_ms;
    timed.pump.round(TIMER, now_ms)
}

#[test]
fn nothing_is_read_while_notifications_are_switched_off() {
    let fake = FakeInbox::new(Access::Allowed, true);
    list(&fake, &[1]);
    let mut pump = pump_for(&fake, Demand::Off);
    // What the user allowed is still told: a settings page shows it.
    let round = pump.round(TIMER);
    assert_eq!(round.updates, [Update::Access(Access::Allowed)]);
    assert_eq!(round.wait_ms, None);
    // Not for a refresh and not for a report either.
    for wake in [REFRESH, EVENT, TIMER] {
        let round = pump.round(wake);
        assert_eq!((round.updates, round.wait_ms), (Vec::new(), None));
    }
    assert_eq!(fake.fetches(), 0);
    assert_eq!(fake.subscriptions(), 0);
}

#[test]
fn switching_on_starts_the_reading_and_off_stops_it() {
    let fake = FakeInbox::new(Access::Allowed, false);
    list(&fake, &[1]);
    let mut pump = pump_for(&fake, Demand::Off);
    pump.round(TIMER);

    pump.pump.set_demand(Demand::Hidden);
    let round = pump.round(TIMER);
    assert_eq!(round.updates, [notes(&[1])]);
    assert_eq!(round.wait_ms, SLOW);
    assert_eq!(fake.fetches(), 1);

    pump.pump.set_demand(Demand::Off);
    let round = pump.round(TIMER);
    assert_eq!((round.updates, round.wait_ms), (Vec::new(), None));
    assert_eq!(fake.fetches(), 1);

    // Switched on again, the list is passed on afresh: the host may have
    // let go of the one it had.
    pump.pump.set_demand(Demand::Shown);
    let round = pump.round(TIMER);
    assert_eq!(round.updates, [notes(&[1])]);
    assert_eq!(round.wait_ms, CALM);
}

#[test]
fn the_reports_are_asked_for_again_at_every_start() {
    let fake = FakeInbox::new(Access::Allowed, false);
    let mut pump = pump_for(&fake, Demand::Hidden);
    assert_eq!(pump.round(TIMER).wait_ms, SLOW);
    assert_eq!(fake.subscriptions(), 1);

    // Windows has come to give them by the time notifications are
    // switched on again, and from the first report on they are used.
    fake.give_reports(true);
    pump.pump.set_demand(Demand::Off);
    pump.round(TIMER);
    pump.pump.set_demand(Demand::Hidden);
    assert_eq!(pump.round(TIMER).wait_ms, SLOW);
    assert_eq!(fake.subscriptions(), 2);

    list(&fake, &[1]);
    let round = pump.round(EVENT);
    assert_eq!(round.updates, [notes(&[1])]);
    assert_eq!(round.wait_ms, Some(tuning::SAFETY_POLL_MS));
}

#[test]
fn out_of_sight_the_looks_are_slow() {
    let fake = FakeInbox::new(Access::Allowed, false);
    let mut pump = pump_for(&fake, Demand::Hidden);
    for look in 1..=4 {
        assert_eq!(pump.round(TIMER).wait_ms, SLOW);
        assert_eq!(fake.fetches(), look);
    }
    // Four looks in the time of three slow turns.
    assert_eq!(pump.now_ms, 3 * tuning::POLL_HIDDEN_MS);
}

#[test]
fn a_round_before_its_time_reads_nothing() {
    let fake = FakeInbox::new(Access::Allowed, false);
    let mut pump = pump_for(&fake, Demand::Shown);
    assert_eq!(round_at(&mut pump, 10_000).wait_ms, CALM);
    let early = round_at(&mut pump, 11_000);
    assert_eq!((early.updates, early.wait_ms), (Vec::new(), Some(2_000)));
    assert_eq!(fake.fetches(), 1);

    assert_eq!(round_at(&mut pump, 13_000).wait_ms, CALM);
    assert_eq!(fake.fetches(), 2);
}

#[test]
fn opening_the_panel_looks_when_the_list_is_old_and_hiding_it_never_does() {
    let fake = FakeInbox::new(Access::Allowed, false);
    list(&fake, &[1]);
    let mut pump = pump_for(&fake, Demand::Hidden);
    assert_eq!(round_at(&mut pump, 0).wait_ms, SLOW);

    // Five seconds on the panel opens. The list is older than it may be
    // on screen, so it is read now and not in ten seconds.
    list(&fake, &[1, 2]);
    pump.pump.set_demand(Demand::Shown);
    let opened = round_at(&mut pump, 5_000);
    assert_eq!(opened.updates, [notes(&[1, 2])]);
    assert_eq!(opened.wait_ms, CALM);
    assert_eq!(fake.fetches(), 2);

    // A second later it hides. Nothing is read for that, and the next
    // look comes a slow turn after the last one.
    pump.pump.set_demand(Demand::Hidden);
    let hidden = round_at(&mut pump, 6_000);
    assert_eq!(hidden.updates, []);
    assert_eq!(hidden.wait_ms, Some(tuning::POLL_HIDDEN_MS - 1_000));
    assert_eq!(fake.fetches(), 2);

    // Opened again right away, the list is fresh enough.
    pump.pump.set_demand(Demand::Shown);
    let again = round_at(&mut pump, 6_500);
    assert_eq!(again.wait_ms, Some(tuning::POLL_MS - 1_500));
    assert_eq!(fake.fetches(), 2);
}

#[test]
fn a_report_or_a_refresh_does_not_wait_for_its_turn() {
    let fake = FakeInbox::new(Access::Allowed, false);
    list(&fake, &[1]);
    let mut pump = pump_for(&fake, Demand::Hidden);
    round_at(&mut pump, 0);

    pump.now_ms = 1_000;
    assert_eq!(pump.round(REFRESH).updates, [notes(&[1])]);
    assert_eq!(fake.fetches(), 2);
    // The next turn counts from that look.
    let early = round_at(&mut pump, 2_000);
    assert_eq!(early.wait_ms, Some(tuning::POLL_HIDDEN_MS - 1_000));
    assert_eq!(fake.fetches(), 2);
}

#[test]
fn the_thread_reads_nothing_until_notifications_are_switched_on() {
    let fake = FakeInbox::new(Access::Allowed, false);
    list(&fake, &[1]);
    let (watcher, received) = watcher_for(&fake, Demand::Off);
    assert_eq!(
        received.recv_timeout(PATIENCE),
        Ok(Update::Access(Access::Allowed))
    );
    // Its first round is done, and it now sleeps until it is woken.
    assert_eq!(fake.fetches(), 0);

    watcher.set_demand(Demand::Hidden);
    assert_eq!(received.recv_timeout(PATIENCE), Ok(notes(&[1])));
}

/// What one look costs the app itself when Windows holds as many
/// notifications as are kept and nothing changed, which is what nearly
/// every look finds. It prints the time; run it with `--nocapture`. The
/// time Windows takes to hand over the list is not in it: no test reads
/// real notifications.
#[test]
fn one_look_asks_once_and_passes_nothing_on_when_nothing_changed() {
    const LOOKS: usize = 2_000;
    let fake = FakeInbox::new(Access::Allowed, false);
    let ids: Vec<u64> = (0..tuning::ITEMS_MAX as u64).collect();
    list(&fake, &ids);
    let mut pump = pump_for(&fake, Demand::Hidden);
    assert_eq!(pump.round(TIMER).updates.len(), 2);

    let started = Instant::now();
    for _ in 0..LOOKS {
        let round = pump.round(TIMER);
        assert!(round.updates.is_empty());
    }
    let spent = started.elapsed();
    assert_eq!(fake.fetches(), LOOKS + 1);
    assert_eq!(fake.subscriptions(), 1);

    let per_look_us = spent.as_secs_f64() * 1e6 / LOOKS as f64;
    let share = per_look_us / (tuning::POLL_HIDDEN_MS as f64 * 1e3) * 100.0;
    println!(
        "one look at {} notifications: {per_look_us:.1} microseconds, \
         {share:.5} % of one processor at one look every {} s",
        tuning::ITEMS_MAX,
        tuning::POLL_HIDDEN_MS / 1_000
    );
}
