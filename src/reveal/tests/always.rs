//! Always-visible mode, and switching between the modes.

use super::State::{Hidden, Open, Small};
use super::*;

#[test]
fn the_panel_opens_and_closes_but_the_notch_stays() {
    let left = REST + 100;
    always(vec![
        (
            0,
            cursor(Zone::Notch),
            vec![start(Timer::Rest, REST)],
            Small,
        ),
        (REST, fired(Timer::Rest), vec![show(Target::Open)], Open),
        (
            left,
            cursor(Zone::Away),
            vec![start(Timer::Close, CLOSE)],
            Open,
        ),
        (
            left + CLOSE,
            fired(Timer::Close),
            vec![show(Target::Small)],
            Small,
        ),
        (left + CLOSE + HIDE, fired(Timer::Hide), vec![], Small),
    ]);
}

#[test]
fn the_edge_is_just_the_top_of_the_notch() {
    always(vec![
        (0, cursor(Zone::Edge), vec![start(Timer::Rest, REST)], Small),
        (SETTLE, push(10 * SHOVE), vec![], Small),
        (
            SETTLE + 10,
            cursor(Zone::Away),
            vec![cancel(Timer::Rest)],
            Small,
        ),
    ]);
}

#[test]
fn switching_to_always_visible_shows_the_notch() {
    let shown = vec![show(Target::Small)];
    auto(vec![(0, Event::Mode(Mode::AlwaysVisible), shown, Small)]);
}

#[test]
fn switching_to_always_visible_during_a_dwell_ends_it() {
    let switch = Event::Mode(Mode::AlwaysVisible);
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (100, switch, pushed(REST), Small),
    ]);
}

#[test]
fn switching_to_auto_hide_hides_the_notch_after_the_usual_delay() {
    let waits = vec![start(Timer::Hide, HIDE)];
    always(vec![
        (0, Event::Mode(Mode::AutoHide), waits, Small),
        (HIDE, fired(Timer::Hide), vec![show(Target::Hidden)], Hidden),
    ]);
}

#[test]
fn switching_to_auto_hide_with_the_pointer_on_the_notch_keeps_it() {
    let left = vec![cancel(Timer::Rest), start(Timer::Hide, HIDE)];
    always(vec![
        (
            0,
            cursor(Zone::Notch),
            vec![start(Timer::Rest, REST)],
            Small,
        ),
        (10, Event::Mode(Mode::AutoHide), vec![], Small),
        (20, cursor(Zone::Away), left, Small),
    ]);
}

#[test]
fn switching_to_auto_hide_while_open_changes_nothing_yet() {
    auto(then(
        to_open(),
        vec![
            (OPEN_AT + 10, Event::Mode(Mode::AlwaysVisible), vec![], Open),
            (OPEN_AT + 20, Event::Mode(Mode::AutoHide), vec![], Open),
        ],
    ));
}

#[test]
fn choosing_the_same_mode_again_changes_nothing() {
    always(vec![(0, Event::Mode(Mode::AlwaysVisible), vec![], Small)]);
    auto(vec![(0, Event::Mode(Mode::AutoHide), vec![], Hidden)]);
}
