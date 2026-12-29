//! A file being dragged: shorter waits, and it counts as the pointer.

use super::State::{Hidden, Open, Small};
use super::*;

/// The effects of a dragged file reaching the edge of a hidden panel.
fn drag_armed() -> Vec<Fx> {
    vec![start(Timer::Dwell, DRAG_DWELL), raw(true)]
}

#[test]
fn a_file_held_at_the_edge_reveals_the_notch_and_then_opens_it() {
    let opened = vec![show(Target::Open)];
    auto(vec![
        (0, Event::FileDrag(Zone::Edge), drag_armed(), Hidden),
        (DRAG_DWELL, fired(Timer::Dwell), revealed(DRAG_REST), Small),
        (DRAG_DWELL + DRAG_REST, fired(Timer::Rest), opened, Open),
    ]);
}

#[test]
fn a_file_drag_that_joins_a_dwell_shortens_it() {
    let shorter = vec![start(Timer::Dwell, DRAG_DWELL)];
    let fires = 300 + DRAG_DWELL;
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (300, Event::FileDrag(Zone::Edge), shorter, Hidden),
        // The timer of the plain dwell would have fired much later.
        (fires, fired(Timer::Dwell), revealed(DRAG_REST), Small),
    ]);
}

#[test]
fn a_file_drag_late_in_a_dwell_does_not_push_it_back() {
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (DWELL - 50, Event::FileDrag(Zone::Edge), vec![], Hidden),
        (DWELL, fired(Timer::Dwell), revealed(DRAG_REST), Small),
    ]);
}

#[test]
fn a_file_drag_that_leaves_during_the_dwell_reveals_nothing() {
    auto(vec![
        (0, Event::FileDrag(Zone::Edge), drag_armed(), Hidden),
        (50, Event::FileDragEnded(Zone::Away), disarmed(), Hidden),
        (DRAG_DWELL, fired(Timer::Dwell), vec![], Hidden),
    ]);
}

#[test]
fn a_drag_that_ends_on_the_edge_does_not_lengthen_the_dwell() {
    auto(vec![
        (0, Event::FileDrag(Zone::Edge), drag_armed(), Hidden),
        (50, Event::FileDragEnded(Zone::Edge), vec![], Hidden),
        (DRAG_DWELL, fired(Timer::Dwell), revealed(REST), Small),
    ]);
}

#[test]
fn a_pointer_report_during_a_drag_does_not_end_the_drag() {
    auto(vec![
        (0, Event::FileDrag(Zone::Edge), drag_armed(), Hidden),
        (50, cursor(Zone::Edge), vec![], Hidden),
        (DRAG_DWELL, fired(Timer::Dwell), revealed(DRAG_REST), Small),
    ]);
}

#[test]
fn pushing_works_with_a_file_in_hand_as_well() {
    auto(vec![
        (0, Event::FileDrag(Zone::Edge), drag_armed(), Hidden),
        (SETTLE, push(SHOVE), pushed(DRAG_REST), Small),
    ]);
}

#[test]
fn a_file_brought_to_the_small_notch_opens_it_sooner() {
    let left = vec![cancel(Timer::Rest), start(Timer::Hide, HIDE)];
    let back = vec![cancel(Timer::Hide), start(Timer::Rest, DRAG_REST)];
    let at = SMALL_AT + 100;
    auto(then(
        to_small(),
        vec![
            (SMALL_AT + 10, cursor(Zone::Away), left, Small),
            (at, Event::FileDrag(Zone::Notch), back, Small),
            (
                at + DRAG_REST,
                fired(Timer::Rest),
                vec![show(Target::Open)],
                Open,
            ),
        ],
    ));
}

#[test]
fn a_file_over_the_panel_keeps_it_open_until_the_drag_leaves() {
    let leaves = vec![start(Timer::Close, CLOSE)];
    auto(then(
        to_open(),
        vec![
            (OPEN_AT + 10, Event::FileDrag(Zone::Panel), vec![], Open),
            (
                OPEN_AT + 500,
                Event::FileDragEnded(Zone::Away),
                leaves,
                Open,
            ),
        ],
    ));
}

#[test]
fn a_file_dropped_on_the_panel_leaves_it_open() {
    auto(then(
        to_open(),
        vec![
            (OPEN_AT + 10, Event::FileDrag(Zone::Panel), vec![], Open),
            (
                OPEN_AT + 500,
                Event::FileDragEnded(Zone::Panel),
                vec![],
                Open,
            ),
        ],
    ));
}
