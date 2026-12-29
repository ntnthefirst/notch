//! Tucking the notch away by a drag, and the hotkey that hides and restores.

use super::State::{Hidden, Open, Small, Tucked};
use super::*;

const TUCK: f32 = tokens::TUCK_DRAG;

/// The effects of the hotkey showing the notch while the pointer is away.
fn peek() -> Vec<Fx> {
    vec![show(Target::Small), start(Timer::Hide, LINGER)]
}

#[test]
fn dragging_the_notch_up_tucks_it_away() {
    let tucked = vec![show(Target::Hidden), cancel(Timer::Rest)];
    auto(then(
        to_small(),
        vec![
            (
                SMALL_AT + 10,
                Event::PressDrag { up: TUCK / 2.0 },
                vec![],
                Small,
            ),
            (SMALL_AT + 20, Event::PressDrag { up: TUCK }, tucked, Tucked),
        ],
    ));
}

#[test]
fn a_tucked_notch_ignores_the_edge() {
    let tucked = vec![show(Target::Hidden), cancel(Timer::Rest)];
    let at = SMALL_AT + 40;
    auto(then(
        to_small(),
        vec![
            (SMALL_AT + 20, Event::PressDrag { up: TUCK }, tucked, Tucked),
            (SMALL_AT + 30, cursor(Zone::Away), vec![], Tucked),
            (at, cursor(Zone::Edge), vec![], Tucked),
            (at + SETTLE, push(10 * SHOVE), vec![], Tucked),
            (at + DWELL, fired(Timer::Dwell), vec![], Tucked),
            (at + 5000, Event::Click(Zone::Edge), vec![], Tucked),
            (at + 6000, Event::FileDrag(Zone::Edge), vec![], Tucked),
            (at + 7000, Event::PressDrag { up: TUCK }, vec![], Tucked),
        ],
    ));
}

#[test]
fn the_open_panel_can_be_dragged_away_too() {
    let far = Event::PressDrag { up: TUCK + 10.0 };
    auto(then(
        to_open(),
        vec![(OPEN_AT + 10, far, vec![show(Target::Hidden)], Tucked)],
    ));
}

#[test]
fn a_drag_in_another_direction_or_a_broken_number_does_nothing() {
    auto(then(
        to_open(),
        vec![
            (OPEN_AT + 10, Event::PressDrag { up: -500.0 }, vec![], Open),
            (
                OPEN_AT + 20,
                Event::PressDrag { up: f32::NAN },
                vec![],
                Open,
            ),
        ],
    ));
}

#[test]
fn the_hotkey_reveals_a_hidden_notch_which_waits_for_the_pointer() {
    auto(vec![
        (0, Event::Toggle, peek(), Small),
        (
            LINGER,
            fired(Timer::Hide),
            vec![show(Target::Hidden)],
            Hidden,
        ),
    ]);
}

#[test]
fn once_the_pointer_has_arrived_the_usual_delays_apply() {
    let arrived = vec![cancel(Timer::Hide), start(Timer::Rest, REST)];
    let left = vec![cancel(Timer::Rest), start(Timer::Hide, HIDE)];
    auto(vec![
        (0, Event::Toggle, peek(), Small),
        (100, cursor(Zone::Notch), arrived, Small),
        (200, cursor(Zone::Away), left, Small),
    ]);
}

#[test]
fn the_hotkey_hides_the_open_panel_and_the_edge_stays_dead() {
    auto(then(
        to_open(),
        vec![
            (
                OPEN_AT + 10,
                Event::Toggle,
                vec![show(Target::Hidden)],
                Tucked,
            ),
            (OPEN_AT + 20, cursor(Zone::Away), vec![], Tucked),
            (OPEN_AT + 30, cursor(Zone::Edge), vec![], Tucked),
        ],
    ));
}

#[test]
fn the_hotkey_brings_a_tucked_notch_back_and_the_edge_works_again() {
    let tucked = vec![show(Target::Hidden), cancel(Timer::Hide)];
    let gone = 20 + LINGER;
    auto(vec![
        (0, Event::Toggle, peek(), Small),
        (10, Event::Toggle, tucked, Tucked),
        (20, Event::Toggle, peek(), Small),
        (gone, fired(Timer::Hide), vec![show(Target::Hidden)], Hidden),
        (gone + 10, cursor(Zone::Edge), armed(), Hidden),
    ]);
}

#[test]
fn the_hotkey_with_the_pointer_resting_on_the_edge_reveals_at_once() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (100, Event::Toggle, pushed(REST), Small),
    ]);
}

#[test]
fn the_hotkey_during_a_close_delay_hides_at_once() {
    let waits = vec![start(Timer::Close, CLOSE)];
    let tucked = vec![show(Target::Hidden), cancel(Timer::Close)];
    auto(then(
        to_open(),
        vec![
            (OPEN_AT + 10, cursor(Zone::Away), waits, Open),
            (OPEN_AT + 100, Event::Toggle, tucked, Tucked),
            (OPEN_AT + 10 + CLOSE, fired(Timer::Close), vec![], Tucked),
        ],
    ));
}

#[test]
fn in_always_visible_mode_the_hotkey_hides_the_notch_and_brings_it_back() {
    always(vec![
        (0, Event::Toggle, vec![show(Target::Hidden)], Tucked),
        (10, cursor(Zone::Edge), vec![], Tucked),
        (20, cursor(Zone::Away), vec![], Tucked),
        (30, Event::Toggle, vec![show(Target::Small)], Small),
    ]);
}

#[test]
fn switching_modes_does_not_bring_a_tucked_notch_back() {
    auto(vec![
        (0, Event::Toggle, peek(), Small),
        (
            10,
            Event::Toggle,
            vec![show(Target::Hidden), cancel(Timer::Hide)],
            Tucked,
        ),
        (20, Event::Mode(Mode::AlwaysVisible), vec![], Tucked),
        (30, Event::Toggle, vec![show(Target::Small)], Small),
    ]);
}
