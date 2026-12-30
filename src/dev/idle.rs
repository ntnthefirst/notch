//! What the app costs while the panel is hidden and nothing happens: the
//! real windows with their real message loop on a desktop nobody sees, and
//! the meters of the process read a minute apart.
//!
//! The app runs whole, with a test profile: the panel, the hidden window
//! for Windows and the shell, the pipe for the helper processes and the
//! registration for drags are the real ones. The tray, the shortcuts and
//! the watch for full-screen talk to stand-ins, so what the real ones cost
//! is not in these numbers.
//!
//! Twice: once with the mouse at rest, and once with a cursor that never
//! stops moving, which keeps the panel looking at it.

use std::cell::Cell;
use std::fmt::Write;
use std::io;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::desktop::IsolatedDesktop;
use super::usage::{self, Usage};
use crate::app::running::{Parts, Running};
use crate::panel::desk::{Desk, SystemDesk};
use crate::platform::display::Monitor;
use crate::platform::keys::Held;
use crate::platform::px::PxPoint;
use crate::platform::window::{self, WindowId};
use crate::settings::Settings;

/// Time for the app to start and for the cursor watcher to go to rest.
const WARM_UP: Duration = Duration::from_secs(5);
/// How long the meters run.
const SPAN: Duration = Duration::from_secs(60);
/// How long the window may take to appear.
const START: Duration = Duration::from_secs(30);
/// A row of the screen far below anything the panel reacts to.
const FAR_BELOW: i32 = 100_000;

/// The real desktop, except that the cursor is somewhere else at every
/// look, far from the panel. The real cursor is read as well, so the look
/// costs what it costs in use.
struct Wandering {
    real: SystemDesk,
    /// How far the cursor can wander, in pixels.
    room: i32,
    step: Cell<i32>,
}

impl Wandering {
    fn new() -> Self {
        let real = SystemDesk;
        let room = real.monitor().map_or(1, |monitor| monitor.bounds.width());
        Self {
            real,
            room: room.max(1),
            step: Cell::new(0),
        }
    }
}

impl Desk for Wandering {
    fn monitor(&self) -> Option<Monitor> {
        self.real.monitor()
    }

    fn cursor(&self) -> Option<PxPoint> {
        let _ = self.real.cursor();
        let step = (self.step.get() + 1) % self.room;
        self.step.set(step);
        // Along the bottom of a screen that starts where screens usually
        // start: anywhere will do, as long as it is not near the panel.
        Some(PxPoint::new(step, FAR_BELOW))
    }

    fn primary_down(&self) -> bool {
        self.real.primary_down()
    }

    fn held(&self) -> Held {
        self.real.held()
    }

    fn animations(&self) -> bool {
        self.real.animations()
    }

    fn foreground(&self) -> Option<WindowId> {
        self.real.foreground()
    }

    fn give_keyboard_to(&self, _: WindowId) -> bool {
        false
    }
}

/// Measures both cases and returns the report as text.
pub fn measure() -> io::Result<String> {
    let desktop = IsolatedDesktop::create()?;
    let rate = usage::cycles_per_second()?;
    let mut report = String::from(super::WHOLE_APP);
    for (name, moving) in [("mouse at rest", false), ("cursor moving", true)] {
        let (before, after) = watch(&desktop, moving)?;
        let used = after.time_since(&before, rate);
        let share = used.as_secs_f64() / SPAN.as_secs_f64() * 100.0;
        // Writing into a string cannot fail.
        let _ = writeln!(
            report,
            "hidden and idle, {name}, over {} s:\n\
             \x20 processor: {share:.4}% of one core ({:.2} ms)\n\
             \x20 private memory: {:.2} MB\n\
             \x20 handles: {}",
            SPAN.as_secs(),
            used.as_secs_f64() * 1000.0,
            after.private_bytes as f64 / (1024.0 * 1024.0),
            after.handles,
        );
    }
    Ok(report)
}

/// Runs the app on `desktop` and reads the meters at both ends of the
/// span. The thread that calls this sleeps in between and uses nothing.
fn watch(desktop: &IsolatedDesktop, moving: bool) -> io::Result<(Usage, Usage)> {
    let (window_made, made) = mpsc::channel();
    thread::scope(|scope| {
        let app = scope.spawn(move || desktop.run(|| run_app(moving, &window_made)));
        let readings = made
            .recv_timeout(START)
            .map_err(|_| io::Error::other("the app made no window"))
            .and_then(|window| {
                thread::sleep(WARM_UP);
                let before = Usage::now();
                thread::sleep(SPAN);
                let after = Usage::now();
                desktop.run(|| window::ask_to_close(window))??;
                Ok((before?, after?))
            });
        match app.join() {
            Ok(outcome) => outcome??,
            Err(panic) => std::panic::resume_unwind(panic),
        }
        readings
    })
}

/// The app as it runs, until the window of its panel is closed.
fn run_app(moving: bool, window_made: &mpsc::Sender<WindowId>) -> io::Result<()> {
    let profile = super::profile_for(if moving { "idle-moving" } else { "idle-rest" });
    let mut parts = Parts::system()?;
    if moving {
        parts.desk = Rc::new(Wandering::new());
    }
    let running = Running::start(&profile, &Settings::default(), parts)?;
    if !running.takes_requests() {
        // Without it the numbers would be of less than the app.
        return Err(io::Error::other(
            "the pipe for helper processes did not start",
        ));
    }
    // The receiver only goes away when the measuring has failed already.
    let _ = window_made.send(running.panel().id());
    window::run_loop()?;
    drop(running);
    Ok(())
}
