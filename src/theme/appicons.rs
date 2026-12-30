//! App tiles: the small squares that show which app something comes from.

use std::time::Duration;

use super::Color;

/// Side of the tile on the corner of a picture or beside a line of text,
/// in DIPs.
pub const BADGE_SIDE: f32 = 20.0;
/// Side of the tile at the start of a row in a list.
pub const ROW_SIDE: f32 = 32.0;
/// Side of the tile of an app that can be opened.
pub const LAUNCH_SIDE: f32 = 44.0;

/// Corner radius of a tile, as a share of its side.
pub const CORNER_SHARE: f32 = 0.28;

/// The plate under a glyph or an icon. Solid for now: the glass look of
/// the inner layer replaces it, in `appicons::paint`.
pub const PLATE: Color = Color::rgb(38, 38, 41);
/// The mark of an app on the plate.
pub const INK: Color = Color::rgb(255, 255, 255);
/// The icon that stands for any app. Quieter than a mark, as it says
/// nothing about the app.
pub const QUIET_INK: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.56,
};

/// How much of the side of a tile a round mark spans, and the most any
/// mark spans. Half the size of the mark then stays free on each of its
/// sides, inside the tile: the clear space that owners of marks ask for
/// around them.
pub const GLYPH_SHARE: f32 = 0.5;

/// How much of the side of a tile the icon of an app spans, and the icon
/// that stands in for it. Icons bring free space of their own, so they
/// get more room than a mark.
pub const ICON_SHARE: f32 = 0.625;
/// Largest side an icon is asked for, in pixels: the largest size Windows
/// keeps icons in.
pub const ICON_SIDE_MAX: u32 = 256;

/// The shell draws some icons later than it is asked for them, and says
/// so. This is how long to wait before asking again, and how long to
/// keep asking before the app goes without its icon for now.
pub const ICON_PENDING_PAUSE: Duration = Duration::from_millis(15);
pub const ICON_PENDING_LIMIT: Duration = Duration::from_millis(500);

/// The gray that the darkest part of an icon gets, from 0.0, black, to
/// 1.0. Well above the plate, so that a dark icon still shows on it.
pub const GRAY_FLOOR: f32 = 0.34;
/// The gray that the lightest part of an icon gets.
pub const GRAY_CEILING: f32 = 1.0;
/// The difference between light and dark in an icon that is spread over
/// the whole range from floor to ceiling. An icon with less contrast than
/// this keeps what it has and ends at the ceiling, so one flat dark shape
/// comes out light, not as a gray smudge.
pub const GRAY_MIN_RANGE: f32 = 0.3;
/// The share of the lightest and of the darkest pixels that is left out
/// when the range of an icon is measured, so that a few stray pixels do
/// not decide it.
pub const GRAY_CLIP: f32 = 0.02;

/// Most icons kept ready to draw.
pub const CACHE_ICONS_MAX: usize = 64;
/// Most bytes of pixels kept ready to draw.
pub const CACHE_BYTES_MAX: usize = 1024 * 1024;
/// Most icons that wait to be loaded at once. What is asked for beyond
/// this is asked for again when its tile is next drawn.
pub const PENDING_MAX: usize = 32;
