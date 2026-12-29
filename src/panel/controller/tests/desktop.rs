//! Changes around the panel, and when it looks at the cursor.

use super::*;

#[test]
fn another_scaling_moves_and_redraws_a_panel_that_shows() {
    let mut bench = Bench::small();
    bench.desk.monitor.set(Some(monitor(144)));
    let out = bench.controller.surroundings(bench.now(), &bench.desk);
    let frame = frames(&out)[0];
    assert_eq!(frame.scale, 1.5);
    assert_eq!(frame.origin, PxPoint::new(360, 0));
    assert_eq!(frame.size, PxSize::new(1200, 336));
    assert_eq!(frame.shell, ShellGeometry::small(296.0));
    // The same news twice changes nothing.
    assert_eq!(bench.controller.surroundings(bench.now(), &bench.desk), []);
}

#[test]
fn a_hidden_panel_draws_nothing_when_the_desktop_changes() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    bench.desk.monitor.set(Some(monitor(192)));
    assert_eq!(bench.controller.surroundings(bench.now(), &bench.desk), []);
    assert_eq!(bench.controller.placement().unwrap().scale, 2.0);
}

#[test]
fn without_a_monitor_the_panel_waits_and_comes_back_with_it() {
    let mut bench = Bench::small();
    bench.desk.monitor.set(None);
    let gone = bench.controller.surroundings(bench.now(), &bench.desk);
    assert!(gone.contains(&Command::Hide));
    assert!(gone.contains(&Command::StopTimer(TimerId::Poll)));
    bench.desk.monitor.set(Some(monitor(96)));
    let back = bench.controller.surroundings(bench.now(), &bench.desk);
    assert_eq!(last_shell(&back), ShellGeometry::small(296.0));
    assert!(back.contains(&Command::StartTimer(TimerId::Poll, CURSOR_POLL_MS)));
}

#[test]
fn with_animations_off_the_shell_is_there_at_once() {
    let mut bench = Bench {
        controller: Controller::new(Mode::AutoHide),
        desk: ScriptedDesk::with(monitor(96)),
        ms: 0,
    };
    bench.desk.animations.set(false);
    let _ = bench.controller.start(Tick(0), &bench.desk);
    let out = bench.controller.toggle(bench.now(), &bench.desk);
    assert_eq!(last_shell(&out), ShellGeometry::small(296.0));
    assert!(!out.contains(&Command::StartTimer(TimerId::Frame, FRAME_MS)));
    assert!(!bench.controller.is_animating());
}

#[test]
fn a_full_screen_app_puts_everything_away_and_gives_it_back() {
    let mut bench = Bench::small();
    bench.cursor(ON_NOTCH);
    let on = bench.controller.full_screen(bench.now(), &bench.desk, true);
    assert_eq!(bench.controller.state(), State::Suppressed);
    assert!(on.contains(&Command::StopTimer(TimerId::Poll)));
    assert!(bench.wait(2000).contains(&Command::Hide));

    let off = bench
        .controller
        .full_screen(bench.now(), &bench.desk, false);
    assert_eq!(bench.controller.state(), State::Small);
    assert_eq!(frames(&off).len(), 1);
    assert!(off.contains(&Command::StartTimer(TimerId::Poll, CURSOR_POLL_MS)));
    // The pointer still rests on the notch, and that is told again.
    assert!(off.contains(&Command::StartTimer(TimerId::Reveal(Timer::Rest), REST_MS)));
}

#[test]
fn with_the_mouse_at_rest_the_timer_stops_until_the_mouse_stirs() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    bench.ms += u64::from(CURSOR_IDLE_MS);
    assert_eq!(
        bench.controller.look(bench.now(), &bench.desk),
        [Command::ListenRaw(true), Command::StopTimer(TimerId::Poll),]
    );
    // A timer message that was already under way does nothing.
    assert_eq!(bench.controller.look(bench.now(), &bench.desk), []);
    bench.ms += 60_000;
    assert_eq!(
        bench.raw(3, false),
        [
            Command::ListenRaw(false),
            Command::StartTimer(TimerId::Poll, CURSOR_POLL_MS),
        ]
    );
}

#[test]
fn the_mouse_waking_up_on_the_edge_is_seen_at_once() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    bench.ms += u64::from(CURSOR_IDLE_MS);
    let _ = bench.controller.look(bench.now(), &bench.desk);
    bench.desk.cursor.set(Some(ON_EDGE));
    let out = bench.raw(-1, false);
    assert!(out.contains(&Command::StartTimer(
        TimerId::Reveal(Timer::Dwell),
        DWELL_MS
    )));
    // The mouse stays on: now it is the push that needs it.
    assert!(!out.contains(&Command::ListenRaw(false)));
}

#[test]
fn a_frame_timer_that_is_not_wanted_draws_nothing() {
    let mut bench = Bench::small();
    assert_eq!(bench.controller.frame(bench.now()), []);
}
