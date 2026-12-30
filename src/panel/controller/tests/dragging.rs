//! Something dragged to the edge from another program.

use super::*;

/// The edge strip as the window has it: 208 DIPs in its middle, two deep.
const STRIP: Rect = Rect::new(296.0, 0.0, 208.0, 2.0);

impl Bench {
    /// Moves the cursor to the edge with the button held down on the way.
    fn carry_to_the_edge(&mut self) -> Vec<Command> {
        self.desk.primary_down.set(true);
        self.cursor(FAR_AWAY);
        self.cursor(ON_EDGE)
    }

    fn drag_over(&mut self, at: PxPoint) -> Vec<Command> {
        self.controller.drag_over(self.now(), &self.desk, at)
    }

    fn drag_ended(&mut self) -> Vec<Command> {
        self.controller.drag_ended(self.now(), &self.desk)
    }
}

#[test]
fn what_is_carried_to_the_edge_finds_a_solid_strip_and_nothing_else() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    let out = bench.carry_to_the_edge();
    let frame = frames(&out)[0];
    assert_eq!(frame.catch, Some(STRIP));
    assert_eq!(frame.shell.height, 0.0);
    assert_eq!(bench.controller.state(), State::Hidden);
    // Letting go takes the strip away again, and the window with it.
    bench.desk.primary_down.set(false);
    assert!(bench.cursor(ON_EDGE).contains(&Command::Hide));
}

#[test]
fn a_press_on_the_edge_itself_is_for_what_lies_under_it() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    bench.cursor(ON_EDGE);
    bench.desk.primary_down.set(true);
    assert_eq!(frames(&bench.cursor(ON_EDGE)), []);
    // Also while the pointer slides along the edge with the button down.
    assert_eq!(frames(&bench.cursor(PxPoint::new(970, 1))), []);
}

#[test]
fn a_file_over_the_edge_brings_the_panel_out_in_a_moment() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    bench.carry_to_the_edge();
    let out = bench.drag_over(ON_EDGE);
    let dwell = Command::StartTimer(TimerId::Reveal(Timer::Dwell), DRAG_DWELL_MS);
    assert!(out.contains(&dwell));
    // Windows repeats the report while the drag rests; nothing new.
    assert_eq!(bench.drag_over(ON_EDGE), []);
    let out = bench.fire(DRAG_DWELL_MS, Timer::Dwell);
    assert_eq!(bench.controller.state(), State::Small);
    let rest = Command::StartTimer(TimerId::Reveal(Timer::Rest), DRAG_REST_MS);
    assert!(out.contains(&rest));
    bench.fire(DRAG_REST_MS, Timer::Rest);
    assert_eq!(bench.controller.state(), State::Open);
    // The strip stays under the shell while it grows, so the drag never
    // loses the window.
    let grown = bench.wait(2000);
    assert!(
        frames(&grown)
            .iter()
            .all(|frame| frame.catch == Some(STRIP))
    );
}

#[test]
fn the_strip_goes_when_the_drag_does() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    bench.carry_to_the_edge();
    bench.drag_over(ON_EDGE);
    bench.desk.primary_down.set(false);
    bench.desk.cursor.set(Some(FAR_AWAY));
    let out = bench.drag_ended();
    assert!(out.contains(&Command::Hide));
    assert!(out.contains(&Command::StopTimer(TimerId::Reveal(Timer::Dwell))));
    assert_eq!(bench.controller.state(), State::Hidden);
    // A second end of the same drag is nothing.
    assert_eq!(bench.drag_ended(), []);
}

#[test]
fn a_drag_onto_the_notch_that_shows_opens_it_sooner() {
    let mut bench = Bench::small();
    let out = bench.drag_over(ON_NOTCH);
    let rest = Command::StartTimer(TimerId::Reveal(Timer::Rest), DRAG_REST_MS);
    assert!(out.contains(&rest));
    assert_eq!(frames(&out)[0].catch, Some(STRIP));
    bench.desk.cursor.set(Some(FAR_AWAY));
    let out = bench.drag_ended();
    assert_eq!(frames(&out)[0].catch, None);
    assert_eq!(bench.controller.state(), State::Small);
}

#[test]
fn below_a_taskbar_at_the_top_there_is_no_strip_to_keep() {
    let (mut bench, _) = Bench::start(Mode::AutoHide);
    let mut screen = monitor(96);
    screen.work.top = 48;
    bench.desk.monitor.set(Some(screen));
    let _ = bench.controller.surroundings(bench.now(), &bench.desk);
    assert_eq!(frames(&bench.carry_to_the_edge()), []);
}
