//! From a validated widget to boxes on a card.
//!
//! Pure arithmetic: no window, no font, no drawing. The result says where
//! every text, bar, ring, chart and button goes, so painting is only
//! filling in boxes.
//!
//! Every box starts and ends on the 4 px grid and stays inside the card's
//! padding. Nothing overlaps: what does not fit is left out, from the end,
//! and counted in [`Layout::hidden`]. Text has no width here; a text run is
//! a box and a number of lines, and the painter ends text that is too long
//! for it with an ellipsis.

mod chart;
mod place;

use crate::geometry::{Point, Size};
use crate::json::Value;
use crate::strings::Lang;
use crate::theme::widgets::{
    CARD_PADDING, CARD_PADDING_BLOCK, ELEMENT_GAP, FONT_BODY, FONT_CAPTION, FONT_HEADING,
    FONT_VALUE, GRID, LINE_BODY, LINE_CAPTION, LINE_HEADING, LINE_VALUE,
};

use super::local::checklist::Ticks;
use super::model::{Accent, Widget};
use crate::net::HttpsUrl;

/// A box on the card, in pixels from the card's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    /// Whether `other` lies inside this box, edges included.
    pub fn contains(&self, other: &Self) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.right() <= self.right()
            && other.bottom() <= self.bottom()
    }

    /// Whether the two boxes share any area. Touching edges do not count.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// What a text is, which decides its size and colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The name of the widget, at the top of the card.
    Title,
    Caption,
    Body,
    Heading,
    /// The large number of a stat.
    Value,
    /// The label of a button.
    Button,
}

impl Role {
    pub const fn font_size(self) -> f32 {
        match self {
            Self::Title | Self::Caption => FONT_CAPTION,
            Self::Body | Self::Button => FONT_BODY,
            Self::Heading => FONT_HEADING,
            Self::Value => FONT_VALUE,
        }
    }

    pub const fn line_height(self) -> f32 {
        match self {
            Self::Title | Self::Caption => LINE_CAPTION,
            Self::Body | Self::Button => LINE_BODY,
            Self::Heading => LINE_HEADING,
            Self::Value => LINE_VALUE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

/// A text and the box it must stay in. It takes at most `lines` lines; what
/// does not fit ends in an ellipsis.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    pub rect: Rect,
    pub text: String,
    /// Shown small, right after the text: the unit of a stat.
    pub unit: Option<String>,
    pub role: Role,
    pub align: Align,
    pub lines: u8,
    /// The text holds the placeholder for a value that is not there.
    pub missing: bool,
}

/// One thing to paint.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Text(TextRun),
    /// A track, filled from the left for `fraction` of its width. Without a
    /// fraction the value is not there and only the track shows.
    Bar {
        rect: Rect,
        fraction: Option<f32>,
    },
    /// A circle inside `rect`, filled clockwise from the top.
    Ring {
        rect: Rect,
        stroke: f32,
        fraction: Option<f32>,
    },
    /// A line through `points`, all inside `rect`. Empty without data.
    Line {
        rect: Rect,
        points: Vec<Point>,
    },
    /// Upright bars, all inside `rect`. Empty without data.
    Bars {
        rect: Rect,
        bars: Vec<Rect>,
    },
    /// The box of an item that can be ticked off.
    Check {
        rect: Rect,
        ticked: bool,
    },
    /// The shape of a button. Its label is a text run inside it.
    Button {
        rect: Rect,
    },
}

impl Item {
    pub const fn rect(&self) -> Rect {
        match self {
            Self::Text(run) => run.rect,
            Self::Bar { rect, .. }
            | Self::Ring { rect, .. }
            | Self::Line { rect, .. }
            | Self::Bars { rect, .. }
            | Self::Check { rect, .. }
            | Self::Button { rect } => *rect,
        }
    }
}

/// What a click does. This is all a widget can ever make happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HitAction {
    /// Open this `https` link in the browser.
    Open(HttpsUrl),
    /// Report this action by name.
    Report(String),
    /// Tick this item of a checklist, or clear its tick.
    Toggle(String),
}

/// An area that can be clicked.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub rect: Rect,
    pub action: HitAction,
}

/// What a widget shows at one moment.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    /// The data of the widget's source, once there is any.
    pub data: Option<&'a Value>,
    pub ticks: &'a Ticks,
    pub lang: Lang,
    /// Temperatures in Fahrenheit.
    pub fahrenheit: bool,
}

/// What the place a card is shown in asks of its layout. The default is
/// the card at the usual text size with nothing below it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// How much larger the lines of the title, the captions and the large
    /// figures are.
    pub frame: f32,
    /// How much larger the lines of everything else are.
    pub name: f32,
    /// Height kept free at the bottom of the card.
    pub reserved: f32,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            frame: 1.0,
            name: 1.0,
            reserved: 0.0,
        }
    }
}

impl Room {
    /// The height of a line of `role`, on the grid.
    pub fn line(&self, role: Role) -> f32 {
        let factor = match role {
            Role::Title | Role::Caption | Role::Value => self.frame,
            Role::Body | Role::Heading | Role::Button => self.name,
        };
        (role.line_height() * factor / GRID).ceil() * GRID
    }
}

/// A card, ready to paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub size: Size,
    pub accent: Accent,
    /// In painting order: a button or a ring comes before the text in it.
    pub items: Vec<Item>,
    pub hits: Vec<Hit>,
    /// How many elements, cells and list rows were left out for lack of
    /// room.
    pub hidden: usize,
}

/// Lays out `widget` on a card of its size.
pub fn layout(widget: &Widget, view: &View<'_>) -> Layout {
    layout_in(widget, view, Room::default())
}

/// Lays out `widget` in a place that asks for larger lines or keeps some
/// of the card for itself. What no longer fits is left out, from the end.
pub fn layout_in(widget: &Widget, view: &View<'_>, room: Room) -> Layout {
    let size = widget.size.card();
    let width = size.width - 2.0 * CARD_PADDING;
    let title = widget
        .title
        .render_in(view.data, view.lang, view.fahrenheit);
    let title_line = room.line(Role::Title);
    let mut layout = Layout {
        size,
        accent: widget.accent,
        items: vec![Item::Text(TextRun {
            rect: Rect::new(CARD_PADDING, CARD_PADDING_BLOCK, width, title_line),
            text: title.text,
            unit: None,
            role: Role::Title,
            align: Align::Start,
            lines: 1,
            missing: title.missing,
        })],
        hits: Vec::new(),
        hidden: 0,
    };
    let top = CARD_PADDING_BLOCK + title_line + ELEMENT_GAP;
    let height = size.height - CARD_PADDING_BLOCK - room.reserved - top;
    let area = Rect::new(CARD_PADDING, top, width, height.max(0.0));
    place::column(&widget.elements, area, view, room, &mut layout);
    layout
}

#[cfg(test)]
mod chart_tests;
#[cfg(test)]
mod invariant_tests;
#[cfg(test)]
mod tests;
