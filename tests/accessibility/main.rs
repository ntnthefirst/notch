//! A screen reader and the panel, end to end: a window of the panel's kind
//! that shows a page of the kit, and a client of UI Automation that finds
//! its way through it and uses it.
//!
//! All of it runs in a helper process on a hidden desktop. UI Automation
//! keeps things per process and per desktop, and nothing of this may reach
//! the desktop of the user.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

mod ears;
mod page;
mod panel;
mod reader;

use std::env;
use std::ffi::c_void;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use notch::dev::desktop::IsolatedDesktop;
use notch::dev::guard::{self, REFUSAL};
use notch::platform::process::{Command, Outcome};
use windows::Win32::Foundation::BOOL;
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETSCREENREADER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

/// Plenty for what takes a second or two, also on a machine that is busy
/// with something else.
const PATIENCE: Duration = Duration::from_secs(90);

/// Time between two looks at something that is about to happen.
const POLL: Duration = Duration::from_millis(10);

/// Waits until `done` finds what it looks for.
fn wait_for<T>(what: &str, mut done: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + PATIENCE / 6;
    loop {
        if let Some(found) = done() {
            return found;
        }
        assert!(Instant::now() < deadline, "waited in vain for {what}");
        thread::sleep(POLL);
    }
}

/// Whether the user has a screen reader on. It hears of every window,
/// also of one on a desktop that is not shown, and would start to speak.
fn a_screen_reader_runs() -> bool {
    let mut runs = BOOL(0);
    // SAFETY: this question writes one BOOL, to a place that is valid for
    // it, and changes nothing.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENREADER,
            0,
            Some((&raw mut runs).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    asked.is_err() || runs.as_bool()
}

#[test]
fn a_screen_reader_finds_its_way_and_uses_the_panel() {
    if a_screen_reader_runs() {
        println!("skipped: a screen reader is on and would read this out to the user");
        return;
    }
    let output = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("notch accessibility {}.txt", std::process::id()));
    let isolated = IsolatedDesktop::create().unwrap();
    let child = Command::new(env::current_exe().unwrap())
        .arg("--exact")
        .arg("the_reader_and_the_panel")
        .arg("--ignored")
        .arg("--nocapture")
        .on_desktop(isolated.startup_name())
        .output_to(&output)
        .start()
        .unwrap();
    let outcome = child.wait(PATIENCE).unwrap();
    let printed = fs::read_to_string(&output).unwrap_or_default();
    let _ = fs::remove_file(&output);
    assert_eq!(outcome, Outcome::Exited(0), "{printed}");
    // Zero is also what it ends with when there was no test to run.
    assert!(printed.contains("1 passed"), "{printed}");
}

#[test]
#[ignore = "runs in the hidden helper process that the test above starts"]
fn the_reader_and_the_panel() {
    assert!(guard::check(false).is_ok(), "{REFUSAL}");
    let panel = panel::start();
    reader::go_through(&panel);
    panel.end();
}
