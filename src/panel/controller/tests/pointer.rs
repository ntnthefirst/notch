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
fn the_middle_button_is_a_click_for_what_stands_there() {
    let mut bench = Bench::small();
    bench.pointer(PointerEvent::Pressed(Button::Middle), NOTCH_IN_WINDOW);
    let release = bench.pointer(PointerEvent::Released(Button::Middle), NOTCH_IN_WINDOW);
    let clicked = release
        .iter()
        .any(|command| matches!(command, Command::MiddleClick(_)));
    assert!(clicked);
    assert_eq!(bench.controller.state(), State::Small);
}

#[test]
fn a_press_that_belongs_to_a_control_neither_opens_nor_puts_away() {
    let mut bench = Bench::small();
    let mut held = |event, at| {
        bench
            .controller
            .pointer(Tick(bench.ms * 1000), &bench.desk, event, at, true)
    };
    let press = held(PointerEvent::Pressed(Button::Primary), NOTCH_IN_WINDOW);
    // The pointer stays with the panel all the same.
    assert!(press.contains(&Command::Capture(true)));
    let release = held(PointerEvent::Released(Button::Primary), NOTCH_IN_WINDOW);
    assert!(release.contains(&Command::Capture(false)));
    held(PointerEvent::Pressed(Button::Primary), NOTCH_IN_WINDOW);
    held(PointerEvent::Moved, PxPoint::new(400, -40));
    assert_eq!(bench.controller.state(), State::Small);
}

#[test]
fn dragging_the_open_panel_up_tucks_it_away_unless_something_is_held() {
    let mut bench = Bench::open();
    let (from, to) = (PxPoint::new(400, 100), PxPoint::new(400, 60));
    for (taken, state) in [(true, State::Open), (false, State::Tucked)] {
        bench.pointer(PointerEvent::Pressed(Button::Primary), from);
        let now = bench.now();
        let _ = bench
            .controller
            .pointer(now, &bench.desk, PointerEvent::Moved, to, taken);
        assert_eq!(bench.controller.state(), state);
        bench.controller.capture_lost();
    }
}

#[test]
fn a_finger_counts_as_the_pointer_until_the_mouse_moves() {
    let mut bench = Bench::small();
    bench.desk.cursor.set(Some(FAR_AWAY));
    bench.controller.touched(&bench.desk, ON_NOTCH);
    bench.pointer(PointerEvent::Pressed(Button::Primary), NOTCH_IN_WINDOW);
    bench.pointer(PointerEvent::Released(Button::Primary), NOTCH_IN_WINDOW);
    assert_eq!(bench.controller.state(), State::Open);
    // The cursor lies where it lay, far from the panel, and that is not
    // the pointer leaving.
    let close = Command::StartTimer(TimerId::Reveal(Timer::Close), CLOSE_MS);
    assert!(!bench.cursor(FAR_AWAY).contains(&close));
    assert!(bench.cursor(PxPoint::new(101, 700)).contains(&close));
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
