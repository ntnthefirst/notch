//! The tray page: the files, what can be done with them, converting them
//! and sending them to a phone. In DIPs.

use super::Color;
use super::kit::{CONTROL, GRID, RADIUS_CARD, RADIUS_ROW, SPACE, SPACE_TIGHT};
use super::pages::{PAGE_HEIGHT, PAGE_WIDTH, ZONE_GAP};
use super::shelf::THUMBNAIL_EDGE;

/// Width of the zone with what can be done, on the right. The files take
/// what is left.
pub const ACTIONS_WIDTH: f32 = 160.0;
/// What that leaves for the files in a panel of the usual size.
pub const FILES_WIDTH: f32 = PAGE_WIDTH - ACTIONS_WIDTH - 2.0 * ZONE_GAP;
/// Free space between two controls of the page.
pub const CONTROL_GAP: f32 = SPACE;

/// A file: its width, the space between two, its corners, and the free
/// space between its edge and its picture.
pub const TILE: f32 = 96.0;
pub const TILE_GAP: f32 = SPACE_TIGHT;
pub const TILE_RADIUS: f32 = RADIUS_ROW;
pub const TILE_PAD: f32 = SPACE_TIGHT;
/// Free space between the picture and the name, and under the name.
pub const NAME_GAP: f32 = SPACE_TIGHT;
pub const NAME_PAD: f32 = 2.0;
/// How high the picture is when the files stand in more than one row.
pub const PICTURE: f32 = 48.0;
/// The least height of a picture in a single row, where it gets all the
/// room the words leave.
pub const PICTURE_LEAST: f32 = 32.0;
/// Free space around a file in a single row.
pub const TILE_PAD_LARGE: f32 = SPACE;
pub const PICTURE_RADIUS: f32 = 4.0;

/// The most lines the name of one file runs to beside its large picture.
pub const NAME_LINES: u32 = 3;
/// The most lines a sentence about something that went wrong runs to.
pub const PROBLEM_LINES: u32 = 3;

/// The three targets while files are dragged over the page: their
/// corners, their icon, the space between icon and word, how much is left
/// of the two the pointer is not over, and how far the icon grows on the
/// one it is over.
pub const TARGET_RADIUS: f32 = RADIUS_CARD;
pub const TARGET_ICON: f32 = 32.0;
pub const TARGET_WORD_GAP: f32 = SPACE;
pub const TARGET_ASIDE: f32 = 0.55;
pub const TARGET_GROWTH: f32 = 0.15;
/// Width of the line around the target the pointer is over.
pub const TARGET_LINE: f32 = 2.0;

/// The code a phone scans: its card, the corners of the card, and its two
/// colours. They are the same under every theme: a camera looks for dark
/// on light.
pub const CODE: f32 = PAGE_HEIGHT;
pub const CODE_RADIUS: f32 = RADIUS_ROW;
pub const CODE_PAPER: Color = Color::rgb(255, 255, 255);
pub const CODE_INK: Color = Color::rgb(0, 0, 0);
/// Width of the zone with what went to the phone and what came from it.
pub const TRAFFIC_WIDTH: f32 = 224.0;
/// From this text size on the names of the files have that zone to
/// themselves, without their sizes.
pub const SIZES_UP_TO: f32 = 1.4;
/// The most lines the warning about the connection runs to.
pub const WARNING_LINES: u32 = 6;

/// Free space above and below the bar of a conversion.
pub const BAR_GAP: f32 = SPACE;
/// The height of a target of a conversion.
pub const CHOICE: f32 = CONTROL;

// Five files side by side fill their zone exactly, and two rows of them
// its height.
const _: () = assert!(5.0 * TILE + 4.0 * TILE_GAP == FILES_WIDTH);
const _: () = assert!(FILES_WIDTH % GRID == 0.0);
const _: () = assert!(TILE <= THUMBNAIL_EDGE);
