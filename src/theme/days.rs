//! A day on a strip or in a grid, wherever a page shows days. In DIPs.

use super::kit::SPACE_TIGHT;

/// The least free space beside a date in its column.
pub const DAY_PAD: f32 = SPACE_TIGHT;

/// The dots under a date: their diameter, the space between two, the
/// space above them, and the most that are shown.
pub const DOT: f32 = 4.0;
pub const DOT_GAP: f32 = 2.0;
pub const DOTS_ABOVE: f32 = SPACE_TIGHT;
pub const DOTS_MAX: usize = 3;
/// The hollow ring after them for open to-dos: its outside, and its line.
/// A shape of its own, so it does not lean on colour to be told apart.
pub const RING: f32 = 6.0;
pub const RING_LINE: f32 = 1.25;
/// How far the ring reaches below the dots it stands beside.
pub const RING_BELOW: f32 = (RING - DOT) / 2.0;
/// How much is left of the colour of a dot under a day that is over.
pub const DOT_PAST: f32 = 0.45;
