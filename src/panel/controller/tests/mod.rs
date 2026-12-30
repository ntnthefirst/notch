//! A bench to run the controller on: a made-up desktop and a clock that
//! moves when told.

mod content;
mod desktop;
mod dragging;
mod pointer;
mod revealing;

use super::*;
use crate::panel::desk::ScriptedDesk;
use crate::panel::presenter::Frame;
use crate::platform::display::Monitor;
use crate::platform::message::{Button, PointerEvent};
use crate::platform::px::{PxRect, PxSize};
use crate::shell::ShellGeometry;
use crate::theme::panel::{CURSOR_IDLE_MS, CURSOR_POLL_MS, FRAME_MS};
use crate::theme::reveal::{
    CLOSE_MS, DRAG_DWELL_MS, DRAG_REST_MS, DWELL_MS, HIDE_MS, PUSH_SETTLE_MS, REST_MS,
};

/// A full HD monitor without scaling: the window is at 560..1360, the edge
/// strip at 856..1064 and two pixels deep, the notch at 844..1076.
const SCREEN: PxRect = PxRect::new(0, 0, 1920, 1080);
const ON_EDGE: PxPoint = PxPoint::new(960, 0);
const ON_NOTCH: PxPoint = PxPoint::new(960, 16);
const FAR_AWAY: PxPoint = PxPoint::new(100, 700);
/// The middle of the small notch, counted from the corner of the window.
const NOTCH_IN_WINDOW: PxPoint = PxPoint::new(400, 16);

fn monitor(dpi: u32) -> Monitor {
    Monitor {
        bounds: SCREEN,
        work: SCREEN,
        dpi,
    }
}

struct Bench {
    controller: Controller,
    desk: ScriptedDesk,
    ms: u64,
}

impl Bench {
    fn start(mode: Mode) -> (Self, Vec<Command>) {
        let mut bench = Self {
            controller: Controller::new(mode),
            desk: ScriptedDesk::with(monitor(96)),
            ms: 0,
        };
        let out = bench.controller.start(Tick(0), &bench.desk);
        (bench, out)
    }

    fn now(&self) -> Tick {
        Tick(self.ms * 1000)
    }

    fn cursor(&mut self, at: PxPoint) -> Vec<Command> {
        self.desk.cursor.set(Some(at));
        self.controller.look(self.now(), &self.desk)
    }

    /// Lets time pass, drawing a frame every ten milliseconds.
    fn wait(&mut self, ms: u64) -> Vec<Command> {
        let mut out = Vec::new();
        for _ in 0..ms / 10 {
            self.ms += 10;
            out.extend(self.controller.frame(self.now()));
        }
        out
    }

    fn fire(&mut self, after: u32, timer: Timer) -> Vec<Command> {
        self.ms += u64::from(after);
        self.controller.timer(self.now(), &self.desk, timer)
    }

    fn raw(&mut self, dy: i32, primary_pressed: bool) -> Vec<Command> {
        let report = RawMouse {
            dx: 0,
            dy,
            primary_pressed,
        };
        self.controller.raw_mouse(self.now(), &self.desk, report)
    }

    fn pointer(&mut self, event: PointerEvent, at: PxPoint) -> Vec<Command> {
        self.controller
            .pointer(self.now(), &self.desk, event, at, false)
    }

    /// A bench with the small notch out and at rest, the pointer away.
    fn small() -> Self {
        let (mut bench, _) = Self::start(Mode::AutoHide);
        let _ = bench.controller.toggle(bench.now(), &bench.desk);
        bench.wait(2000);
        assert_eq!(bench.controller.state(), State::Small);
        bench
    }

    /// The same with the panel open and the pointer on it.
    fn open() -> Self {
        let mut bench = Self::small();
        bench.cursor(ON_NOTCH);
        bench.fire(REST_MS, Timer::Rest);
        bench.wait(2000);
        assert_eq!(bench.controller.state(), State::Open);
        bench
    }
}

fn frames(out: &[Command]) -> Vec<Frame> {
    out.iter()
        .filter_map(|command| match command {
            Command::Present(frame) => Some(*frame),
            _ => None,
        })
        .collect()
}

fn last_shell(out: &[Command]) -> ShellGeometry {
    frames(out).last().unwrap().shell
}
