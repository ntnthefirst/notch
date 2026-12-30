//! A long run of opening and closing the panel on a desktop nobody sees,
//! with the meters of the process read along the way. What leaks or draws
//! slowly shows up here as a number.
//!
//! The app runs whole, with a test profile, on a made-up monitor and a
//! clock that moves when told. The tray, the shortcuts and the watch for
//! full-screen talk to stand-ins.
//!
//! The run is cut into rounds, with a reading after each. Memory grows in
//! the first round, while Windows fills the stores it keeps for drawing.
//! A leak is what still grows in the last.

use std::fmt::Write;
use std::io;
use std::rc::Rc;

use super::desktop::IsolatedDesktop;
use super::usage::{self, Usage};
use crate::app::running::{Parts, Running};
use crate::panel::Panel;
use crate::panel::clock::ManualClock;
use crate::panel::desk::ScriptedDesk;
use crate::panel::handler::FrameStats;
use crate::panel::rig;
use crate::platform::display::Monitor;
use crate::platform::px::{PxPoint, PxRect};
use crate::platform::window;
use crate::reveal::State;
use crate::settings::Settings;
use crate::theme::reveal::{CLOSE_MS, HIDE_MS, REST_MS};

/// How often the panel opens and closes between two readings.
const CYCLES: u32 = 100;
/// How many times that is done.
const ROUNDS: u32 = 3;
/// Long enough for any animation to come to rest, in milliseconds.
const SETTLE_MS: u64 = 1000;
/// The screens the run is done on: full HD, and the same at 200%, where
/// every frame has four times the pixels.
const SCALINGS: [u32; 2] = [96, 192];
const SCREEN: PxRect = PxRect::new(0, 0, 1920, 1080);

/// What one run measured.
struct Run {
    dpi: u32,
    /// Cycles in a round.
    cycles: u32,
    /// The meters before the first round and after every round.
    readings: Vec<Usage>,
    frames: FrameStats,
}

/// The app on a made-up monitor, with a clock that moves when told.
struct Stage {
    running: Running,
    desk: Rc<ScriptedDesk>,
    clock: Rc<ManualClock>,
}

impl Stage {
    /// Only ever call this on a desktop of the test harness: the windows
    /// are real ones.
    fn set(dpi: u32) -> io::Result<Self> {
        let desk = Rc::new(ScriptedDesk::with(Monitor {
            bounds: SCREEN,
            work: SCREEN,
            dpi,
        }));
        let clock = Rc::new(ManualClock::default());
        let parts = Parts {
            desk: desk.clone(),
            clock: clock.clone(),
            ..Parts::system()?
        };
        let profile = super::profile_for(&format!("stress-{dpi}"));
        let running = Running::start(&profile, &Settings::default(), parts)?;
        Ok(Self {
            running,
            desk,
            clock,
        })
    }

    fn panel(&self) -> &Panel {
        self.running.panel()
    }

    fn pass(&self, ms: u64) {
        rig::pass(self.panel(), &self.clock, ms);
    }

    fn point_at(&self, cursor: PxPoint) {
        rig::point_at(self.panel(), &self.desk, &self.clock, Some(cursor));
    }
}

/// Runs the cycles and returns the report as text.
pub fn run() -> io::Result<String> {
    let desktop = IsolatedDesktop::create()?;
    let rate = usage::cycles_per_second()?;
    let mut report = String::from(super::WHOLE_APP);
    for dpi in SCALINGS {
        let run = desktop.run(|| run_at(dpi, ROUNDS, CYCLES))??;
        describe(&run, rate, &mut report);
    }
    Ok(report)
}

fn run_at(dpi: u32, rounds: u32, cycles: u32) -> io::Result<Run> {
    let stage = Stage::set(dpi)?;
    // Room for every reading now, so that keeping them costs no memory
    // while the meters run.
    let mut readings = Vec::with_capacity(rounds as usize + 1);
    readings.push(Usage::now()?);
    for _ in 0..rounds {
        for _ in 0..cycles {
            cycle(&stage)?;
        }
        readings.push(Usage::now()?);
    }
    Ok(Run {
        dpi,
        cycles,
        readings,
        frames: stage.panel().take_frame_stats(),
    })
}

