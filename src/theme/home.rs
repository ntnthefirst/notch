//! The home page: three zones side by side. In DIPs.

use super::kit::{CONTROL, GRID, ICON, RADIUS_ROW, SPACE, SPACE_TIGHT, SPACE_WIDE, SPACE_ZONE};
use super::pages::{BAND, BAND_GAP, PAGE_HEIGHT, PAGE_WIDTH, ZONE_GAP};

/// Width of the zone with what plays, on the left, and of the tile on
/// the right. The week takes what is left between them.
pub const MEDIA_WIDTH: f32 = 240.0;
pub const TILE_WIDTH: f32 = 128.0;
/// What that leaves for the week in a panel of the usual size.
pub const WEEK_WIDTH: f32 = PAGE_WIDTH - MEDIA_WIDTH - TILE_WIDTH - 4.0 * ZONE_GAP;

/// The artwork: its side, its corners, and the free space to the words
/// beside it. With large text it makes room for those words.
pub const ARTWORK: f32 = 104.0;
pub const ARTWORK_COMPACT: f32 = 72.0;
pub const ARTWORK_RADIUS: f32 = RADIUS_ROW;
pub const ARTWORK_GAP: f32 = SPACE_ZONE;
/// From this text size on the artwork is the compact one.
pub const COMPACT_TEXT_FROM: f32 = 1.4;

/// The light of the artwork on the shell around it: how far it reaches
/// from the middle of the picture. It stays clear of the top edge of the
/// panel, which has to be as black as the edge of the screen.
pub const GLOW_RADIUS: f32 = 88.0;
/// The colour of that light is taken from this many places in the
/// picture along each side.
pub const GLOW_SAMPLES: u32 = 12;

/// The buttons that steer what plays: the side of play and of the two
/// beside it, the free space between them, and above their row.
pub const PLAY: f32 = 32.0;
pub const SKIP: f32 = CONTROL;
pub const TRANSPORT_SPACE: f32 = SPACE_WIDE;
pub const TRANSPORT_GAP: f32 = SPACE_ZONE;

/// The most lines the title of what plays runs to.
pub const TITLE_LINES: u32 = 2;

/// The hint in the place of the artist while nothing plays: the most
/// lines it runs to, and the free space above it.
pub const HINT_LINES: u32 = 2;
pub const HINT_GAP: f32 = SPACE_TIGHT;

/// The week strip: free space between the month and the first day, the
/// least free space beside a date in its column, the dots under a date
/// (their diameter, the space between two, the space above them, and
/// the most that are shown), and the space under the strip: the usual
/// one, and the one for when large text leaves little room.
pub const MONTH_GAP: f32 = SPACE;
pub const DAY_PAD: f32 = SPACE_TIGHT;
pub const DOT: f32 = 4.0;
pub const DOT_GAP: f32 = 2.0;
pub const DOTS_ABOVE: f32 = SPACE_TIGHT;
pub const DOTS_MAX: usize = 3;
/// How much is left of the colour of a dot under a day that is over.
pub const DOT_PAST: f32 = 0.45;
pub const STRIP_GAP: f32 = SPACE_ZONE;
pub const STRIP_GAP_TIGHT: f32 = SPACE;
/// Days in the strip when there is room for all of them.
pub const DAYS: usize = 7;

/// What is next: how many events show at most, the free space between
/// two, the width of the bar in the colour of the calendar, and the
/// free space beside it.
pub const EVENTS: usize = 2;
pub const EVENT_GAP: f32 = SPACE;
pub const BAR: f32 = 3.0;
pub const BAR_GAP: f32 = SPACE;

/// A sentence in the place of the events: the side of its mark, the
/// free space beside it, and the most lines its small print runs to.
pub const NOTE_MARK: f32 = ICON;
pub const NOTE_GAP: f32 = SPACE;
pub const NOTE_LINES: u32 = 3;

/// The tile: the side of the mark before its label, the free space
/// between the two, under the label, and under the large figure.
pub const TILE_MARK: f32 = ICON;
pub const TILE_ICON_GAP: f32 = 6.0;
pub const TILE_LABEL_GAP: f32 = SPACE;
pub const TILE_FIGURE_GAP: f32 = SPACE_TIGHT;
/// The most lines each of the texts under the figure runs to.
pub const TILE_LINES: u32 = 2;

// The zones sit on the grid and the artwork with its buttons fills the
// height of the page exactly.
const _: () = assert!(WEEK_WIDTH % GRID == 0.0 && WEEK_WIDTH >= 240.0);
const _: () = assert!(ARTWORK + TRANSPORT_GAP + PLAY == PAGE_HEIGHT);
const _: () = assert!(GLOW_RADIUS < BAND + BAND_GAP + ARTWORK / 2.0);
