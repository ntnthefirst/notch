//! How long the app takes to be there: from nothing to every part running,
//! and from being asked for to the first picture.
//!
//! On a desktop nobody sees, with a test profile, so without what Windows
//! needs to load the program and without what the real tray, shortcuts and
//! desktop take. The numbers say how fast Notch itself is. What a person
//! waits for on a real screen is for a person to judge.

use std::fmt::Write;
use std::io;
use std::thread;
use std::time::{Duration, Instant};

use super::desktop::IsolatedDesktop;
use crate::app::running::{Parts, Running};
use crate::platform::window;
use crate::reveal::State;

/// How often the panel is asked for. The first time everything that draws
/// still has to be made.
const TIMES: usize = 10;
/// How long any of it may take before something is wrong.
const PATIENCE: Duration = Duration::from_secs(10);

struct Waited {
    /// Until every part runs.
    started: Duration,
    /// From each time the panel was asked for until its first frame.
    shown: Vec<Duration>,
}

/// Measures on `desktop` and adds the lines about it to `report`. Do this
/// before the app ran in this process: whatever ran earlier left Windows
/// with less to load.
pub fn measure(desktop: &IsolatedDesktop, report: &mut String) -> io::Result<()> {
    let waited = desktop.run(|| wait(TIMES))??;
    let ms = |time: &Duration| time.as_secs_f64() * 1000.0;
    let (first, later) = (waited.shown.first(), waited.shown.iter().skip(1).max());
    // Writing into a string cannot fail.
    let _ = writeln!(
        report,
        "start, without loading the program:\n\
         \x20 until every part runs: {:.1} ms\n\
         \x20 asked for until the first frame: {:.1} ms the first time, {:.1} ms at most in {} more",
        ms(&waited.started),
        first.map_or(0.0, ms),
        later.map_or(0.0, ms),
        waited.shown.len().saturating_sub(1),
    );
    Ok(())
}

fn wait(times: usize) -> io::Result<Waited> {
    let lodging = super::Lodging::new("start");
    let began = Instant::now();
    let running = Running::start(&lodging.0, &super::used_settings(), Parts::system()?)?;
    let started = began.elapsed();
    let panel = running.panel();
    let mut shown = Vec::with_capacity(times);
    for _ in 0..times {
        let _ = panel.take_frame_stats();
        let asked = Instant::now();
        panel.toggle();
        until("no first frame", || panel.frame_stats().frames > 0)?;
        shown.push(asked.elapsed());
        until("the notch did not come to rest", || {
            panel.state() == State::Small && !panel.is_animating()
        })?;
        panel.toggle();
        until("the notch did not leave", || {
            !window::is_visible(panel.id())
        })?;
    }
    Ok(Waited { started, shown })
}

/// Handles messages until `there` holds. Fails with `otherwise`.
fn until(otherwise: &str, there: impl Fn() -> bool) -> io::Result<()> {
    let began = Instant::now();
    loop {
        window::pump();
        if there() {
            return Ok(());
        }
        if began.elapsed() > PATIENCE {
            return Err(io::Error::other(otherwise));
        }
        thread::yield_now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_shows_every_time_it_is_asked_for() {
        let desktop = IsolatedDesktop::create().unwrap();
        let waited = desktop.run(|| wait(2)).unwrap().unwrap();
        assert_eq!(waited.shown.len(), 2);
        assert!(waited.shown.iter().all(|time| *time < PATIENCE));
        let left = super::super::Lodging::new("start");
        assert!(!left.0.data_dir().exists());
    }
}
