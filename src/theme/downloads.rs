//! When a file in the folder with the downloads counts as finished.

use super::clock::SECOND_MS;

/// How the names end that browsers and other programs give a file they are
/// not done with, in lowercase.
pub const PARTIAL: [&str; 5] = [".crdownload", ".part", ".partial", ".download", ".tmp"];

/// A file that is written under its real name has to be left alone for
/// this long.
pub const QUIET_MS: u64 = 750;

/// After how long to look again whether somebody still has a file open,
/// each time.
pub const LOOK_AGAIN_MS: [u64; 4] = [SECOND_MS, 2 * SECOND_MS, 4 * SECOND_MS, 8 * SECOND_MS];

/// Most files that are waited for at a time.
pub const WAITING_MAX: usize = 64;
