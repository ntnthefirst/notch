//! What the panel asks for itself: opening and closing at the wish of what
//! is on it, and a notice that wants to be seen.

use super::State::{Hidden, Open, Small, Suppressed, Tucked};
use super::*;

fn notice(on: bool) -> Event<Page> {
    Event::Notice(on)
}

#[test]
fn asked_to_open_it_opens_and_waits_for_the_pointer() {
    always(vec![
        (
            0,
            Event::Open,
            vec![show(Target::Open), start(Timer::Close, LINGER)],
            Open,
        ),
        (
            LINGER,
            fired(Timer::Close),
            vec![show(Target::Small)],
            Small,
        ),
    ]);
}

#[test]
fn closed_under_the_pointer_it_stays_closed_until_the_pointer_was_elsewhere() {
    let back = OPEN_AT + 5000;
    auto(then(
        to_open(),
        vec![
            (OPEN_AT + 10, Event::Close, vec![show(Target::Small)], Small),
            (OPEN_AT + 20, cursor(Zone::Notch), vec![], Small),
            (
                OPEN_AT + 30,
                cursor(Zone::Away),
                vec![start(Timer::Hide, HIDE)],
                Small,
            ),
            (
                OPEN_AT + 40,
                cursor(Zone::Notch),
                vec![cancel(Timer::Hide), start(Timer::Rest, REST)],
                Small,
            ),
            (back, fired(Timer::Rest), vec![show(Target::Open)], Open),
        ],
    ));
}

#[test]
fn closed_with_the_pointer_beside_the_notch_it_goes_away() {
    auto(then(
        to_open(),
        vec![
            (OPEN_AT + 10, cursor(Zone::Panel), vec![], Open),
            (OPEN_AT + 20, Event::Close, closed(), Small),
            // Closing what is not open means nothing.
            (OPEN_AT + 30, Event::Close, vec![], Small),
        ],
    ));
}

#[test]
fn a_notice_brings_the_notch_out_and_lets_it_go_again() {
    auto(vec![
        (0, notice(true), vec![show(Target::Small)], Small),
        // Resting on it leaves time to read and to use its buttons.
        (100, cursor(Zone::Notch), vec![], Small),
        (200, cursor(Zone::Away), vec![], Small),
        (300, notice(false), vec![start(Timer::Hide, HIDE)], Small),
        (
            300 + HIDE,
            fired(Timer::Hide),
            vec![show(Target::Hidden)],
            Hidden,
        ),
    ]);
}

#[test]
fn a_click_and_a_file_still_open_the_panel_during_a_notice() {
    auto(vec![
        (0, notice(true), vec![show(Target::Small)], Small),
        (
            100,
            Event::FileDrag(Zone::Notch),
            vec![start(Timer::Rest, DRAG_REST)],
            Small,
        ),
        (
            150,
            Event::FileDragEnded(Zone::Notch),
            vec![cancel(Timer::Rest)],
            Small,
        ),
        (
            200,
            Event::Click(Zone::Notch),
            vec![show(Target::Open)],
            Open,
        ),
    ]);
}

#[test]
fn a_notice_never_brings_back_what_was_put_away() {
    auto(vec![
        (
            0,
            Event::Toggle,
            vec![show(Target::Small), start(Timer::Hide, LINGER)],
            Small,
        ),
        (
            10,
            Event::Toggle,
            vec![show(Target::Hidden), cancel(Timer::Hide)],
            Tucked,
        ),
        (20, notice(true), vec![], Tucked),
    ]);
}

#[test]
fn a_full_screen_app_is_not_disturbed_by_a_notice_or_a_request() {
    auto(vec![
        (0, Event::FullScreen(true), vec![], Suppressed),
        (10, notice(true), vec![], Suppressed),
        (20, Event::Open, vec![], Suppressed),
        (30, Event::Close, vec![], Suppressed),
        (
            40,
            Event::FullScreen(false),
            vec![show(Target::Small)],
            Small,
        ),
    ]);
}
