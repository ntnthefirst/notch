//! The open panel as its pages share it: the band of the page switcher,
//! the room of a page, and how pages are swiped. In DIPs; times in
//! seconds.

use super::appicons::BADGE_SIDE;
use super::kit::{GRID, ICON, ICON_BUTTON, SPACE_TIGHT, SPACE_ZONE};
use super::shell::{OPEN_CORNER, OPEN_HEIGHT, OPEN_WIDTH};

/// Height of the band along the top of the open panel. It belongs to the
/// host: the page switcher stands in it, where the small notch was.
pub const BAND: f32 = SPACE_TIGHT + TAB + SPACE_TIGHT;

/// Free space between the band and the page under it.
pub const BAND_GAP: f32 = SPACE_TIGHT;

/// Free space between the edge of the panel and a page: left, right and
/// below.
pub const MARGIN: f32 = SPACE_ZONE;

/// The room a page has in a panel of the usual size.
pub const PAGE_WIDTH: f32 = OPEN_WIDTH - 2.0 * MARGIN;
pub const PAGE_HEIGHT: f32 = OPEN_HEIGHT - BAND - BAND_GAP - MARGIN;

/// Free space on each side of the hairline between two zones of a page.
pub const ZONE_GAP: f32 = SPACE_ZONE;

/// A tab of the page switcher: the square around its icon, and the free
/// space to the next one. The pointer hits half of that space on each
/// side as well, so that there is no gap to fall through on the way along
/// the row.
pub const TAB: f32 = ICON_BUTTON;
pub const TAB_GAP: f32 = SPACE_TIGHT;
pub const TAB_STEP: f32 = TAB + TAB_GAP;

/// The bubble behind a tab at rest. It is a little larger than
/// the tab, and lies clear of the icons beside it.
pub const BUBBLE_WIDTH: f32 = 36.0;
pub const BUBBLE_HEIGHT: f32 = 30.0;
/// The most the bubble stretches along the way it goes, how much of a
/// DIP it does so for each DIP per second, and how much lower it gets at
/// its longest.
pub const BUBBLE_STRETCH: f32 = 22.0;
pub const BUBBLE_PULL: f32 = 0.036;
pub const BUBBLE_THIN: f32 = 6.0;
/// The size of a bubble while its tab or button is held down.
pub const BUBBLE_SQUEEZE: f32 = 0.92;
/// The size from which a bubble grows that comes up where it is.
pub const BUBBLE_SEED: f32 = 0.7;
/// The size of an icon with a bubble under it and the pointer on it.
pub const ICON_LIFT: f32 = 1.12;
/// For this long after the panel started to open, a bubble that is wanted
/// further off than the next tab comes up there and does not fly in: the
/// pointer may have been there all along. In seconds.
pub const BUBBLE_FRESH: f64 = 0.7;

/// The two buttons at the right end of the band. Their icons end above
/// the right edge of the page, and their bubbles are round and not as
/// bright as the one of the tabs.
pub const CORNER_INSET: f32 = MARGIN - (TAB - ICON) / 2.0;
pub const CORNER_LIGHT: f32 = 0.75;
/// The dot on the gear that says there is a newer version, and the ring
/// around it that keeps it apart from the icon.
pub const MARK: f32 = 6.0;
pub const MARK_RING: f32 = 1.5;

/// The most tabs the switcher is laid out for without getting narrower:
/// every page there is.
pub const TABS_MAX: usize = 12;

/// A press has to travel this far sideways before it turns into a swipe
/// between pages, and that many times further sideways than up or down.
pub const SWIPE_SLOP: f32 = 8.0;
pub const SWIPE_DOMINANCE: f32 = 1.5;

/// The speed of a swipe is measured over the last moves, this far back.
pub const SWIPE_SPEED_WINDOW: f64 = 0.1;

/// Length over which a page fades out at the left and the right edge of
/// the panel while it slides: the margin that a page at rest leaves free.
pub const SLIDE_FADE: f32 = MARGIN;

/// The strip of pages counts as resting on a page within this distance.
pub const SLIDE_REST: f32 = 0.5;

/// While the notch grows from small to open, what the small notch shows
/// is gone by this share of the way, and the open panel starts to show
/// from that share on: the two are never both there in full.
pub const SMALL_GONE_AT: f32 = 0.4;
pub const OPEN_FROM: f32 = 0.3;

/// The tile of an app on the corner of what it plays or shows: its side,
/// how far it sticks out of the corner, and the width of the rim in the
/// colour of the shell that sets it off from the picture.
pub const APP_MARK: f32 = BADGE_SIDE;
pub const APP_MARK_OUT: f32 = SPACE_TIGHT;
pub const APP_MARK_RIM: f32 = 2.0;

/// How far text follows the text size setting, which goes up to 2.25.
/// What the user came to read follows it to the end. A name beside the
/// picture or the figure it belongs to stops at the first of these, and
/// what frames the content, such as a label, a column of dates or a
/// header, at the second: the panel does not grow, and the room they
/// leave is for what is read.
pub const NAME_GROWTH: f32 = 1.5;
pub const FRAME_GROWTH: f32 = 1.25;

// The room of a page sits on the grid, and its lower corners lie inside
// the curve of the panel.
const _: () = assert!(PAGE_WIDTH % GRID == 0.0 && PAGE_HEIGHT % GRID == 0.0);
const _: () =
    assert!(2.0 * (OPEN_CORNER - MARGIN) * (OPEN_CORNER - MARGIN) <= OPEN_CORNER * OPEN_CORNER);
// Twelve tabs fit in the band with room to spare.
const _: () =
    assert!(TABS_MAX as f32 * TAB + (TABS_MAX - 1) as f32 * TAB_GAP <= OPEN_WIDTH - 4.0 * MARGIN);
// And the two buttons in the corner stay clear of them, also of a bubble
// that is stretched out at the last tab.
const _: () = assert!(
    (OPEN_WIDTH + TABS_MAX as f32 * TAB_STEP) / 2.0 + BUBBLE_STRETCH
        <= OPEN_WIDTH - CORNER_INSET - 2.0 * TAB_STEP
);
