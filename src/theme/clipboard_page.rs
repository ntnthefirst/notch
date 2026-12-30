//! The clipboard page: the search, the list of what was copied, and beside
//! it the one item that is chosen. In DIPs; times in seconds.

use super::kit::{CONTROL, ICON_BUTTON, ROW, SPACE, SPACE_TIGHT};
use super::pages::{PAGE_HEIGHT, PAGE_WIDTH, ZONE_GAP};

/// Width of the zone that shows the chosen item. The list takes the rest.
pub const SIDE_WIDTH: f32 = 216.0;
/// What that leaves for the list in a panel of the usual size.
pub const LIST_WIDTH: f32 = PAGE_WIDTH - SIDE_WIDTH - 2.0 * ZONE_GAP;
/// Free space between the search and the list, and between the buttons.
pub const TOP_GAP: f32 = SPACE_TIGHT;
pub const CONTROL_GAP: f32 = SPACE_TIGHT;
/// Free space between the parts of the chosen item.
pub const SIDE_GAP: f32 = SPACE;

/// The picture or the swatch before the words of a row.
pub const THUMB_WIDTH: f32 = 28.0;
pub const THUMB_HEIGHT: f32 = 20.0;
pub const THUMB_RADIUS: f32 = 4.0;
/// The longest side a picture is decoded to for a row. Wide pictures fill
/// the height of their place too, so this is more than its width.
pub const THUMB_EDGE: f32 = 40.0;

/// The colour that was copied, shown large.
pub const SWATCH_HEIGHT: f32 = 48.0;
pub const SWATCH_RADIUS: f32 = 8.0;
pub const PICTURE_RADIUS: f32 = 8.0;

/// The most lines a text runs to beside the list.
pub const PREVIEW_LINES: u32 = 5;
/// The most lines a sentence about something that went wrong runs to.
pub const PROBLEM_LINES: u32 = 2;
/// Characters of a copied text that are laid out: more than the list or
/// the preview can ever show, and little enough to cost nothing.
pub const ROW_CHARS: usize = 120;
pub const PREVIEW_CHARS: usize = 400;

/// The pointer has to rest on a row this long before that row is the
/// chosen one, so that crossing rows on the way to a button changes
/// nothing.
pub const HOVER_DWELL: f64 = 0.15;

// Three rows are in view, with the edge of a fourth to show there is more.
const _: () = assert!(PAGE_HEIGHT - CONTROL - TOP_GAP >= 3.0 * ROW);
const _: () = assert!(LIST_WIDTH > SIDE_WIDTH && ICON_BUTTON <= CONTROL);