/// One cycle: out, open under the pointer, closed after it left, hidden.
fn cycle(stage: &Stage) -> io::Result<()> {
    let placement = stage
        .panel()
        .placement()
        .ok_or_else(|| stuck("no monitor"))?;
    let notch = placement.notch;
    let on_notch = PxPoint::new(
        notch.left + notch.width() / 2,
        notch.top + notch.height() / 2,
    );
    let away = PxPoint::new(SCREEN.left, SCREEN.bottom - 1);

    stage.panel().toggle();
    stage.pass(SETTLE_MS);
    expect(stage, State::Small)?;
    stage.point_at(on_notch);
    stage.pass(u64::from(REST_MS) + SETTLE_MS);
    expect(stage, State::Open)?;
    stage.point_at(away);
    // The notch only stays for a moment once the panel has closed.
    stage.pass(u64::from(CLOSE_MS) + u64::from(HIDE_MS) / 2);
    expect(stage, State::Small)?;
    stage.pass(u64::from(HIDE_MS) + SETTLE_MS);
    expect(stage, State::Hidden)?;
    if window::is_visible(stage.panel().id()) {
        return Err(stuck("the window stayed on screen"));
    }
    Ok(())
}

fn expect(stage: &Stage, state: State) -> io::Result<()> {
    let found = stage.panel().state();
    if found == state {
        Ok(())
    } else {
        Err(stuck(&format!(
            "the panel is {found:?} where it should be {state:?}"
        )))
    }
}

fn stuck(what: &str) -> io::Error {
    io::Error::other(format!("the stress run went wrong: {what}"))
}

fn describe(run: &Run, rate: f64, report: &mut String) {
    let (Some(first), Some(last)) = (run.readings.first(), run.readings.last()) else {
        return;
    };
    let frames = f64::from(run.frames.frames.max(1));
    let average = run.frames.total.as_secs_f64() * 1000.0 / frames;
    let longest = run.frames.longest.as_secs_f64() * 1000.0;
    // Everything the process did in the run, drawing or not, so the real
    // figure for a frame is lower still.
    let worked = last.time_since(first, rate).as_secs_f64() * 1000.0 / frames;
    let megabytes = |usage: &Usage| format!("{:.2}", usage.private_bytes as f64 / 1_048_576.0);
    // Writing into a string cannot fail.
    let _ = writeln!(
        report,
        "scaling {}%: {} rounds of {} cycles, {} frames\n\
         \x20 draw time per frame: {average:.3} ms on average, {longest:.3} ms at most\n\
         \x20 processor time per frame: at most {worked:.3} ms\n\
         \x20 at the start and after every round:\n\
         \x20   private memory in MB: {}\n\
         \x20   handles: {}\n\
         \x20   drawing objects: {}\n\
         \x20   desktop objects: {}",
        run.dpi * 100 / 96,
        run.readings.len().saturating_sub(1),
        run.cycles,
        run.frames.frames,
        series(run, megabytes),
        series(run, |usage| usage.handles.to_string()),
        series(run, |usage| usage.gdi_objects.to_string()),
        series(run, |usage| usage.user_objects.to_string()),
    );
}

/// One meter of every reading of a run, in order.
fn series(run: &Run, meter: impl Fn(&Usage) -> String) -> String {
    let values: Vec<String> = run.readings.iter().map(meter).collect();
    values.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_cycles_run_clean_and_leave_numbers() {
        let desktop = IsolatedDesktop::create().unwrap();
        let run = desktop.run(|| run_at(144, 2, 1)).unwrap().unwrap();
        assert_eq!(run.readings.len(), 3);
        assert!(run.frames.frames > 20);
        assert!(run.frames.longest >= run.frames.total / run.frames.frames);
        let mut report = String::new();
        describe(&run, usage::cycles_per_second().unwrap(), &mut report);
        assert!(report.starts_with("scaling 150%: 2 rounds of 1 cycles, "));
        assert_eq!(report.lines().count(), 8);
    }
}
