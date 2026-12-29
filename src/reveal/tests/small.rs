//! The small notch: opening it, leaving it, coming back.

use super::State::{Hidden, Open, Small};
use super::*;

/// The effects of the pointer leaving the small notch it was resting on.
fn left() -> Vec<Fx> {
    vec![cancel(Timer::Rest), start(Timer::Hide, HIDE)]
}

/// The effects of the pointer coming back to it.
fn came_back() -> Vec<Fx> {
    vec![cancel(Timer::Hide), start(Timer::Rest, REST)]
}

#[test]
fn resting_on_the_small_notch_opens_it() {
    auto(to_open());
}

#[test]
fn clicking_the_small_notch_opens_it_at_once() {
    let opened = vec![show(Target::Open), cancel(Timer::Rest)];
    auto(then(
        to_small(),
        vec![
            (SMALL_AT + 50, Event::Click(Zone::Notch), opened, Open),
            (OPEN_AT, fired(Timer::Rest), vec![], Open),
        ],
    ));
}

#[test]
fn leaving_the_small_notch_hides_it_after_a_delay() {
    let gone = SMALL_AT + 50 + HIDE;
    auto(then(
        to_small(),
        vec![
            (SMALL_AT + 50, cursor(Zone::Away), left(), Small),
            (gone, fired(Timer::Hide), vec![show(Target::Hidden)], Hidden),
        ],
    ));
}

#[test]
fn coming_back_to_the_small_notch_cancels_the_hide() {
    let back = SMALL_AT + 300;
    auto(then(
        to_small(),
        vec![
            (SMALL_AT + 50, cursor(Zone::Away), left(), Small),
            (back, cursor(Zone::Notch), came_back(), Small),
            // The cancelled timer was already on its way.
            (SMALL_AT + 50 + HIDE, fired(Timer::Hide), vec![], Small),
            (
                back + REST,
                fired(Timer::Rest),
                vec![show(Target::Open)],
                Open,
            ),
        ],
    ));
}

#[test]
fn passing_over_the_small_notch_does_not_open_it() {
    auto(then(
        to_small(),
        vec![
            (SMALL_AT + 50, cursor(Zone::Away), left(), Small),
            (OPEN_AT, fired(Timer::Rest), vec![], Small),
        ],
    ));
}

#[test]
fn below_the_small_notch_is_outside_it() {
    auto(then(
        to_small(),
        vec![
            (SMALL_AT + 50, cursor(Zone::Panel), left(), Small),
            (SMALL_AT + 60, Event::Click(Zone::Panel), vec![], Small),
            (SMALL_AT + 70, Event::Click(Zone::Away), vec![], Small),
        ],
    ));
}

#[test]
fn a_hide_timer_that_fires_early_is_asked_for_the_remainder() {
    let early = vec![start(Timer::Hide, 100)];
    let gone = SMALL_AT + 50 + HIDE;
    auto(then(
        to_small(),
        vec![
            (SMALL_AT + 50, cursor(Zone::Away), left(), Small),
            (gone - 100, fired(Timer::Hide), early, Small),
            (gone, fired(Timer::Hide), vec![show(Target::Hidden)], Hidden),
        ],
    ));
}

#[test]
fn after_hiding_the_edge_has_to_be_pushed_again() {
    let gone = SMALL_AT + 50 + HIDE;
    auto(then(
        to_small(),
        vec![
            (SMALL_AT + 50, cursor(Zone::Away), left(), Small),
            (gone, fired(Timer::Hide), vec![show(Target::Hidden)], Hidden),
            (gone + 10, cursor(Zone::Notch), vec![], Hidden),
            (gone + 20, Event::Click(Zone::Notch), vec![], Hidden),
            (gone + 30, cursor(Zone::Edge), armed(), Hidden),
        ],
    ));
}

#[test]
fn keyboard_focus_keeps_the_small_notch_from_hiding() {
    let released = vec![start(Timer::Hide, HIDE)];
    auto(then(
        to_small(),
        vec![
            (SMALL_AT + 10, Event::Focus(true), vec![], Small),
            (
                SMALL_AT + 20,
                cursor(Zone::Away),
                vec![cancel(Timer::Rest)],
                Small,
            ),
            (SMALL_AT + 5000, Event::Focus(false), released, Small),
        ],
    ));
}
