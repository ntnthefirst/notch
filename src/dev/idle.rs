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
//! Three times: with the mouse at rest, with a cursor that never stops
//! moving, which keeps the panel looking at it, and with the small notch on
//! screen while a song plays. The song is made up. Its bars are worked out
//! from sound the way they are for real music, but capturing what the PC
//! plays is not in the numbers, and neither is what the window manager does
//! to show the notch.

use std::cell::Cell;
use std::fmt::Write;
use std::io;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::desktop::IsolatedDesktop;
use super::hum::Hum;
use super::usage::{self, Usage};
use crate::app::running::{Parts, Running};
use crate::media::players::MediaEvent;
use crate::media::{Playback, SessionId, Snapshot, Status, TimelineReading, Track, Update};
use crate::panel::desk::{Desk, SystemDesk};
use crate::platform::display::Monitor;
use crate::platform::keys::Held;
use crate::platform::px::PxPoint;
use crate::platform::window::{self, WindowId};
use crate::reveal::State;
use crate::settings::general::Mode;

/// Time for the app to start and for the cursor watcher to go to rest.
const WARM_UP: Duration = Duration::from_secs(5);
/// How long the meters run.
const SPAN: Duration = Duration::from_secs(60);
/// How long the window may take to appear.
const START: Duration = Duration::from_secs(30);
/// A row of the screen far below anything the panel reacts to.
const FAR_BELOW: i32 = 100_000;
/// Longer than the meters run.
const SONG_MS: u64 = 600_000;

/// What goes on while the meters run.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Case {
    MouseAtRest,
    CursorMoving,
    Music,
}

impl Case {
    const ALL: [Self; 3] = [Self::MouseAtRest, Self::CursorMoving, Self::Music];

    const fn name(self) -> &'static str {
        match self {
            Self::MouseAtRest => "hidden and idle, mouse at rest",
            Self::CursorMoving => "hidden and idle, cursor moving",
            Self::Music => "small notch, music playing",
        }
    }

    const fn profile(self) -> &'static str {
        match self {
            Self::MouseAtRest => "idle-rest",
            Self::CursorMoving => "idle-moving",
            Self::Music => "idle-music",
        }
    }
}

/// What one case cost.
struct Watched {
    before: Usage,
    after: Usage,
    /// Frames the panel drew from start to end, the warm-up included.
    frames: u32,
}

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
    fn light_apps(&self) -> bool {
        self.real.light_apps()
    }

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

/// Measures every case and returns the report as text.
pub fn measure() -> io::Result<String> {
    let desktop = IsolatedDesktop::create()?;
    let rate = usage::cycles_per_second()?;
    let cores = thread::available_parallelism()?.get();
    let mut report = String::from(super::WHOLE_APP);
    super::start::measure(&desktop, &mut report)?;
    for case in Case::ALL {
        let watched = watch(&desktop, case)?;
        let used = watched.after.time_since(&watched.before, rate);
        let share = used.as_secs_f64() / SPAN.as_secs_f64() * 100.0;
        // Writing into a string cannot fail.
        let _ = writeln!(
            report,
            "{}, over {} s:\n\
             \x20 processor: {share:.4}% of one core ({:.2} ms), {:.4}% of all {cores}\n\
             \x20 private memory: {:.2} MB\n\
             \x20 handles: {}\n\
             \x20 frames drawn, with the {} s before: {}",
            case.name(),
            SPAN.as_secs(),
            used.as_secs_f64() * 1000.0,
            share / cores as f64,
            watched.after.private_bytes as f64 / (1024.0 * 1024.0),
            watched.after.handles,
            WARM_UP.as_secs(),
            watched.frames,
        );
    }
    Ok(report)
}

/// Runs the app on `desktop` and reads the meters at both ends of the
/// span. The thread that calls this sleeps in between and uses nothing.
fn watch(desktop: &IsolatedDesktop, case: Case) -> io::Result<Watched> {
    let (window_made, made) = mpsc::channel();
    thread::scope(|scope| {
        let app = scope.spawn(move || desktop.run(|| run_app(case, &window_made)));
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
        let frames = match app.join() {
            Ok(outcome) => outcome??,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        readings.map(|(before, after)| Watched {
            before,
            after,
            frames,
        })
    })
}

/// The app as it runs, until the window of its panel is closed. Returns
/// how many frames it drew.
fn run_app(case: Case, window_made: &mpsc::Sender<WindowId>) -> io::Result<u32> {
    let lodging = super::Lodging::new(case.profile());
    let mut settings = super::used_settings();
    let mut parts = Parts::system()?;
    if case == Case::CursorMoving {
        parts.desk = Rc::new(Wandering::new());
    }
    if case == Case::Music {
        settings.general.mode = Mode::AlwaysVisible;
    }
    let running = Running::start(&lodging.0, &settings, parts)?;
    if !running.takes_requests() {
        // Without it the numbers would be of less than the app.
        return Err(io::Error::other(
            "the pipe for helper processes did not start",
        ));
    }
    if let Some(fakes) = running.fakes().filter(|_| case == Case::Music) {
        fakes.listening.hand_to(Box::<Hum>::default());
        fakes.players.tell(song());
    }
    // The receiver only goes away when the measuring has failed already.
    let _ = window_made.send(running.panel().id());
    window::run_loop()?;
    if case == Case::Music && running.panel().state() != State::Small {
        return Err(io::Error::other("the small notch did not stay on screen"));
    }
    Ok(running.panel().take_frame_stats().frames)
}

/// A song that plays for as long as the meters run.
fn song() -> MediaEvent {
    MediaEvent::Update(Update::Added(Box::new(Snapshot {
        id: SessionId(1),
        app_id: "Player.exe".to_owned(),
        track: Track {
            title: "Song".to_owned(),
            artist: "Singer".to_owned(),
            ..Track::default()
        },
        playback: Playback {
            status: Status::Playing,
            rate: 1.0,
            ..Playback::default()
        },
        timeline: Some(TimelineReading {
            start_ms: 0,
            end_ms: SONG_MS,
            min_seek_ms: 0,
            max_seek_ms: SONG_MS,
            position_ms: 0,
            age_ms: 0,
        }),
    })))
}
