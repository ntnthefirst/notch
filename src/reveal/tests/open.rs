//! The open panel: leaving, coming back, focus, and timers out of step.

use super::State::{Hidden, Open, Small};
use super::*;

/// When the pointer leaves in these scenarios.
const LEFT: u64 = OPEN_AT + 100;

/// Opens the panel and takes the pointer away.
fn left_open() -> Vec<Step> {
    let waits = vec![start(Timer::Close, CLOSE)];
    then(to_open(), vec![(LEFT, cursor(Zone::Away), waits, Open)])
}

#[test]
fn the_panel_closes_to_small_and_then_hides() {
    let gone = LEFT + CLOSE + HIDE;
    auto(then(
        left_open(),
        vec![
            (LEFT + CLOSE, fired(Timer::Close), closed(), Small),
            (gone, fired(Timer::Hide), vec![show(Target::Hidden)], Hidden),
        ],
    ));
}

#[test]
fn coming_back_in_time_cancels_the_close() {
    let back = vec![cancel(Timer::Close)];
    auto(then(
        left_open(),
        vec![
            (LEFT + 100, cursor(Zone::Panel), back, Open),
            (LEFT + CLOSE, fired(Timer::Close), vec![], Open),
        ],
    ));
}

#[test]
fn leaving_again_starts_the_whole_delay_over() {
    let back = vec![cancel(Timer::Close)];
    let again = vec![start(Timer::Close, CLOSE)];
    let remainder = vec![start(Timer::Close, 200)];
    auto(then(
        left_open(),
        vec![
            (LEFT + 100, cursor(Zone::Panel), back, Open),
            (LEFT + 200, cursor(Zone::Away), again, Open),
            // The timer of the first leave fires: 200 ms too early.
            (LEFT + CLOSE, fired(Timer::Close), remainder, Open),
            (LEFT + 200 + CLOSE, fired(Timer::Close), closed(), Small),
        ],
    ));
}

#[test]
fn moving_about_inside_the_open_panel_changes_nothing() {
    auto(then(
        to_open(),
        vec![
            (OPEN_AT + 10, cursor(Zone::Panel), vec![], Open),
            (OPEN_AT + 20, cursor(Zone::Notch), vec![], Open),
            (OPEN_AT + 30, Event::Click(Zone::Panel), vec![], Open),
            (OPEN_AT + 40, cursor(Zone::Edge), vec![], Open),
            (OPEN_AT + 50, push(10 * SHOVE), vec![], Open),
        ],
    ));
}

#[test]
fn a_close_timer_that_fires_late_closes_all_the_same() {
    let late = LEFT + CLOSE + 5000;
    auto(then(
        left_open(),
        vec![(late, fired(Timer::Close), closed(), Small)],
    ));
}

#[test]
fn coming_back_just_before_a_late_close_timer_keeps_it_open() {
    let back = vec![cancel(Timer::Close)];
    auto(then(
        left_open(),
        vec![
            (LEFT + CLOSE + 20, cursor(Zone::Panel), back, Open),
            (LEFT + CLOSE + 25, fired(Timer::Close), vec![], Open),
        ],
    ));
}

#[test]
fn after_closing_the_small_notch_opens_again_when_rested_on() {
    let back = vec![cancel(Timer::Hide), start(Timer::Rest, REST)];
    let at = LEFT + CLOSE + 100;
    auto(then(
        left_open(),
        vec![
            (LEFT + CLOSE, fired(Timer::Close), closed(), Small),
            (at, cursor(Zone::Notch), back, Small),
            (
                at + REST,
                fired(Timer::Rest),
                vec![show(Target::Open)],
                Open,
            ),
        ],
    ));
}

#[test]
fn with_keyboard_focus_the_panel_stays_open_while_the_pointer_is_away() {
    let released = vec![start(Timer::Close, CLOSE)];
    auto(then(
        to_open(),
        vec![
            (OPEN_AT + 10, Event::Focus(true), vec![], Open),
            (OPEN_AT + 20, cursor(Zone::Away), vec![], Open),
            (OPEN_AT + 20 + CLOSE, fired(Timer::Close), vec![], Open),
            (OPEN_AT + 60_000, Event::Focus(false), released, Open),
        ],
    ));
}

#[test]
fn taking_focus_during_the_close_delay_cancels_it() {
    let held = vec![cancel(Timer::Close)];
    auto(then(
        left_open(),
        vec![
            (LEFT + 10, Event::Focus(true), held, Open),
            (LEFT + CLOSE, fired(Timer::Close), vec![], Open),
        ],
    ));
}

#[test]
fn giving_focus_back_with_the_pointer_on_the_panel_keeps_it_open() {
    auto(then(
        to_open(),
        vec![
            (OPEN_AT + 10, Event::Focus(true), vec![], Open),
            (OPEN_AT + 20, Event::Focus(false), vec![], Open),
        ],
    ));
}

#[test]
fn timers_that_are_not_pending_are_ignored() {
    let all = [Timer::Dwell, Timer::Rest, Timer::Close, Timer::Hide];
    let strays = |at: u64, state| -> Vec<Step> {
        all.iter()
            .map(|&timer| (at, fired(timer), vec![], state))
            .collect()
    };
    auto(strays(10, Hidden));
    always(strays(10, Small));
    auto(then(to_open(), strays(OPEN_AT + 10_000, Open)));
}
