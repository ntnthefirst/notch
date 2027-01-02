//! Sizes of the settings window and of the first run, in DIPs.

use super::kit::{CONTROL, SPACE, SPACE_WIDE, SPACE_ZONE};
use crate::geometry::Size;

/// The window when it has never been moved, and the smallest it gets.
pub const DEFAULT_SIZE: Size = Size::new(880.0, 640.0);
pub const MIN_SIZE: Size = Size::new(680.0, 512.0);

/// The column of sections on the left and the air around its rows.
pub const SIDEBAR: f32 = 208.0;
/// The most of the window the list takes, however large the text.
pub const SIDEBAR_SHARE: f32 = 0.38;
pub const SIDEBAR_PAD: f32 = SPACE_WIDE;
pub const SIDEBAR_GAP: f32 = 2.0;

/// Air around the content, and the widest it gets: a readable line.
pub const CONTENT_PAD: f32 = 24.0;
pub const COLUMN: f32 = 640.0;

/// A card of rows: the air inside a row, the least a row is high, the
/// space between a title and its explanation and between cards.
pub const CARD_PAD: f32 = SPACE_ZONE;
pub const ROW_MIN: f32 = 52.0;
pub const ROW_PAD: f32 = 10.0;
pub const WORDS_GAP: f32 = 2.0;
pub const GROUP_GAP: f32 = SPACE_ZONE;
pub const HEAD_GAP: f32 = SPACE;
/// The most lines a title or an explanation runs to.
pub const TITLE_LINES: u32 = 2;
pub const NOTE_LINES: u32 = 12;

/// Words beside a control need at least this room; with less the control
/// goes below them.
pub const WORDS_MIN: f32 = 220.0;
/// Free space between controls of one row, and between words and control.
pub const CONTROL_GAP: f32 = SPACE;
/// The width of one segment of a segmented control at the least.
pub const SEGMENT_MIN: f32 = 72.0;
pub const FIELD_HEIGHT: f32 = CONTROL + 4.0;
/// The most that a paste into a field takes, in bytes: far more than a
/// link is long.
pub const PASTE_MAX_BYTES: usize = 64 * 1024;

/// The dot with the colour of a calendar, and the round target around a
/// colour that can be picked.
pub const DOT: f32 = 10.0;
/// The height of the line with a bar that shows how far something is.
pub const PROGRESS_HEIGHT: f32 = 8.0;
pub const SWATCH: f32 = 28.0;
pub const SWATCH_DOT: f32 = 16.0;
/// A colour that stands out less than this from the card gets a line.
pub const SHAPE_CONTRAST: f32 = 3.0;
pub const SWATCH_RING: f32 = 2.0;

/// The drawing of the home page: its largest width, its height, its
/// corners, and how far the lines in it stay from its edge.
pub const ZONES_WIDTH: f32 = 400.0;
pub const ZONES_HEIGHT: f32 = 72.0;
pub const ZONES_RADIUS: f32 = 10.0;
pub const ZONES_PAD: f32 = 12.0;

/// The first run: its column, and the room of its mark and buttons.
pub const FIRST_COLUMN: f32 = 520.0;
/// The drawing of how the notch opens: its largest size, the least it is
/// still worth drawing at, the outline of the screen, the notch and the
/// pointer, the last two as parts of the screen's height.
pub const ART_WIDTH: f32 = 260.0;
pub const ART_HEIGHT: f32 = 160.0;
pub const ART_LEAST: f32 = 64.0;
pub const ART_LINE: f32 = 2.0;
pub const ART_RADIUS: f32 = 10.0;
pub const ART_NOTCH: (f32, f32) = (0.36, 0.16);
pub const ART_POINTER: f32 = 0.30;
pub const FIRST_PAD: f32 = 32.0;
pub const FIRST_ICON: f32 = 40.0;
