//! Tuning of conversions: quality, limits and how helper programs are run.

use std::time::Duration;

/// How often a running helper program is looked at.
pub const PROCESS_POLL: Duration = Duration::from_millis(25);
/// How long a stopped helper program gets to disappear.
pub const PROCESS_KILL_WAIT: Duration = Duration::from_secs(5);
/// Most output kept from a helper program, per stream. The end is kept,
/// because that is where a program says what went wrong.
pub const PROCESS_OUTPUT_MAX: usize = 64 << 10;
/// Size of the pipes a helper program writes its output to.
pub const PROCESS_PIPE_BYTES: u32 = 64 << 10;

/// Names tried before giving up on finding a free one.
pub const NAME_ATTEMPTS: u32 = 10_000;
