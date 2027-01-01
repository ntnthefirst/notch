//! The media page: the picture of what plays, the words and the controls
//! beside it, and the players with the volume. In DIPs.

use super::home;
use super::kit::{
    CHIP, CONTROL, GRID, ICON, RADIUS_ROW, RADIUS_SMALL, ROW, SPACE, SPACE_TIGHT, SPACE_WIDE,
    SPACE_ZONE,
};
use super::pages::{APP_MARK_OUT, BAND, BAND_GAP, PAGE_HEIGHT, PAGE_WIDTH, ZONE_GAP};
use super::shell::OPEN_WIDTH;

/// The artwork: a square as high as the page but for the tile of the app,
/// which sticks out of its corner, then its corners, and the free
/// space to the words beside it.
pub const ARTWORK: f32 = PAGE_HEIGHT - APP_MARK_OUT;
pub const ARTWORK_RADIUS: f32 = RADIUS_ROW;
pub const ARTWORK_GAP: f32 = SPACE_ZONE;
/// How far the light of the artwork reaches from the middle of it. It
/// stays clear of the top edge of the panel.
pub const GLOW_RADIUS: f32 = 108.0;

/// Width of the zone with the players and the volume.
pub const SOUND_WIDTH: f32 = 152.0;
/// What that leaves for the words and the controls.
pub const MIDDLE_WIDTH: f32 = PAGE_WIDTH - ARTWORK - ARTWORK_GAP - SOUND_WIDTH - 2.0 * ZONE_GAP;

/// The frame around the live picture of a window, in the place of the
/// artwork: about 16 to 9, as most video is. The zone with the players
/// makes room for it. Its corners are the ones Windows gives the picture.
pub const LIVE_WIDTH: f32 = 272.0;
pub const LIVE_RADIUS: f32 = RADIUS_SMALL;

/// The title: the most lines it runs to, and the free space between it
/// and the buttons beside it.
pub const TITLE_LINES: u32 = 2;
pub const TITLE_GAP: f32 = SPACE_WIDE;

/// The waveform: the width of a bar and the space between two, the
/// height of a bar at rest, the least and the most height the bars get,
/// and the free space above them.
pub const WAVE_BAR: f32 = 3.0;
pub const WAVE_SPACE: f32 = 3.0;
pub const WAVE_REST: f32 = 2.0;
pub const WAVE_MIN: f32 = 12.0;
pub const WAVE_MAX: f32 = 32.0;
pub const WAVE_GAP: f32 = SPACE;
/// The bars: one for each piece of the sound, low pitch in the middle and
/// the same on both sides of it.
pub const WAVE_BANDS: usize = 28;

/// The timeline: its height, the free space above it and beside the two
/// times, and how far an arrow key moves along it, in seconds.
pub const TIMELINE: f32 = CHIP;
pub const TIMELINE_GAP: f32 = SPACE_TIGHT;
pub const TIME_GAP: f32 = SPACE;
pub const SEEK_PRESS: f32 = 5.0;

/// The controls of the player: the side of play and of the others, the
/// width of the speed, the free space between two and above their row.
pub const PLAY: f32 = home::PLAY;
pub const SKIP: f32 = CONTROL;
pub const SPEED: f32 = 50.0;
pub const TRANSPORT_SPACE: f32 = SPACE;
pub const TRANSPORT_SPACE_TIGHT: f32 = SPACE_TIGHT;
pub const TRANSPORT_GAP: f32 = SPACE_WIDE;
/// The speeds the button goes round, slow to fast.
pub const SPEEDS: [f64; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

/// A player in the list: the side of the tile of its app. The rows are
/// [`ROW`] high, or higher when large text asks for it, with this much
/// free space above and below their words.
pub const PLAYER_ROW: f32 = ROW;
pub const PLAYER_TILE: f32 = 20.0;
pub const PLAYER_PAD: f32 = SPACE_TIGHT;

/// The volume: the height of its row, the free space between mute and the
/// slider, and above the row; the width of the slider beside the controls
/// while a live picture shows.
pub const VOLUME: f32 = CONTROL;
pub const VOLUME_SPACE: f32 = SPACE_TIGHT;
pub const VOLUME_GAP: f32 = SPACE_TIGHT;
pub const VOLUME_WIDTH: f32 = 96.0;

/// The mark before a sentence about something that went wrong, and the
/// free space beside it.
pub const NOTE_MARK: f32 = ICON;
pub const NOTE_GAP: f32 = SPACE;

/// The longest side of the artwork that is kept, in pixels: sharp on a
/// display at 300 percent.
pub const ARTWORK_PIXELS: u32 = 456;

/// A sentence about something that went wrong stays this long, in
/// milliseconds, unless what it is about goes well before that.
pub const TROUBLE_MS: u64 = 6_000;

const _: () = assert!(MIDDLE_WIDTH % GRID == 0.0 && MIDDLE_WIDTH == 340.0);
const _: () = assert!(GLOW_RADIUS < BAND + BAND_GAP + ARTWORK / 2.0);
const _: () = assert!(ARTWORK_PIXELS as f32 >= 3.0 * ARTWORK);
const _: () = assert!(LIVE_WIDTH < OPEN_WIDTH / 2.0);
// Every control there is fits beside the artwork, and with a live picture
// beside mute.
const ALL: f32 = PLAY + 7.0 * SKIP + SPEED + 6.0 * TRANSPORT_SPACE + 2.0 * TRANSPORT_SPACE_TIGHT;
const _: () = assert!(ALL <= MIDDLE_WIDTH);
const _: () = assert!(ALL + SPACE_WIDE + VOLUME <= PAGE_WIDTH - LIVE_WIDTH - ARTWORK_GAP);
// The wave is as wide as the words, or a little less.
const _: () =
    assert!((2 * WAVE_BANDS - 1) as f32 * (WAVE_BAR + WAVE_SPACE) - WAVE_SPACE <= MIDDLE_WIDTH);
