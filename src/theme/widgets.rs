//! Widgets: the cards, the spacing inside them, and every limit a widget
//! file and its data source are held to.

use super::Color;
use super::clock::{DAY_MS, HOUR_MS, MINUTE_MS, SECOND_MS};

/// Every box in a card starts and ends on this grid.
pub const GRID: f32 = 4.0;

/// Cards share one height, that of a page, so they line up in a strip
/// inside the open panel. A larger size is a wider card.
pub const CARD_HEIGHT: f32 = 152.0;
pub const CARD_WIDTH_SMALL: f32 = 160.0;
pub const CARD_WIDTH_MEDIUM: f32 = 328.0;
pub const CARD_WIDTH_LARGE: f32 = 496.0;
/// Space between two cards. A medium card is two small ones and this gap.
pub const CARD_GAP: f32 = 8.0;
/// Concentric with the open panel: its corner minus the space around a card.
pub const CARD_CORNER: f32 = 20.0;
/// Free space between the edge of a card and what is on it: left and
/// right, and above and below.
pub const CARD_PADDING: f32 = 12.0;
pub const CARD_PADDING_BLOCK: f32 = 8.0;

/// Space between two elements, and between the title and the first one.
pub const ELEMENT_GAP: f32 = 8.0;
/// Space between the parts of one element, such as a label and its bar.
pub const INNER_GAP: f32 = 4.0;

/// Type: size and line height of each role.
pub const FONT_CAPTION: f32 = 12.0;
pub const LINE_CAPTION: f32 = 16.0;
pub const FONT_BODY: f32 = 14.0;
pub const LINE_BODY: f32 = 20.0;
pub const FONT_HEADING: f32 = 16.0;
pub const LINE_HEADING: f32 = 24.0;
pub const FONT_VALUE: f32 = 28.0;
pub const LINE_VALUE: f32 = 32.0;

pub const BAR_HEIGHT: f32 = 8.0;
pub const RING_DIAMETER: f32 = 48.0;
pub const RING_STROKE: f32 = 6.0;
/// How far the text inside a ring stays from its outer edge.
pub const RING_TEXT_INSET: f32 = 8.0;
pub const LIST_ROW: f32 = 20.0;
/// A row that can be ticked is a control, so it is high enough to hit.
pub const CHECK_ROW: f32 = 24.0;
pub const CHECK_SIZE: f32 = 16.0;
/// Share of a list row that the value on the right may take, in percent.
pub const LIST_VALUE_PERCENT: f32 = 40.0;
/// Share of the line above a bar that its label may take, in percent.
pub const BAR_LABEL_PERCENT: f32 = 60.0;
/// A chart takes the room that is left, between these heights.
pub const CHART_MIN_HEIGHT: f32 = 32.0;
pub const CHART_MAX_HEIGHT: f32 = 96.0;
/// Space between two bars of a bar chart, dropped when bars get thinner
/// than [`GRID`].
pub const CHART_BAR_GAP: f32 = 2.0;
/// Thinnest bar of a bar chart. With more numbers than bars this thin,
/// evenly spread ones are shown.
pub const CHART_BAR_MIN: f32 = 2.0;
pub const BUTTON_HEIGHT: f32 = 28.0;
/// Space between the edge of a button and its label.
pub const BUTTON_PADDING: f32 = 8.0;
pub const BUTTON_CORNER: f32 = 8.0;
/// Narrowest cell of a row. Cells that would get narrower are left out.
pub const CELL_MIN_WIDTH: f32 = 48.0;

/// The widgets page: the room beside the cards for the buttons that turn
/// to more of them and add one, and the side of those buttons.
pub const NAV: f32 = 24.0;
/// The icon before the title of a card, and the free space after it.
pub const TITLE_ICON: f32 = 16.0;
pub const TITLE_ICON_GAP: f32 = 4.0;
/// Width of the line of a chart, and the corners of its bars and of a
/// box that can be ticked.
pub const LINE_WIDTH: f32 = 2.0;
pub const CHART_BAR_CORNER: f32 = 2.0;
pub const CHECK_CORNER: f32 = 4.0;
/// The most lines the sentence about a problem takes on a card.
pub const TROUBLE_LINES: u32 = 2;
/// A tile of the gallery: its icon, and the most lines its name and the
/// note under it run to.
pub const GALLERY_ICON: f32 = 24.0;
pub const GALLERY_NAME_LINES: u32 = 2;
pub const GALLERY_NOTE_LINES: u32 = 3;
pub const GALLERY_COLUMNS: usize = 5;

/// The card in the solid look. Accent colours are checked against it.
pub const CARD_SOLID: Color = Color::rgb(28, 28, 30);
/// Lowest contrast an accent may have against [`CARD_SOLID`].
pub const ACCENT_MIN_CONTRAST: f32 = 4.5;

