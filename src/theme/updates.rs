//! Limits and waits of looking for a newer version and of putting it in
//! place.

use std::time::Duration;

use super::clock::{DAY_MS, HOUR_MS, MINUTE_MS, SECOND_MS};

/// Longest description of a release that is read.
pub const ANSWER_MAX_BYTES: usize = 1024 * 1024;
/// Largest program that is fetched. Notch itself stays far below it.
pub const PROGRAM_MAX_BYTES: u64 = 32 * 1024 * 1024;
/// Longest wait for a step of a request, and for the whole of it: of the
/// question, and of fetching the program over a slow line.
pub const STEP_MS: u32 = 20_000;
pub const ANSWER_TOTAL_MS: u64 = 30 * SECOND_MS;
pub const PROGRAM_TOTAL_MS: u64 = 15 * MINUTE_MS;

/// How long after the start the first look by itself is.
pub const FIRST_LOOK_MS: u64 = 5 * MINUTE_MS;
/// How long after a look the next one is.
pub const LOOK_EVERY_MS: u64 = DAY_MS;
/// How long after a look that failed the next one is. Every failure after
/// that doubles it, up to the time above.
pub const LOOK_AGAIN_MS: u64 = HOUR_MS;

/// How much of what is new shows in the settings.
pub const NOTES_MAX_CHARS: usize = 900;
pub const NOTES_MAX_LINES: usize = 10;

/// How long a new version runs before it reports that it does.
pub const SETTLED_MS: u64 = 2 * SECOND_MS;
/// How long the old version waits for that report. Windows may look
/// through a program it has not seen before it lets it run.
pub const REPORT_WAIT: Duration = Duration::from_secs(60);
/// How long the new version waits for the old one to be gone.
pub const LEAVE_WAIT: Duration = Duration::from_secs(20);
/// How long a program that was stopped gets to be gone.
pub const STOP_WAIT: Duration = Duration::from_secs(5);
/// How often and how fast giving a file its name back is tried. A virus
/// scanner can hold a file for a moment.
pub const PUT_BACK_TRIES: u32 = 40;
pub const PUT_BACK_PAUSE: Duration = Duration::from_millis(100);
