//! The home page: up to three widgets side by side. In DIPs; times are in
//! milliseconds.

use super::clock::SECOND_MS;
use super::kit::{
    CONTROL, GRID, HEADER, ICON, RADIUS_ROW, RADIUS_SMALL, SPACE, SPACE_TIGHT, SPACE_WIDE,
    SPACE_ZONE,
};
use super::pages::{APP_MARK_OUT, BAND, BAND_GAP, PAGE_HEIGHT, PAGE_WIDTH, ZONE_GAP};

/// How wide a widget is: at the least, and when it may choose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Width {
    pub least: f32,
    pub liked: f32,
}

impl Width {
    const fn new(least: f32, liked: f32) -> Self {
        Self { least, liked }
    }
}

/// A player, a week, a list, and what is one figure.
pub const MUSIC: Width = Width::new(216.0, 240.0);
pub const WEEK: Width = Width::new(248.0, 272.0);
pub const LIST: Width = Width::new(160.0, 208.0);
pub const FIGURE: Width = Width::new(128.0, 144.0);
pub const TIME: Width = Width::new(136.0, 192.0);

/// Free space between two widgets, with the hairline in its middle.
pub const BETWEEN: f32 = 2.0 * ZONE_GAP;

/// Under the pointer a widget that leads to its page lights up, this far
/// around what is in it.
pub const CARD_OUT: f32 = SPACE;
pub const CARD_OUT_VERTICAL: f32 = SPACE_TIGHT;
pub const CARD_RADIUS: f32 = RADIUS_ROW;

/// The row along the bottom where every widget has its controls, and the
/// free space above it.
pub const CONTROLS: f32 = PLAY;
pub const CONTROLS_GAP: f32 = SPACE_ZONE;

/// A widget that came by rank keeps its place this long before another
/// of a higher rank takes it.
pub const HOLD_MS: u64 = 20 * SECOND_MS;
/// What was ticked or done last stays in sight this long.
pub const LINGER_MS: u64 = 4 * SECOND_MS;
/// When widgets change, how far into the change the old ones are gone
/// and the new ones begin to show.
pub const CHANGE_TURN: f32 = 0.4;

/// The artwork: its side, its corners, and the free space to the words
/// beside it. With large text it makes room for those words, and in a
/// wide place it stands as high as the page with the controls beside it,
/// but for the tile of the app, which sticks out of its corner.
pub const ARTWORK: f32 = 104.0;
pub const ARTWORK_LARGE: f32 = PAGE_HEIGHT - APP_MARK_OUT;
/// The room the words beside the large artwork have at the least.
pub const WORDS_LEAST: f32 = 128.0;
pub const ARTWORK_COMPACT: f32 = 72.0;
pub const ARTWORK_RADIUS: f32 = RADIUS_ROW;
pub const ARTWORK_GAP: f32 = SPACE_ZONE;
/// From this text size on the artwork is the compact one.
pub const COMPACT_TEXT_FROM: f32 = 1.4;

/// The light of the artwork on the shell around it: how far it reaches
/// from the middle of the picture. It stays clear of the top edge of the
/// panel, which has to be as black as the edge of the screen.
pub const GLOW_RADIUS: f32 = 88.0;
pub const GLOW_RADIUS_LARGE: f32 = 112.0;
/// The colour of that light is taken from this many places in the
/// picture along each side.
pub const GLOW_SAMPLES: u32 = 12;

/// The buttons that steer what plays: the side of play and of the two
/// beside it, the free space between them, and above their row.
pub const PLAY: f32 = 32.0;
pub const SKIP: f32 = CONTROL;
pub const TRANSPORT_SPACE: f32 = SPACE_WIDE;

/// The most lines the title of what plays runs to.
pub const TITLE_LINES: u32 = 2;

/// The hint in the place of the artist while nothing plays: the most
/// lines it runs to, and the free space above it.
pub const HINT_LINES: u32 = 2;
pub const HINT_GAP: f32 = SPACE_TIGHT;

