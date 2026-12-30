//! The file shelf: how much it keeps, its drop targets, and the size and
//! number of the thumbnails it shows.

use std::time::Duration;

/// Files the shelf keeps at most. A shelf is for a handful of things in
/// passing; past this it is a folder, and Explorer is better at those.
pub const MAX_ITEMS: usize = 500;

/// Space between two drop targets, in DIPs.
pub const TARGET_GAP: f32 = 12.0;

/// Files read from one drop at most. More than this is not something to
/// keep, convert or send in one go.
pub const DROP_MAX_FILES: usize = 2_000;

/// Longest dropped text that becomes a note, in UTF-16 units. Longer text
/// is refused whole: half a text is not what was dropped.
pub const DROP_MAX_TEXT_UNITS: usize = 262_144;

/// Longest side of a thumbnail on the shelf, in DIPs.
pub const THUMBNAIL_EDGE: f32 = 96.0;

/// Longest side of the enlarged thumbnail that Space shows, in DIPs.
pub const PREVIEW_EDGE: f32 = 512.0;

/// Longest side that is ever asked of the shell, in pixels, whatever the
/// display scaling. One image of this size takes four megabytes.
pub const THUMBNAIL_MAX_EDGE_PX: u32 = 1_024;

/// Bytes of pixels the thumbnail cache holds at most. Room for a full
/// shelf of small thumbnails and a preview, within the memory budget.
pub const THUMBNAIL_CACHE_BYTES: usize = 12 * 1024 * 1024;

/// Thumbnails the cache holds at most, however small they are.
pub const THUMBNAIL_CACHE_ENTRIES: usize = 256;

/// Thumbnails that may be waiting for the worker at once. What does not
/// fit is asked again when it is next drawn.
pub const THUMBNAIL_MAX_WAITING: usize = 32;

/// How long closing waits for a thumbnail that is being made. A shell
/// extension that hangs must not keep the app from closing.
pub const THUMBNAIL_STOP_WAIT: Duration = Duration::from_secs(2);

/// Longest side of the picture that follows the pointer while files are
/// dragged out, in pixels. Room for a shelf thumbnail at the largest
/// display scaling.
pub const DRAG_IMAGE_MAX_EDGE_PX: u32 = 512;

/// How long closing waits for the last save of the list, and for a look
/// at a drive that may not answer.
pub const TRAY_STOP_WAIT: Duration = Duration::from_secs(2);
