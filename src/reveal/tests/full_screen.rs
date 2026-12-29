//! A full-screen app in front: nothing shows, nothing reacts, and the
//! earlier state returns afterwards.

use super::State::{Hidden, Open, Small, Suppressed, Tucked};
use super::*;

const BEGINS: u64 = OPEN_AT + 10;
const ENDS: u64 = OPEN_AT + 60_000;

const ON: Event<Page> = Event::FullScreen(true);
const OFF: Event<Page> = Event::FullScreen(false);

/// Opens the panel, then a full-screen app comes to the front.
fn open_then_suppressed() -> Vec<Step> {
    let hides = vec![show(Target::Hidden)];
    then(to_open(), vec![(BEGINS, ON, hides, Suppressed)])
}

/// The effects of an open panel returning with the pointer elsewhere.
fn returns_open() -> Vec<Fx> {
    vec![show(Target::Open), start(Timer::Close, CLOSE)]
}

#[test]
fn an_open_panel_goes_away_and_comes_back() {
    auto(then(
        open_then_suppressed(),
        vec![
            (ENDS, OFF, returns_open(), Open),
            (ENDS + CLOSE, fired(Timer::Close), closed(), Small),
        ],
    ));
}

#[test]
fn nothing_reacts_while_suppressed() {
    let request = Event::OpenPage(Page::Clipboard);
    let drag_up = Event::PressDrag { up: 500.0 };
    let dwell_over = BEGINS + 20 + DWELL;
    auto(then(
        open_then_suppressed(),
        vec![
            (BEGINS + 10, cursor(Zone::Away), vec![], Suppressed),
            (BEGINS + 20, cursor(Zone::Edge), vec![], Suppressed),
            (BEGINS + 200, push(10 * SHOVE), vec![], Suppressed),
            (BEGINS + 210, Event::Click(Zone::Edge), vec![], Suppressed),
            (BEGINS + 220, Event::Toggle, vec![], Suppressed),
            (BEGINS + 230, request, vec![], Suppressed),
            (BEGINS + 240, drag_up, vec![], Suppressed),
            (
                BEGINS + 250,
                Event::FileDrag(Zone::Edge),
                vec![],
                Suppressed,
            ),
            (dwell_over, fired(Timer::Dwell), vec![], Suppressed),
            (dwell_over, fired(Timer::Close), vec![], Suppressed),
            (
                ENDS - 10,
                Event::FileDragEnded(Zone::Away),
                vec![],
                Suppressed,
            ),
            (ENDS, OFF, returns_open(), Open),
        ],
    ));
}

#[test]
fn the_pointer_counts_as_away_until_it_is_reported_again() {
    let back = vec![cancel(Timer::Close)];
    auto(then(
        open_then_suppressed(),
        vec![
            (ENDS, OFF, returns_open(), Open),
            (ENDS + 5, cursor(Zone::Panel), back, Open),
        ],
    ));
}

#[test]
fn the_pointer_reported_on_the_panel_keeps_it_open_afterwards() {
    auto(then(
        open_then_suppressed(),
        vec![
            (ENDS - 10, cursor(Zone::Panel), vec![], Suppressed),
            (ENDS, OFF, vec![show(Target::Open)], Open),
        ],
    ));
}

#[test]
fn full_screen_during_a_close_delay_cancels_the_timer_for_good() {
    let waits = vec![start(Timer::Close, CLOSE)];
    let hides = vec![show(Target::Hidden), cancel(Timer::Close)];
    auto(then(
        to_open(),
        vec![
            (BEGINS, cursor(Zone::Away), waits, Open),
            (BEGINS + 100, ON, hides, Suppressed),
            (BEGINS + CLOSE, fired(Timer::Close), vec![], Suppressed),
            (ENDS, OFF, returns_open(), Open),
        ],
    ));
}

#[test]
fn keyboard_focus_held_across_full_screen_keeps_the_panel_open() {
    let released = vec![start(Timer::Close, CLOSE)];
    auto(then(
        to_open(),
        vec![
            (BEGINS, Event::Focus(true), vec![], Open),
            (BEGINS + 10, ON, vec![show(Target::Hidden)], Suppressed),
            (ENDS, OFF, vec![show(Target::Open)], Open),
            (ENDS + 10, Event::Focus(false), released, Open),
        ],
    ));
}

