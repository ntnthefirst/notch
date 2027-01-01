//! What the small notch shows: one thing at each end, on true black. In
//! DIPs.

use super::kit::{CHIP, GRID, RING_SMALL, SPACE, SPACE_TIGHT, SPACE_WIDE};
use super::shell::{SMALL_CORNER, SMALL_HEIGHT};

/// Free space between the ends of the notch and what it shows.
pub const PAD: f32 = SPACE_WIDE;

/// The square at the start of the notch: a thumbnail of the artwork, an
/// icon, a ring.
pub const SLOT: f32 = 20.0;
/// The thumbnail has the corner of the notch, less the space around it.
pub const ART_RADIUS: f32 = SMALL_CORNER - (SMALL_HEIGHT - SLOT) / 2.0;
pub const ICON: f32 = 16.0;
pub const RING: f32 = RING_SMALL;

/// The round buttons of a reminder, and the space between them. The
/// second one stands as far from the end as from the top.
pub const BUTTON: f32 = CHIP;
pub const BUTTON_GAP: f32 = SPACE_TIGHT;
pub const BUTTON_PAD: f32 = (SMALL_HEIGHT - BUTTON) / 2.0;

/// How long a reminder stays on the small notch before it leaves by
/// itself, in milliseconds.
pub const REMINDER_MS: u64 = 60_000;

/// Free space between the slot and the words beside it.
pub const GAP: f32 = SPACE;

/// The waveform: the width of a bar, the space between two, the height
/// of the tallest, and of one at rest.
pub const WAVE_BAR: f32 = 2.0;
pub const WAVE_GAP: f32 = 2.0;
pub const WAVE_HEIGHT: f32 = 14.0;
/// A bar this share of the full height, or more, is still in full colour
/// while the bars come down: four times as high as that counts as lit.
pub const WAVE_LIT: f32 = 4.0;
pub const WAVE_REST: f32 = 2.0;

/// A text between the two ends is left out when less than this is left
/// for it: a word cut down to an ellipsis says nothing.
pub const MIDDLE_MIN: f32 = 32.0;

/// One line of text is at most this high, however large the text size
/// setting makes it: the notch does not grow.
pub const TEXT_LINE_MAX: f32 = 24.0;

/// Remaining time is shown to the second from this long before the end,
/// in milliseconds; before that to the minute.
pub const SECONDS_FROM_MS: u64 = 60_000;

/// After the wheel changed the volume, the notch shows the volume for
/// this long, in seconds.
pub const ECHO_SECONDS: f64 = 1.5;
/// The volume that was asked for counts as the volume for this long, in
/// milliseconds: the device takes a moment to report it back.
pub const VOLUME_TRUST_MS: u64 = 1_000;
/// From this volume up, the speaker is drawn with all its waves.
pub const VOLUME_LOUD: f32 = 0.5;

const _: () = assert!(SLOT % GRID == 0.0 && SLOT < SMALL_HEIGHT);
const _: () = assert!(WAVE_HEIGHT <= SLOT);
const _: () = assert!(TEXT_LINE_MAX <= SMALL_HEIGHT - 2.0 * GRID);
