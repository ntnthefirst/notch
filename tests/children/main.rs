//! Child processes of the harness: hidden, on a desktop of their own, and
//! never outliving the test that started them.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

mod commands;
mod ownership;
mod panel;
mod updating;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use notch::platform::process::Command;

/// The dev build of the app that cargo made for these tests.
const NOTCH: &str = env!("CARGO_BIN_EXE_notch");

/// Plenty for a process that starts, does one thing and exits, also on a
/// machine that is busy with something else.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long the tests let a child hang before they stop it.
const SHORT: Duration = Duration::from_millis(600);

/// A folder for one test, under the build output, removed afterwards. The
/// spaces in its name make every path in it need quoting.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let name = format!("notch children {test} {}", std::process::id());
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn notch() -> Command {
    Command::new(NOTCH)
}
