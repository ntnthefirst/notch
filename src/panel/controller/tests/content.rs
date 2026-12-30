//! When what stands on the panel is drawn, and that nothing runs once it
//! asks for nothing.

use super::*;
use crate::theme::panel::REDRAW_FIRST_MS;
use crate::ui::Needs;

const MOVING: Needs = Needs {
    animating: true,
    wake_at: None,
};

const fn at(seconds: f64) -> Needs {
    Needs {
        animating: false,
        wake_at: Some(seconds),
    }
}

const FRAMES: Command = Command::StartTimer(TimerId::Frame, FRAME_MS);
const NO_FRAMES: Command = Command::StopTimer(TimerId::Frame);

impl Bench {
    fn drawn(&mut self, needs: Needs) -> Vec<Command> {
        self.controller.drawn(self.now(), needs)
    }

    fn redraw(&mut self) -> Vec<Command> {
        self.controller.redraw(self.now())
    }

    fn due(&mut self) -> Vec<Command> {
        self.controller.content_due(self.now())
    }
}

#[test]
fn frames_follow_each_other_for_as_long_as_something_moves() {
    let mut bench = Bench::small();
    assert_eq!(bench.drawn(MOVING), [FRAMES]);
    assert_eq!(frames(&bench.wait(30)).len(), 3);
    assert_eq!(bench.drawn(Needs::default()), [NO_FRAMES]);
    assert_eq!(bench.wait(30), []);
}

#[test]
fn a_moment_that_was_asked_for_draws_once() {
    let mut bench = Bench::small();
    let now = bench.ms as f64 / 1000.0;
    let wait = Command::StartTimer(TimerId::Content, 500);
    assert_eq!(bench.drawn(at(now + 0.5)), [wait]);
    // The same wish again starts nothing.
    assert_eq!(bench.drawn(at(now + 0.5)), []);
    bench.ms += 200;
    // Rung early, it waits for the rest.
    let rest = Command::StartTimer(TimerId::Content, 300);
    assert_eq!(bench.due(), [rest]);
    bench.ms += 300;
    assert_eq!(frames(&bench.due()).len(), 1);
    assert_eq!(bench.due(), []);
}

#[test]
fn a_change_is_drawn_at_once_but_never_twice_in_one_frame() {
    let mut bench = Bench::small();
    bench.ms += 100;
    assert_eq!(frames(&bench.redraw()).len(), 1);
    // The next one waits for the next frame, and so does a third.
    assert_eq!(bench.redraw(), [FRAMES]);
    assert_eq!(bench.redraw(), []);
    let out = bench.wait(10);
    assert_eq!(frames(&out).len(), 1);
    assert!(out.contains(&NO_FRAMES));
}

#[test]
fn a_hidden_panel_draws_nothing_and_waits_for_nothing() {
    let mut bench = Bench::small();
    let now = bench.ms as f64 / 1000.0;
    bench.drawn(at(now + 60.0));
    let _ = bench.controller.toggle(bench.now(), &bench.desk);
    let gone = bench.wait(2000);
    assert!(gone.contains(&Command::Hide));
    assert!(gone.contains(&Command::StopTimer(TimerId::Content)));
    assert!(gone.contains(&NO_FRAMES));
    assert_eq!(bench.redraw(), []);
    assert_eq!(bench.drawn(MOVING), []);
    assert_eq!(bench.due(), []);
}

#[test]
fn a_frame_that_failed_is_tried_again_and_then_less_and_less() {
    let mut bench = Bench::small();
    bench.drawn(MOVING);
    let out = bench.controller.undrawn(bench.now());
    let retry = |ms| Command::StartTimer(TimerId::Content, ms);
    assert_eq!(out, [retry(REDRAW_FIRST_MS), NO_FRAMES]);
    bench.ms += u64::from(REDRAW_FIRST_MS);
    assert_eq!(frames(&bench.due()).len(), 1);
    let out = bench.controller.undrawn(bench.now());
    assert_eq!(out, [retry(2 * REDRAW_FIRST_MS)]);
    bench.ms += 2 * u64::from(REDRAW_FIRST_MS);
    assert_eq!(frames(&bench.due()).len(), 1);
    // Once it works again, the next trouble starts over.
    assert_eq!(bench.drawn(Needs::default()), []);
    let out = bench.controller.undrawn(bench.now());
    assert_eq!(out, [retry(REDRAW_FIRST_MS)]);
}
