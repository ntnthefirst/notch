//! Requests to open the panel on a page, from a hotkey for example.

use super::State::{Hidden, Open, Small, Tucked};
use super::*;

fn open(page: Page) -> Event<Page> {
    Event::OpenPage(page)
}

/// The effects of a request while nothing shows and the pointer is away.
fn opened(page: Page) -> Vec<Fx> {
    vec![
        Effect::ShowPage(page),
        show(Target::Open),
        start(Timer::Close, LINGER),
    ]
}

#[test]
fn from_hidden_it_opens_and_waits_for_the_pointer() {
    let gone = LINGER + HIDE;
    auto(vec![
        (0, open(Page::Clipboard), opened(Page::Clipboard), Open),
        (LINGER, fired(Timer::Close), closed(), Small),
        (gone, fired(Timer::Hide), vec![show(Target::Hidden)], Hidden),
    ]);
}

#[test]
fn once_the_pointer_has_been_there_leaving_closes_after_the_short_delay() {
    let left = vec![start(Timer::Close, CLOSE)];
    auto(vec![
        (0, open(Page::Notes), opened(Page::Notes), Open),
        (500, cursor(Zone::Panel), vec![cancel(Timer::Close)], Open),
        (900, cursor(Zone::Away), left, Open),
    ]);
}

#[test]
fn with_keyboard_focus_it_stays_until_focus_is_given_back() {
    let released = vec![start(Timer::Close, CLOSE)];
    auto(vec![
        (0, open(Page::Clipboard), opened(Page::Clipboard), Open),
        (5, Event::Focus(true), vec![cancel(Timer::Close)], Open),
        (LINGER, fired(Timer::Close), vec![], Open),
        (60_000, Event::Focus(false), released, Open),
    ]);
}

#[test]
fn during_a_close_delay_it_keeps_the_panel_open_and_starts_the_wait_over() {
    let left = vec![start(Timer::Close, CLOSE)];
    let again = vec![Effect::ShowPage(Page::Notes), start(Timer::Close, LINGER)];
    let remainder = vec![start(Timer::Close, 200 + LINGER - CLOSE)];
    let at = OPEN_AT + 100;
    auto(then(
        to_open(),
        vec![
            (at, cursor(Zone::Away), left, Open),
            (at + 200, open(Page::Notes), again, Open),
            // The timer of the leave fires; the new wait is not over.
            (at + CLOSE, fired(Timer::Close), remainder, Open),
            (at + 200 + LINGER, fired(Timer::Close), closed(), Small),
        ],
    ));
}

#[test]
fn with_the_pointer_on_the_open_panel_it_only_changes_the_page() {
    let only = vec![Effect::ShowPage(Page::Notes)];
    auto(then(
        to_open(),
        vec![(OPEN_AT + 10, open(Page::Notes), only, Open)],
    ));
}

#[test]
fn on_the_small_notch_it_opens_at_once() {
    let at_once = vec![
        Effect::ShowPage(Page::Notes),
        show(Target::Open),
        cancel(Timer::Rest),
    ];
    auto(then(
        to_small(),
        vec![(SMALL_AT + 10, open(Page::Notes), at_once, Open)],
    ));
}

#[test]
fn during_a_dwell_it_opens_and_stops_listening() {
    let at_once = vec![
        Effect::ShowPage(Page::Clipboard),
        show(Target::Open),
        cancel(Timer::Dwell),
        raw(false),
    ];
    auto(vec![
        (0, cursor(Zone::Edge), armed(), Hidden),
        (100, open(Page::Clipboard), at_once, Open),
    ]);
}

#[test]
fn a_tucked_panel_opens_and_then_goes_back_into_hiding() {
    let peek = vec![show(Target::Small), start(Timer::Hide, LINGER)];
    let tucked = vec![show(Target::Hidden), cancel(Timer::Hide)];
    let closes = 20 + LINGER;
    auto(vec![
        (0, Event::Toggle, peek, Small),
        (10, Event::Toggle, tucked, Tucked),
        (20, open(Page::Clipboard), opened(Page::Clipboard), Open),
        (closes, fired(Timer::Close), closed(), Small),
        (
            closes + HIDE,
            fired(Timer::Hide),
            vec![show(Target::Hidden)],
            Tucked,
        ),
        (closes + 5000, cursor(Zone::Edge), vec![], Tucked),
    ]);
}

#[test]
fn tucked_in_always_visible_mode_it_closes_all_the_way_to_hidden() {
    let closes = 10 + LINGER;
    always(vec![
        (0, Event::Toggle, vec![show(Target::Hidden)], Tucked),
        (10, open(Page::Notes), opened(Page::Notes), Open),
        (closes, fired(Timer::Close), closed(), Small),
        (
            closes + HIDE,
            fired(Timer::Hide),
            vec![show(Target::Hidden)],
            Tucked,
        ),
    ]);
}

#[test]
fn in_always_visible_mode_it_closes_back_to_the_small_notch() {
    always(vec![
        (0, open(Page::Notes), opened(Page::Notes), Open),
        (
            LINGER,
            fired(Timer::Close),
            vec![show(Target::Small)],
            Small,
        ),
    ]);
}
