//! Development and test tooling. Only in builds with the `dev` feature.
//!
//! Everything here works without showing anything: images are drawn in
//! memory, and windows only ever exist on a desktop of their own.

pub mod desktop;
pub mod gallery;
pub mod offscreen;
pub mod scenes;

use std::io;

use crate::cli::DevCommand;

/// Starts the sentence that reports a dev command that could not finish.
pub const COMMAND_FAILED: &str = "The dev command failed";

/// Runs one dev command to its end.
pub fn run(command: &DevCommand) -> io::Result<()> {
    match command {
        DevCommand::Render(dir) => gallery::save_all(dir).map(drop),
    }
}