/// The week strip: free space between the month and the first day, and
/// the space under the strip: the usual one, and the one for when large
/// text leaves little room.
pub const MONTH_GAP: f32 = SPACE;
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
/// The least free space above its button.
pub const TILE_BUTTON_GAP: f32 = SPACE_TIGHT;
/// The most lines each of the texts under the figure runs to.
pub const TILE_LINES: u32 = 2;

/// The time: how much larger than the largest text it is set, where its
/// place allows, and the free space between it and the date.
pub const CLOCK_SIZES: [f32; 3] = [2.0, 1.5, 1.0];
pub const CLOCK_GAP: f32 = SPACE_TIGHT;
pub const CLOCK_DATE_GAP: f32 = SPACE_ZONE;
/// From this width on the clock has the week under it, and from this one
/// on beside it.
pub const CLOCK_WEEK_FROM: f32 = 232.0;
pub const CLOCK_WIDE_FROM: f32 = 480.0;
/// The share of a wide place the time has.
pub const CLOCK_SHARE: f32 = 0.4;
/// Free space between the week and the quiet actions under it.
pub const ACTIONS_GAP: f32 = 2.0 * SPACE_ZONE;

/// The large ring of a focus session and of the battery. It stands where
/// the artwork does: the side, the line it is drawn with, and the free
/// space to the words beside it, which a place this wide has room for.
pub const DIAL: f32 = ARTWORK;
pub const DIAL_STROKE: f32 = 6.0;
pub const DIAL_GAP: f32 = ARTWORK_GAP;
pub const DIAL_BESIDE_FROM: f32 = DIAL + DIAL_GAP + 88.0;
/// The sign over the figure in the ring.
pub const DIAL_MARK: f32 = ICON;

/// A list: its header, and the height of a row with one line and of one
/// with two.
pub const LIST_HEADER: f32 = HEADER;
pub const LINE_ROW: f32 = 32.0;
pub const TALL_ROW: f32 = 40.0;
pub const TALL_GAP: f32 = SPACE_TIGHT;
pub const ROW_RADIUS: f32 = RADIUS_SMALL;
/// What stands before the words of a row: the sign of a copied thing,
/// and the picture of a file, with their corners and the free space.
pub const LEAD: f32 = CONTROL;
pub const LEAD_TALL: f32 = 32.0;
pub const LEAD_GAP: f32 = SPACE;
/// The most characters of a copied text a row looks at.
pub const ROW_CHARS: usize = 80;

/// A note: the row of an open item, its box with its corners, and the
/// free space to its words. A note without items shows its first lines.
pub const TASK_ROW: f32 = CONTROL;
pub const TASK_BOX: f32 = ICON;
pub const TASK_RADIUS: f32 = 4.0;
pub const TASK_GAP: f32 = SPACE;
pub const NOTE_TITLE_GAP: f32 = SPACE;

// The places sit on the grid, and the widest three fit side by side.
const _: () = assert!(MUSIC.least + WEEK.least + LIST.least + 2.0 * BETWEEN <= PAGE_WIDTH);
const _: () = assert!(WEEK.least % GRID == 0.0 && LIST.least % GRID == 0.0);
// The artwork with its buttons fills the height of the page exactly.
const _: () = assert!(ARTWORK + CONTROLS_GAP + CONTROLS == PAGE_HEIGHT);
const _: () = assert!(GLOW_RADIUS < BAND + BAND_GAP + ARTWORK / 2.0);
const _: () = assert!(GLOW_RADIUS_LARGE < BAND + BAND_GAP + ARTWORK_LARGE / 2.0);
// The two figures fit at their least.
const _: () = assert!(DIAL <= FIGURE.least);
// Rows fill the height a list has under its header exactly.
const _: () = assert!(LIST_HEADER + 4.0 * LINE_ROW == PAGE_HEIGHT);
const _: () = assert!(LIST_HEADER + 3.0 * TALL_ROW + 2.0 * TALL_GAP == PAGE_HEIGHT);