#[test]
fn repeated_reports_are_harmless() {
    auto(then(
        open_then_suppressed(),
        vec![
            (BEGINS + 10, cursor(Zone::Panel), vec![], Suppressed),
            (BEGINS + 20, ON, vec![], Suppressed),
            (ENDS, OFF, vec![show(Target::Open)], Open),
            (ENDS + 10, OFF, vec![], Open),
        ],
    ));
}

#[test]
fn a_dwell_is_called_off_and_nothing_shows_afterwards() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (100, ON, disarmed(), Suppressed),
        (DWELL, fired(Timer::Dwell), vec![], Suppressed),
        (5000, OFF, vec![], Hidden),
        (5100, cursor(Zone::Edge), armed(), Hidden),
    ]);
}

#[test]
fn the_pointer_resting_on_the_edge_when_it_ends_starts_a_fresh_dwell() {
    auto(vec![
        (0, ON, vec![], Suppressed),
        (100, cursor(Zone::Edge), vec![], Suppressed),
        (5000, OFF, armed(), Hidden),
        (5000 + DWELL, fired(Timer::Dwell), revealed(REST), Small),
    ]);
}

#[test]
fn a_click_during_full_screen_neither_opens_nor_calls_a_reveal_off() {
    let returns = vec![show(Target::Small), start(Timer::Rest, REST)];
    auto(then(
        to_small(),
        vec![
            (
                SMALL_AT + 10,
                ON,
                vec![show(Target::Hidden), cancel(Timer::Rest)],
                Suppressed,
            ),
            (SMALL_AT + 20, Event::Click(Zone::Notch), vec![], Suppressed),
            (5000, OFF, returns, Small),
        ],
    ));
    auto(vec![
        (0, ON, vec![], Suppressed),
        (10, Event::Click(Zone::Edge), vec![], Suppressed),
        (5000, OFF, armed(), Hidden),
    ]);
}

#[test]
fn an_edge_called_off_by_a_click_is_live_again_afterwards() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (100, Event::Click(Zone::Edge), disarmed(), Hidden),
        (200, ON, vec![], Suppressed),
        (5000, OFF, vec![], Hidden),
        (5100, cursor(Zone::Edge), armed(), Hidden),
    ]);
}

#[test]
fn a_tucked_notch_is_still_tucked_afterwards() {
    let peek = vec![show(Target::Small), start(Timer::Hide, LINGER)];
    let tucked = vec![show(Target::Hidden), cancel(Timer::Hide)];
    auto(vec![
        (0, Event::Toggle, peek, Small),
        (10, Event::Toggle, tucked, Tucked),
        (20, ON, vec![], Suppressed),
        (5000, OFF, vec![], Tucked),
        (5100, cursor(Zone::Edge), vec![], Tucked),
    ]);
}

#[test]
fn a_mode_chosen_during_full_screen_applies_when_it_ends() {
    auto(vec![
        (0, ON, vec![], Suppressed),
        (10, Event::Mode(Mode::AlwaysVisible), vec![], Suppressed),
        (5000, OFF, vec![show(Target::Small)], Small),
    ]);
}

#[test]
fn the_always_visible_notch_goes_away_and_comes_back() {
    always(vec![
        (0, ON, vec![show(Target::Hidden)], Suppressed),
        (5000, OFF, vec![show(Target::Small)], Small),
    ]);
}

#[test]
fn a_small_notch_about_to_hide_gets_its_full_delay_again() {
    let left = vec![cancel(Timer::Rest), start(Timer::Hide, HIDE)];
    let hides = vec![show(Target::Hidden), cancel(Timer::Hide)];
    let returns = vec![show(Target::Small), start(Timer::Hide, HIDE)];
    auto(then(
        to_small(),
        vec![
            (SMALL_AT + 50, cursor(Zone::Away), left, Small),
            (SMALL_AT + 60, ON, hides, Suppressed),
            (60_000, OFF, returns, Small),
        ],
    ));
}
