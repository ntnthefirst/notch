//! Buttons, drags, the wheel and hit-testing.

use super::*;

#[test]
fn a_click_on_the_notch_opens_it() {
    let mut bench = Bench::small();
    let press = bench.pointer(PointerEvent::Pressed(Button::Primary), NOTCH_IN_WINDOW);
    assert!(press.contains(&Command::Capture(true)));
    let release = bench.pointer(PointerEvent::Released(Button::Primary), NOTCH_IN_WINDOW);
    assert!(release.contains(&Command::Capture(false)));
    assert_eq!(bench.controller.state(), State::Open);
}

#[test]
fn a_press_beside_the_shell_is_not_a_press_on_it() {
    let mut bench = Bench::small();
    let beside = PxPoint::new(100, 100);
    let press = bench.pointer(PointerEvent::Pressed(Button::Primary), beside);
    assert!(!press.contains(&Command::Capture(true)));
    bench.pointer(PointerEvent::Released(Button::Primary), beside);
    assert_eq!(bench.controller.state(), State::Small);
}

#[test]
fn dragging_the_notch_up_tucks_it_away_until_the_toggle() {
    let mut bench = Bench::small();
    bench.pointer(PointerEvent::Pressed(Button::Primary), NOTCH_IN_WINDOW);
    bench.pointer(PointerEvent::Moved, PxPoint::new(400, 6));
    assert_eq!(bench.controller.state(), State::Small);
    let out = bench.pointer(PointerEvent::Moved, PxPoint::new(400, -14));
    assert_eq!(bench.controller.state(), State::Tucked);
    assert!(out.contains(&Command::StopTimer(TimerId::Poll)));
    bench.pointer(
        PointerEvent::Released(Button::Primary),
        PxPoint::new(400, -14),
    );
    assert!(bench.wait(2000).contains(&Command::Hide));
    // Put away, the edge does nothing.
    assert_eq!(bench.cursor(ON_EDGE), []);

    let back = bench.controller.toggle(bench.now(), &bench.desk);
    assert_eq!(bench.controller.state(), State::Small);
    assert!(back.contains(&Command::StartTimer(TimerId::Poll, CURSOR_POLL_MS)));
}

#[test]
fn losing_the_pointer_ends_the_press() {
    let mut bench = Bench::small();
    bench.pointer(PointerEvent::Pressed(Button::Primary), NOTCH_IN_WINDOW);
    bench.controller.capture_lost();
    let release = bench.pointer(PointerEvent::Released(Button::Primary), NOTCH_IN_WINDOW);
    assert!(!release.contains(&Command::Capture(false)));
    assert_eq!(bench.controller.state(), State::Small);
}

#[test]
fn on_the_small_notch_the_wheel_and_the_middle_button_are_for_the_music() {
    let mut bench = Bench::small();
    let now = bench.now();
    assert_eq!(
        bench.controller.wheel(now, Axis::Horizontal, 120),
        [Command::Media(MediaIntent::NextTrack)]
    );
    assert_eq!(
        bench.controller.wheel(now, Axis::Vertical, -240),
        [Command::Media(MediaIntent::VolumeStep(-2))]
    );
    bench.ms += 1000;
    assert_eq!(
        bench.controller.wheel(bench.now(), Axis::Horizontal, -120),
        [Command::Media(MediaIntent::PreviousTrack)]
    );
    bench.pointer(PointerEvent::Pressed(Button::Middle), NOTCH_IN_WINDOW);
    let release = bench.pointer(PointerEvent::Released(Button::Middle), NOTCH_IN_WINDOW);
    assert!(release.contains(&Command::Media(MediaIntent::ToggleMute)));
    assert_eq!(bench.controller.state(), State::Small);
}

#[test]
fn on_the_open_panel_a_swipe_turns_the_page() {
    let mut bench = Bench::open();
    let now = bench.now();
    assert_eq!(
        bench.controller.wheel(now, Axis::Horizontal, 120),
        [Command::Page(PageIntent::Next)]
    );
    assert_eq!(bench.controller.wheel(now, Axis::Vertical, 120), []);
    bench.ms += 1000;
    assert_eq!(
        bench.controller.wheel(bench.now(), Axis::Horizontal, -120),
        [Command::Page(PageIntent::Previous)]
    );
}

#[test]
fn only_the_shell_that_shows_can_be_hit() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    assert!(!bench.controller.on_shell(bench.now(), ON_NOTCH));
    let _ = bench.controller.toggle(bench.now(), &bench.desk);
    bench.wait(2000);
    assert!(bench.controller.on_shell(bench.now(), ON_NOTCH));
    // A shoulder, which only exists right under the edge of the screen.
    assert!(bench.controller.on_shell(bench.now(), PxPoint::new(852, 0)));
    assert!(
        !bench
            .controller
            .on_shell(bench.now(), PxPoint::new(852, 12))
    );
    assert!(
        !bench
            .controller
            .on_shell(bench.now(), PxPoint::new(960, 40))
    );
    assert!(
        !bench
            .controller
            .on_shell(bench.now(), PxPoint::new(600, 100))
    );
    assert!(
        !bench
            .controller
            .on_shell(bench.now(), PxPoint::new(840, 16))
    );
}