pub const ACCENT_BLUE: Color = Color::rgb(10, 132, 255);
pub const ACCENT_TEAL: Color = Color::rgb(100, 210, 255);
pub const ACCENT_GREEN: Color = Color::rgb(48, 209, 88);
pub const ACCENT_AMBER: Color = Color::rgb(255, 214, 10);
pub const ACCENT_ORANGE: Color = Color::rgb(255, 159, 10);
pub const ACCENT_RED: Color = Color::rgb(255, 69, 58);
pub const ACCENT_PINK: Color = Color::rgb(255, 55, 95);
pub const ACCENT_PURPLE: Color = Color::rgb(191, 90, 242);

/// The same colours on a light card, in the order of
/// [`Accent`](crate::widgets::model::Accent).
pub const ACCENTS_ON_LIGHT: [Color; 8] = [
    Color::rgb(10, 104, 222),
    Color::rgb(0, 112, 150),
    Color::rgb(20, 118, 50),
    Color::rgb(128, 96, 0),
    Color::rgb(172, 80, 0),
    Color::rgb(200, 32, 24),
    Color::rgb(210, 20, 74),
    Color::rgb(150, 62, 206),
];

/// Largest widget file. A widget is a handful of elements; a larger file is
/// a mistake or an attempt to waste memory.
pub const FILE_MAX_BYTES: usize = 32 * 1024;
/// Most widgets kept in the widgets folder.
pub const WIDGETS_MAX: usize = 32;
/// Most entries of the widgets folder that are looked at.
pub const FOLDER_ENTRIES_MAX: usize = 512;

pub const ID_MAX_CHARS: usize = 40;
pub const TITLE_MAX_CHARS: usize = 40;
pub const LABEL_MAX_CHARS: usize = 60;
pub const UNIT_MAX_CHARS: usize = 12;
pub const TEXT_MAX_CHARS: usize = 240;
/// Longest name of a parameter, a button action or a tick.
pub const NAME_MAX_CHARS: usize = 32;

/// Most elements directly in a card.
pub const ELEMENTS_MAX: usize = 12;
/// Most elements in a card, rows and what they hold included.
pub const ELEMENTS_TOTAL_MAX: usize = 32;
pub const ROW_ITEMS_MAX: usize = 4;
/// A row may hold a row, but that row may not hold another.
pub const ROW_DEPTH_MAX: usize = 2;
pub const LIST_ITEMS_MAX: usize = 12;
pub const TEXT_LINES_MAX: u64 = 4;
/// Most points a chart draws. A longer series is thinned out evenly.
pub const CHART_POINTS_MAX: usize = 120;
/// Largest number a bar, ring or chart takes, either way from zero.
pub const AMOUNT_MAX: f64 = 1e12;
/// Smallest `max` of a bar or a ring. A scale has to have some length.
pub const SCALE_MIN: f64 = 1e-6;

pub const PARAMS_MAX: usize = 8;
pub const PARAM_VALUE_MAX_CHARS: usize = 64;

/// Most `{{...}}` in one text.
pub const TEMPLATE_VALUES_MAX: usize = 8;
pub const PATH_MAX_CHARS: usize = 120;
pub const PATH_MAX_PARTS: usize = 12;
/// Most decimals a number filter shows.
pub const DECIMALS_MAX: u8 = 6;
/// Longest text taken from fetched data for one `{{...}}`.
pub const VALUE_MAX_CHARS: usize = 120;
/// Longest text one template gives. The rest is cut off.
pub const RENDER_MAX_CHARS: usize = 320;
/// Numbers from here on are too long to show and count as missing.
pub const SHOWABLE_BELOW: f64 = 1e15;

/// Longest address a widget file may name, parameters filled in.
pub const URL_MAX_CHARS: usize = 512;

/// Largest answer of a data source.
pub const RESPONSE_MAX_BYTES: usize = 256 * 1024;
/// Deepest nesting accepted in the answer of a data source.
pub const RESPONSE_MAX_DEPTH: usize = 32;
/// How long each step of a request may take: finding the server,
/// connecting, sending, and every wait for more of the answer.
pub const FETCH_TIMEOUT_MS: u32 = 10_000;
/// How long a whole request may take, redirects not included.
pub const FETCH_TOTAL_MS: u64 = 20 * SECOND_MS;

/// A source on the network is asked no more often than this, so a widget
/// cannot hammer a server or use up a free quota.
pub const REFRESH_MIN_MS: u64 = 5 * MINUTE_MS;
pub const REFRESH_DEFAULT_MS: u64 = 15 * MINUTE_MS;
pub const REFRESH_MAX_MS: u64 = DAY_MS;
/// Sources on this computer cost next to nothing and may refresh faster.
pub const LOCAL_REFRESH_MIN_MS: u64 = SECOND_MS;
pub const LOCAL_REFRESH_DEFAULT_MS: u64 = 5 * SECOND_MS;
/// After a failure the wait doubles each time, up to this.
pub const BACKOFF_MAX_MS: u64 = 6 * HOUR_MS;

/// Largest state file of a checklist.
pub const STATE_MAX_BYTES: usize = 8 * 1024;
