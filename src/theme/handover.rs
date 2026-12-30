//! Files that come in from Explorer or from a command line: how many, how
//! long their names may be, and how long the panel waits for the rest.

use super::clock::SECOND_MS;

/// Files taken in one go. The same as one drop on the panel takes: more
/// is not something to keep, convert or send at once.
pub const FILES_MAX: usize = super::shelf::DROP_MAX_FILES;

/// Longest path taken, in UTF-16 units. Windows knows none longer.
pub const PATH_MAX_UNITS: usize = 32_767;

/// How long the panel waits after a file for the next one of the same
/// selection. Explorer starts one helper per selected file, one after the
/// other, so the files of one selection arrive a little apart.
pub const QUIET_MS: u64 = 350;

/// The longest a group of files is held back, counted from its first
/// file. Files that keep trickling in must not keep the group waiting.
pub const HOLD_MAX_MS: u64 = 5 * SECOND_MS;

/// How long a helper waits for the panel to take its connection. The
/// panel serves one helper at a time, and a large selection queues up.
pub const CONNECT_MS: u64 = 5 * SECOND_MS;

/// How long a helper waits for the panel to read its files and answer.
pub const ANSWER_MS: u64 = 2 * SECOND_MS;
