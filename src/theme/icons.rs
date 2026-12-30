//! The icon family: its grid, and how its lines grow with its size.

/// Side of the square grid the icons are drawn on.
pub const GRID: f32 = 24.0;

/// The sizes the family is made for, in DIPs.
pub const SIZES: [f32; 4] = [16.0, 20.0, 24.0, 32.0];

/// The line width in DIPs of an icon with a side of `s` DIPs is
/// `STROKE_BASE + s * STROKE_PER_DIP`: 1.25 at 16, 1.5 at 20, 1.75 at 24 and
/// 2.25 at 32. Small icons get lines that are a little heavier for their
/// size and large ones a little lighter, so a row of mixed sizes still has
/// one weight.
pub const STROKE_BASE: f32 = 0.25;
pub const STROKE_PER_DIP: f32 = 1.0 / 16.0;
/// Outside this range of sides the line width simply scales with the icon.
pub const STROKE_SMALLEST_SIDE: f32 = 12.0;
pub const STROKE_LARGEST_SIDE: f32 = 48.0;

/// A straight line is put on the pixels as if it were a whole number of
/// pixels wide. It counts as one pixel wider once the part beyond a whole
/// number is larger than this. At a half, a line of a pixel and a half
/// would become two pixels of grey; with this, it keeps one solid pixel
/// until two pixels would each be covered for more than five sixths.
pub const WIDER_FROM: f32 = 2.0 / 3.0;

/// Up to this side in physical pixels, an icon whose slash makes a muddle
/// of its details is drawn from its `-small` drawing, which leaves some
/// out. That is 16 DIPs at 100%.
pub const SIMPLER_UP_TO_PX: f32 = 16.5;

/// Free space between a slash and what it strikes through, as a multiple
/// of the line width.
pub const SLASH_GAP: f32 = 0.8;

/// The part of the play to pause change after which the two halves of the
/// outline are closed shapes of their own.
pub const SEAM_CLOSED_AT: f32 = 0.35;
