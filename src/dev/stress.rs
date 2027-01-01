//! A long run of opening and closing the panel on a desktop nobody sees,
//! with the meters of the process read along the way. What leaks or draws
//! slowly shows up here as a number.
//!
//! The app runs whole, with a test profile, on a made-up monitor and a
//! clock that moves when told. The tray, the shortcuts and the watch for
//! full-screen talk to stand-ins, and a player that is one plays a song.
//! Files are selected in a made-up Explorer, which the notch has an offer
//! for. Every time the panel is open, each page whose part is connected is
//! opened on it.
//!
//! All of it is done twice: with the solid panel, and with the glass one and
//! the window that holds its blur. Nothing composes a desktop nobody sees,
//! so what the glass costs the window manager is not in the numbers. The
//! glass comes second, on top of what the first runs left behind.
//!
//! The run is cut into rounds, with a reading after each. Memory grows in
//! the first round, while Windows fills the stores it keeps for drawing.
//! A leak is what still grows in the last.

use std::fmt::Write;
use std::io;
use std::path::PathBuf;
use std::rc::Rc;

use super::desktop::IsolatedDesktop;
use super::usage::{self, Usage};
use crate::app::parts::glass::Glass;
use crate::app::running::{Parts, Running};
use crate::look::{Chooser, Facts, Look};
use crate::media::players::MediaEvent;
use crate::media::{Playback, SessionId, Snapshot, Status, Track, Update};
use crate::panel::Panel;
use crate::panel::clock::ManualClock;
use crate::panel::desk::ScriptedDesk;
use crate::panel::handler::FrameStats;
use crate::panel::rig;
use crate::platform::display::Monitor;
use crate::platform::px::{PxPoint, PxRect};
use crate::platform::window;
use crate::reveal::State;
use crate::settings::pages::Page;
use crate::smart::front::{FrontWindow, WindowId};
use crate::theme::reveal::{CLOSE_MS, HIDE_MS, REST_MS};

/// The pages whose parts are connected: see `src/app/parts`.
const PAGES: [Page; 12] = [
    Page::Home,
    Page::Calendar,
    Page::Media,
    Page::Tray,
    Page::Clipboard,
    Page::Notes,
    Page::Calls,
    Page::Notifications,
    Page::Ai,
    Page::Widgets,
    Page::Focus,
    Page::Mail,
];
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
    look: Look,
    dpi: u32,
    /// Cycles in a round.
    cycles: u32,
    /// The meters before the first round and after every round.
    readings: Vec<Usage>,
    /// The meters with the panel open at rest, after the last round.
    open: Usage,
    frames: FrameStats,
}

/// The app on a made-up monitor, with a clock that moves when told.
struct Stage {
    running: Running,
    desk: Rc<ScriptedDesk>,
    clock: Rc<ManualClock>,
    chooser: Rc<Chooser>,
    /// Last: the app has to be gone from it before it goes.
    _lodging: super::Lodging,
}

impl Stage {
    /// Only ever call this on a desktop of the test harness: the windows
    /// are real ones.
    fn set(look: Look, dpi: u32) -> io::Result<Self> {
        let desk = Rc::new(ScriptedDesk::with(Monitor {
            bounds: SCREEN,
            work: SCREEN,
            dpi,
        }));
        let clock = Rc::new(ManualClock::default());
        // Not how this PC is set: a run is of the look it says.
        let facts = match look {
            Look::Glass => Facts::IDEAL,
            Look::Solid => Facts::UNKNOWN,
        };
        let glass = Glass::by(move || facts)?;
        let chooser = Rc::clone(&glass.chooser);
        let parts = Parts {
            desk: desk.clone(),
            clock: clock.clone(),
            glass,
            ..Parts::system()?
        };
        let lodging = super::Lodging::new(&format!("stress-{}-{dpi}", name_of(look)));
        let running = Running::start(&lodging.0, &super::used_settings(), parts)?;
        if let Some(fakes) = running.fakes() {
            fakes.players.tell(song());
            // Files are selected in the app in front, so every time the
            // panel comes it asks for them and has something to offer.
            fakes.front.put(Some(explorer()));
            fakes.front.select(Ok(vec![PathBuf::from("foto.png")]));
        }
        window::pump();
        Ok(Self {
            running,
            desk,
            clock,
            chooser,
            _lodging: lodging,
        })
    }

