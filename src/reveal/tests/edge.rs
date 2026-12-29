//! Hidden: what reveals the notch and what must not.

use super::State::{Hidden, Small};
use super::*;

#[test]
fn touching_the_edge_on_the_way_to_a_tab_shows_nothing() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        // The tail of the approach, however fast, is not a push.
        (SETTLE / 2, push(5 * SHOVE), vec![], Hidden),
        (SETTLE + 40, cursor(Zone::Notch), disarmed(), Hidden),
        // Reports that were still on their way are ignored.
        (SETTLE + 45, push(5 * SHOVE), vec![], Hidden),
        (DWELL, fired(Timer::Dwell), vec![], Hidden),
    ]);
}

#[test]
fn upward_movement_against_the_edge_adds_up_to_a_reveal() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (SETTLE, push(NUDGE), vec![], Hidden),
        (SETTLE + 10, push(NUDGE), pushed(REST), Small),
    ]);
}

#[test]
fn one_hard_shove_is_enough() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (SETTLE, push(SHOVE), pushed(REST), Small),
    ]);
}

#[test]
fn a_push_that_pauses_fades_and_has_to_start_again() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (SETTLE, push(NUDGE), vec![], Hidden),
        (SETTLE + 600, push(NUDGE), vec![], Hidden),
        (SETTLE + 610, push(NUDGE), pushed(REST), Small),
    ]);
}

#[test]
fn moving_away_from_the_edge_takes_the_push_back() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (SETTLE, push(NUDGE), vec![], Hidden),
        (SETTLE + 5, push(-NUDGE), vec![], Hidden),
        (SETTLE + 10, push(NUDGE), vec![], Hidden),
    ]);
}

#[test]
fn leaving_the_edge_forgets_the_push() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (SETTLE, push(NUDGE), vec![], Hidden),
        (SETTLE + 5, cursor(Zone::Away), disarmed(), Hidden),
        (SETTLE + 10, cursor(Zone::Edge), armed(), Hidden),
        (2 * SETTLE + 10, push(NUDGE), vec![], Hidden),
    ]);
}

#[test]
fn moving_along_the_edge_keeps_the_push() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (SETTLE, push(NUDGE), vec![], Hidden),
        (SETTLE + 5, cursor(Zone::Edge), vec![], Hidden),
        (SETTLE + 10, push(NUDGE), pushed(REST), Small),
    ]);
}

#[test]
fn raw_input_nobody_asked_for_is_ignored() {
    auto(vec![
        (0, push(10 * SHOVE), vec![], Hidden),
        (10, cursor(Zone::Notch), vec![], Hidden),
        (20, push(10 * SHOVE), vec![], Hidden),
    ]);
}

#[test]
fn resting_on_the_edge_reveals_after_the_dwell() {
    auto(to_small());
}

#[test]
fn moving_along_the_edge_keeps_the_same_dwell_running() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (DWELL / 2, cursor(Zone::Edge), vec![], Hidden),
        (DWELL, fired(Timer::Dwell), revealed(REST), Small),
    ]);
}

#[test]
fn a_dwell_timer_that_fires_early_is_asked_for_the_remainder() {
    let early = vec![start(Timer::Dwell, 50)];
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (DWELL - 50, fired(Timer::Dwell), early, Hidden),
        (DWELL, fired(Timer::Dwell), revealed(REST), Small),
    ]);
}

#[test]
fn a_dwell_timer_left_over_from_an_earlier_visit_does_not_reveal() {
    let remainder = vec![start(Timer::Dwell, 600)];
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (500, cursor(Zone::Away), disarmed(), Hidden),
        (600, cursor(Zone::Edge), armed(), Hidden),
        // The timer of the first visit: the second has 600 ms to go.
        (DWELL, fired(Timer::Dwell), remainder, Hidden),
        (600 + DWELL, fired(Timer::Dwell), revealed(REST), Small),
    ]);
}

#[test]
fn a_dwell_timer_that_fires_late_still_reveals() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (DWELL + 5000, fired(Timer::Dwell), revealed(REST), Small),
    ]);
}

#[test]
fn a_dwell_timer_that_fires_after_the_pointer_left_is_ignored() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (100, cursor(Zone::Away), disarmed(), Hidden),
        (DWELL, fired(Timer::Dwell), vec![], Hidden),
    ]);
}

#[test]
fn a_click_at_the_edge_calls_the_reveal_off_until_the_pointer_leaves() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (200, Event::Click(Zone::Edge), disarmed(), Hidden),
        (300, push(SHOVE), vec![], Hidden),
        (DWELL, fired(Timer::Dwell), vec![], Hidden),
        (DWELL + 100, cursor(Zone::Edge), vec![], Hidden),
        (DWELL + 200, cursor(Zone::Away), vec![], Hidden),
        (DWELL + 300, cursor(Zone::Edge), armed(), Hidden),
    ]);
}

#[test]
fn stepping_just_off_the_edge_makes_it_live_again() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (200, Event::Click(Zone::Edge), disarmed(), Hidden),
        (300, cursor(Zone::Notch), vec![], Hidden),
        (400, cursor(Zone::Edge), armed(), Hidden),
    ]);
}

#[test]
fn a_click_elsewhere_does_not_call_the_reveal_off() {
    auto(vec![
        (0, Event::Click(Zone::Away), vec![], Hidden),
        (10, cursor(Zone::Edge), armed(), Hidden),
        (DWELL + 10, fired(Timer::Dwell), revealed(REST), Small),
    ]);
}
