//! Coming out, opening, closing and going back.

use super::*;

#[test]
fn auto_hide_starts_with_nothing_but_a_look_at_the_cursor() {
    let (bench, out) = Bench::start(Mode::AutoHide);
    assert_eq!(out, [Command::StartTimer(TimerId::Poll, CURSOR_POLL_MS)]);
    assert_eq!(bench.controller.state(), State::Hidden);
    assert!(!bench.controller.is_animating());
}

#[test]
fn always_visible_slides_the_notch_out_at_the_start() {
    let (mut bench, out) = Bench::start(Mode::AlwaysVisible);
    let first = frames(&out)[0];
    assert_eq!(first.origin, PxPoint::new(560, 0));
    assert_eq!(first.size, PxSize::new(800, 224));
    assert_eq!(first.shell.height, 0.0);
    assert!(out.contains(&Command::StartTimer(TimerId::Frame, FRAME_MS)));
    let rest = bench.wait(2000);
    assert_eq!(last_shell(&rest), ShellGeometry::small(296.0));
    assert_eq!(rest.last(), Some(&Command::StopTimer(TimerId::Frame)));
    assert!(!bench.controller.is_animating());
}

#[test]
fn resting_on_the_edge_listens_to_the_mouse_and_a_push_reveals() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    assert_eq!(
        bench.cursor(ON_EDGE),
        [
            Command::StartTimer(TimerId::Reveal(Timer::Dwell), DWELL_MS),
            Command::ComingOut,
            Command::ListenRaw(true),
        ]
    );
    bench.ms += u64::from(PUSH_SETTLE_MS);
    assert_eq!(bench.raw(-60, false), []);
    let out = bench.raw(-60, false);
    assert_eq!(bench.controller.state(), State::Small);
    assert_eq!(frames(&out).len(), 1);
    assert!(out.contains(&Command::StartTimer(TimerId::Frame, FRAME_MS)));
    assert!(out.contains(&Command::ListenRaw(false)));
}

#[test]
fn touching_the_edge_or_moving_away_from_it_reveals_nothing() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    bench.cursor(ON_EDGE);
    // The tail of the movement that brought the cursor here.
    assert_eq!(bench.raw(-500, false), []);
    bench.ms += 200;
    assert_eq!(bench.raw(80, false), []);
    assert_eq!(bench.raw(-80, false), []);
    assert_eq!(bench.controller.state(), State::Hidden);
    assert_eq!(
        bench.cursor(FAR_AWAY),
        [
            Command::StopTimer(TimerId::Reveal(Timer::Dwell)),
            Command::ListenRaw(false),
        ]
    );
}

#[test]
fn staying_on_the_edge_reveals_after_the_dwell() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    bench.cursor(ON_EDGE);
    let out = bench.fire(DWELL_MS, Timer::Dwell);
    assert_eq!(bench.controller.state(), State::Small);
    assert_eq!(frames(&out).len(), 1);
}

#[test]
fn a_click_at_the_edge_is_for_the_window_below() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    bench.cursor(ON_EDGE);
    assert_eq!(
        bench.raw(0, true),
        [
            Command::StopTimer(TimerId::Reveal(Timer::Dwell)),
            Command::ListenRaw(false),
        ]
    );
    assert_eq!(bench.fire(DWELL_MS, Timer::Dwell), []);
    assert_eq!(bench.controller.state(), State::Hidden);
}

#[test]
fn resting_on_the_notch_opens_and_leaving_closes_then_hides() {
    let mut bench = Bench::small();
    // The notch was waiting for the pointer to arrive. Now it is here.
    assert_eq!(
        bench.cursor(ON_NOTCH),
        [
            Command::StopTimer(TimerId::Reveal(Timer::Hide)),
            Command::StartTimer(TimerId::Reveal(Timer::Rest), REST_MS),
        ]
    );
    bench.fire(REST_MS, Timer::Rest);
    assert_eq!(bench.controller.state(), State::Open);
    assert_eq!(last_shell(&bench.wait(2000)), ShellGeometry::open(40.0));

    assert_eq!(
        bench.cursor(FAR_AWAY),
        [Command::StartTimer(TimerId::Reveal(Timer::Close), CLOSE_MS)]
    );
    bench.fire(CLOSE_MS, Timer::Close);
    assert_eq!(bench.controller.state(), State::Small);
    assert_eq!(last_shell(&bench.wait(2000)), ShellGeometry::small(296.0));

    let out = bench.fire(HIDE_MS, Timer::Hide);
    assert_eq!(bench.controller.state(), State::Hidden);
    assert!(out.contains(&Command::ReturnKeyboard));
    let rest = bench.wait(2000);
    assert_eq!(
        rest[rest.len() - 2..],
        [Command::Hide, Command::StopTimer(TimerId::Frame)]
    );
    assert_eq!(bench.wait(500), []);
}

#[test]
fn a_request_for_a_page_opens_the_panel_on_it() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    let out = bench
        .controller
        .open_page(bench.now(), &bench.desk, Page::Notes);
    assert_eq!(out[0], Command::Page(PageIntent::Show(Page::Notes)));
    assert_eq!(bench.controller.state(), State::Open);
    assert_eq!(last_shell(&bench.wait(2000)), ShellGeometry::open(40.0));
}

#[test]
fn a_second_start_shows_the_notch_and_leaves_a_shown_one_alone() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    let out = bench.controller.reveal(bench.now(), &bench.desk);
    assert_eq!(frames(&out).len(), 1);
    assert_eq!(bench.controller.state(), State::Small);
    assert_eq!(bench.controller.reveal(bench.now(), &bench.desk), []);
}

#[test]
fn the_mode_applies_at_once() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    let out = bench
        .controller
        .set_mode(bench.now(), &bench.desk, Mode::AlwaysVisible);
    assert_eq!(bench.controller.state(), State::Small);
    assert_eq!(frames(&out).len(), 1);
    bench.wait(2000);
    let _ = bench
        .controller
        .set_mode(bench.now(), &bench.desk, Mode::AutoHide);
    // Back in auto-hide the notch leaves like any notch the pointer left.
    bench.fire(HIDE_MS, Timer::Hide);
    assert_eq!(bench.controller.state(), State::Hidden);
}