    fn panel(&self) -> &Panel {
        self.running.panel()
    }

    fn pass(&self, ms: u64) {
        rig::pass(self.panel(), &self.clock, ms);
        // The compositor does its work on the queue of this thread.
        window::pump();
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
    for look in [Look::Solid, Look::Glass] {
        for dpi in SCALINGS {
            let run = desktop.run(|| run_at(look, dpi, ROUNDS, CYCLES))??;
            describe(&run, rate, &mut report);
        }
    }
    Ok(report)
}

const fn name_of(look: Look) -> &'static str {
    match look {
        Look::Glass => "glass",
        Look::Solid => "solid",
    }
}

fn run_at(look: Look, dpi: u32, rounds: u32, cycles: u32) -> io::Result<Run> {
    let stage = Stage::set(look, dpi)?;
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
    come_out(&stage)?;
    let open = Usage::now()?;
    if look == Look::Glass && stage.chooser.look() != Look::Glass {
        return Err(stuck("the glass failed, so these are not its numbers"));
    }
    Ok(Run {
        look,
        dpi,
        cycles,
        readings,
        open,
        frames: stage.panel().take_frame_stats(),
    })
}

/// Explorer, as the app the user works in.
fn explorer() -> FrontWindow {
    FrontWindow {
        window: WindowId::from_raw(1),
        process: "explorer.exe".to_owned(),
        window_class: "CabinetWClass".to_owned(),
    }
}

/// Something that plays, so that the pages have something to show.
fn song() -> MediaEvent {
    MediaEvent::Update(Update::Added(Box::new(Snapshot {
        id: SessionId(1),
        app_id: "Player.exe".to_owned(),
        track: Track {
            title: "Song".to_owned(),
            ..Track::default()
        },
        playback: Playback {
            status: Status::Playing,
            rate: 1.0,
            ..Playback::default()
        },
        timeline: None,
    })))
}

/// One cycle: out, open under the pointer, every page, closed after it
/// left, hidden.
fn cycle(stage: &Stage) -> io::Result<()> {
    come_out(stage)?;
    for page in PAGES {
        stage.panel().open_page(page);
        stage.pass(SETTLE_MS);
    }
    expect(stage, State::Open)?;
    stage.point_at(PxPoint::new(SCREEN.left, SCREEN.bottom - 1));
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

/// Brings the panel out and opens it under the pointer.
fn come_out(stage: &Stage) -> io::Result<()> {
    let placement = stage
        .panel()
        .placement()
        .ok_or_else(|| stuck("no monitor"))?;
    let notch = placement.notch;
    let on_notch = PxPoint::new(
        notch.left + notch.width() / 2,
        notch.top + notch.height() / 2,
    );
    stage.panel().toggle();
    stage.pass(SETTLE_MS);
    expect(stage, State::Small)?;
    stage.point_at(on_notch);
    stage.pass(u64::from(REST_MS) + SETTLE_MS);
    expect(stage, State::Open)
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
        "{}, scaling {}%: {} rounds of {} cycles, {} frames\n\
         \x20 draw time per frame: {average:.3} ms on average, {longest:.3} ms at most\n\
         \x20 processor time per frame: at most {worked:.3} ms\n\
         \x20 hidden, at the start and after every round, and open:\n\
         \x20   private memory in MB: {}\n\
         \x20   handles: {}\n\
         \x20   drawing objects: {}\n\
         \x20   desktop objects: {}",
        name_of(run.look),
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
    let values: Vec<String> = run.readings.iter().map(&meter).collect();
    format!("{}; open {}", values.join(", "), meter(&run.open))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_cycles_run_clean_and_leave_numbers() {
        let desktop = IsolatedDesktop::create().unwrap();
        let run = desktop
            .run(|| run_at(Look::Solid, 144, 2, 1))
            .unwrap()
            .unwrap();
        assert_eq!(run.readings.len(), 3);
        assert!(run.frames.frames > 20);
        assert!(run.frames.longest >= run.frames.total / run.frames.frames);
        let mut report = String::new();
        describe(&run, usage::cycles_per_second().unwrap(), &mut report);
        assert!(report.starts_with("solid, scaling 150%: 2 rounds of 1 cycles, "));
        assert_eq!(report.lines().count(), 8);
    }
}
