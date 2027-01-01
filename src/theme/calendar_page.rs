//! The calendar page: a rail with the month on the left, a strip of days
//! that unfolds into the grid of the month, the agenda of a day, and the
//! line in which an event is typed. In DIPs; times in seconds.

use super::accessibility::TARGET_MIN;
use super::days::DOT;
use super::kit::{
    CONTROL, ICON, ICON_BUTTON, SPACE, SPACE_TIGHT, SPACE_WIDE, SPACE_ZONE, WHEEL_NOTCH,
};
use super::pages::{PAGE_HEIGHT, ZONE_GAP};
use crate::motion::Spring;

/// The rail on the left: the month, the year, and the buttons that move
/// through time. It stays as it is when the strip unfolds.
pub const RAIL: f32 = 64.0;
pub const RAIL_GAP: f32 = SPACE_ZONE;
/// Free space between the two buttons beside each other, and between the
/// two rows of them.
pub const RAIL_BUTTON_GAP: f32 = SPACE;

/// One day of the strip: the width of its column.
pub const COLUMN: f32 = 44.0;
/// Length over which the days fade out towards both ends of the strip.
pub const STRIP_FADE: f32 = 2.0 * COLUMN;
/// Free space under the strip.
pub const STRIP_GAP: f32 = SPACE_WIDE;

/// The month: days in a row, rows of weeks, the size of a day, and the
/// room for the letters above the columns. They are drawn around the middle
/// of it and need no more: a date has air above it in its own row.
pub const DAYS: i64 = 7;
pub const WEEKS: i64 = 6;
pub const CELL_WIDTH: f32 = 32.0;
pub const CELL_HEIGHT: f32 = TARGET_MIN;
pub const LETTERS: f32 = 8.0;
pub const GRID_WIDTH: f32 = DAYS as f32 * CELL_WIDTH;
pub const GRID_HEIGHT: f32 = WEEKS as f32 * CELL_HEIGHT;
/// Where the middle of the date and of the dots under it lies in a day of
/// the month, from its top.
pub const CELL_DATE: f32 = 10.0;
pub const CELL_DOTS: f32 = CELL_HEIGHT - DOT / 2.0 - 1.5;
/// The month fades at the top and the bottom over this length while it
/// makes way for another.
pub const TURN_FADE: f32 = SPACE;
/// How much is left of the ink of a day of the month before or after.
pub const OUTSIDE: f32 = 0.45;

/// The mark behind the day that is looked at: how much narrower than its
/// column it is, and its corners.
pub const MARK_INSET: f32 = 1.0;
/// How far it reaches below the dots of a day on the strip.
pub const MARK_DROP: f32 = 3.0;
pub const MARK_RADIUS: f32 = SPACE;

/// The strip unfolding into the month and folding up again. It can turn
/// around at any point.
pub const UNFOLD: Spring = Spring::new(0.46, 1.0);
/// The strip going to a day that was chosen, and the fastest it may be
/// asked to go there: a day further away starts this many columns off.
pub const GLIDE: Spring = Spring::new(0.38, 1.0);
pub const LEAP: i64 = 14;
/// One month making way for the next, on the rail and in the grid.
pub const TURN: Spring = Spring::new(0.36, 1.0);

/// Which part of the unfolding each thing takes, from 0 to 1: the days
/// beside the week that leave, the columns that close up, the week that
/// goes down to its row, the other weeks that appear, the line to type in
/// that leaves its place and comes back in another, and the agenda that
/// takes the room.
pub const NEIGHBOURS_LEAVE: (f32, f32) = (0.0, 0.3);
pub const COLUMNS_CLOSE: (f32, f32) = (0.0, 0.65);
pub const WEEK_SINKS: (f32, f32) = (0.25, 1.0);
pub const WEEKS_APPEAR: (f32, f32) = (0.4, 0.95);
pub const ENTRY_LEAVES: (f32, f32) = (0.0, 0.25);
pub const ENTRY_RETURNS: (f32, f32) = (0.7, 1.0);
pub const AGENDA_GROWS: (f32, f32) = (0.6, 1.0);

/// The wheel: how far the strip goes for one notch when it turns a touch
/// at a time, and how long a movement has to rest before what it has
/// added up to is forgotten.
pub const PAN_NOTCH: f32 = WHEEL_NOTCH;
pub const WHEEL_REST: f64 = 0.25;

/// Where the agenda begins, from the left of the page.
pub const AGENDA_LEFT: f32 = RAIL + RAIL_GAP + GRID_WIDTH + 2.0 * ZONE_GAP;
/// The slim bar in the colour of the calendar, and the space beside it.
pub const BAR: f32 = 3.0;
pub const BAR_GAP: f32 = SPACE;
/// How much of the colour of a bar is left where the event has not come
/// yet, and in all of it once the event is over.
pub const BAR_REST: f32 = 0.35;
/// The round tick box of a to-do, its line, and the mark in a ticked one.
pub const TICK: f32 = 16.0;
pub const TICK_LINE: f32 = 1.5;
pub const TICK_MARK: f32 = 12.0;
/// How much of its colour fills a ticked box.
pub const TICK_FILL: f32 = 0.35;
/// The line through the title of a to-do that is done.
pub const STRIKE: f32 = 1.0;
/// Free space above and below the words of an event in its row.
pub const EVENT_PAD: f32 = SPACE_TIGHT;
/// Two events fit under the strip: their words begin and end beyond the
/// edge that fades.
pub const EVENT_FADE: f32 = SPACE;

/// The line to type in, and the free space under it.
pub const FIELD: f32 = CONTROL;
pub const ENTRY_GAP: f32 = SPACE;
/// The most colours shown before the names of the calendars.
pub const SWATCHES: usize = 4;

/// What stands under the agenda for a moment: a way back after something
/// was deleted, or what went wrong.
pub const NOTICE_GAP: f32 = SPACE;
pub const NOTICE_ICON: f32 = ICON;

/// Free space above the buttons of one event, and between them.
pub const DETAIL_GAP: f32 = SPACE;
pub const BUTTON_GAP: f32 = SPACE_TIGHT;

// The month with its letters fills the height of the page exactly, and
// its days are as large as something to hit has to be.
const _: () = assert!(LETTERS + GRID_HEIGHT == PAGE_HEIGHT);
// Two buttons fit beside each other on the rail.
const _: () = assert!(2.0 * ICON_BUTTON + RAIL_BUTTON_GAP == RAIL);
