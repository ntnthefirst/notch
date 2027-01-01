//! What a widget is, once its file has passed the validator.
//!
//! Everything in here is plain data. A widget cannot run anything: its
//! texts are templates, its numbers come from fixed places in its data, and
//! its buttons either open an `https` link or report a name.

use crate::geometry;
use crate::theme::Color;
use crate::theme::widgets as theme;

use super::local::countdown::Countdown;
use super::template::{Params, Template};
use crate::net::HttpsUrl;

/// The name of a widget, which is also the name of its file. Lowercase
/// letters, digits, `-` and `_`, starting with a letter or a digit.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WidgetId(String);

impl WidgetId {
    /// Gives nothing for a text that is not an id. An id is never changed
    /// to make it fit: whoever wrote it must be able to find the widget
    /// back under the name they gave.
    pub fn parse(text: &str) -> Option<Self> {
        let allowed = |byte: u8| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        };
        let starts_well = text
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
        let fits = text.len() <= theme::ID_MAX_CHARS && text.bytes().all(allowed);
        (starts_well && fits && !is_device(text)).then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether Windows keeps this name for a device, so that no file can have it.
fn is_device(name: &str) -> bool {
    let numbered = |prefix: &str| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| matches!(rest.as_bytes(), [b'1'..=b'9']))
    };
    matches!(name, "con" | "prn" | "aux" | "nul") || numbered("com") || numbered("lpt")
}

/// Whether `text` can name a parameter, a button action or a tick:
/// lowercase letters, digits and `_`, starting with a letter.
pub fn is_name(text: &str) -> bool {
    text.len() <= theme::NAME_MAX_CHARS
        && text.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// How much room a card takes. All sizes are equally high.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    /// The card in DIPs.
    pub const fn card(self) -> geometry::Size {
        let width = match self {
            Self::Small => theme::CARD_WIDTH_SMALL,
            Self::Medium => theme::CARD_WIDTH_MEDIUM,
            Self::Large => theme::CARD_WIDTH_LARGE,
        };
        geometry::Size::new(width, theme::CARD_HEIGHT)
    }
}

/// The colour of a widget's bars, rings and charts. A widget picks from
/// this list and cannot bring its own colour, so text and marks stay
/// readable whatever a file says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    Blue,
    Teal,
    Green,
    Amber,
    Orange,
    Red,
    Pink,
    Purple,
}

impl Accent {
    pub const ALL: [Self; 8] = [
        Self::Blue,
        Self::Teal,
        Self::Green,
        Self::Amber,
        Self::Orange,
        Self::Red,
        Self::Pink,
        Self::Purple,
    ];

    /// Its colour on a light card or on a dark one.
    pub const fn color(self, light: bool) -> Color {
        if light {
            return theme::ACCENTS_ON_LIGHT[self as usize];
        }
        match self {
            Self::Blue => theme::ACCENT_BLUE,
            Self::Teal => theme::ACCENT_TEAL,
            Self::Green => theme::ACCENT_GREEN,
            Self::Amber => theme::ACCENT_AMBER,
            Self::Orange => theme::ACCENT_ORANGE,
            Self::Red => theme::ACCENT_RED,
            Self::Pink => theme::ACCENT_PINK,
            Self::Purple => theme::ACCENT_PURPLE,
        }
    }
}

/// Where a widget's data comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// JSON fetched from this address.
    Https(HttpsUrl),
    /// Processor, memory and battery of this computer.
    System,
    /// The time left until a date.
    Countdown(Countdown),
    /// How many items of the widget's own lists are ticked.
    Checklist,
}

impl Source {
    pub const fn is_network(&self) -> bool {
        matches!(self, Self::Https(_))
    }
}

/// A validated widget.
#[derive(Clone, Debug, PartialEq)]
pub struct Widget {
    pub id: WidgetId,
    pub title: Template,
    pub size: Size,
    pub accent: Accent,
    pub params: Params,
    pub source: Option<Source>,
    /// How long the data stays fresh. Nothing when the widget has no
    /// source, or one that only changes when the user acts.
    pub refresh_ms: Option<u64>,
    pub elements: Vec<Element>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Element {
    Text(TextBlock),
    Stat(Stat),
    Progress(Progress),
    Ring(Ring),
    List(List),
    Chart(Chart),
    Button(Button),
    Row(Row),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStyle {
    Body,
    Caption,
    Heading,
}

/// A piece of text of up to `lines` lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextBlock {
    pub text: Template,
    pub style: TextStyle,
    pub lines: u8,
}

/// One large value with a small label above it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat {
    pub label: Option<Template>,
    pub value: Template,
    pub unit: Option<Template>,
}

/// A number a bar, a ring or a chart shows: written in the file, or found
/// in the data under a path.
#[derive(Clone, Debug, PartialEq)]
pub enum Amount {
    Fixed(f64),
    Path(String),
}

/// A bar filled to `value` out of `max`.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub label: Option<Template>,
    /// Shown at the end of the line above the bar, such as `63%`.
    pub text: Option<Template>,
    pub value: Amount,
    pub max: f64,
}

/// A ring filled to `value` out of `max`.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    /// Shown under the ring.
    pub label: Option<Template>,
    /// Shown inside the ring.
    pub text: Option<Template>,
    pub value: Amount,
    pub max: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List {
    pub items: Vec<ListItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    pub label: Template,
    pub value: Option<Template>,
    /// The name of the tick, when the item can be ticked off.
    pub check: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartKind {
    Line,
    Bars,
}

/// The numbers of a chart: written in the file, or a list in the data.
#[derive(Clone, Debug, PartialEq)]
pub enum Series {
    Fixed(Vec<f64>),
    Path(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub values: Series,
    pub kind: ChartKind,
    /// The bottom and the top of the scale. Left out, they follow the data.
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// What a button does. There is nothing else a button can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ButtonAction {
    /// Opens this link in the browser.
    Open(HttpsUrl),
    /// Reports this name to whoever made the widget.
    Report(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub label: Template,
    pub action: ButtonAction,
}

/// Elements side by side, each in a cell of the same width.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub items: Vec<Element>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::palette::LIGHT;

    #[test]
    fn ids_are_lowercase_names() {
        for id in ["weather", "a", "9lives", "github-stars", "my_widget_2"] {
            assert_eq!(WidgetId::parse(id).map(|id| id.0).as_deref(), Some(id));
        }
        assert!(WidgetId::parse(&"a".repeat(theme::ID_MAX_CHARS)).is_some());
    }

    #[test]
    fn anything_else_is_not_an_id() {
        let too_long = "a".repeat(theme::ID_MAX_CHARS + 1);
        for id in [
            "",
            " ",
            "Weather",
            "my widget",
            "-dash",
            "_under",
            ".",
            "..",
            "../weather",
            "a/b",
            "a\\b",
            "a.json",
            "a:b",
            "c:",
            "caf\u{e9}",
            "a\0b",
            "a\n",
            "con",
            "nul",
            "com1",
            "lpt9",
            too_long.as_str(),
        ] {
            assert_eq!(WidgetId::parse(id), None, "{id:?}");
        }
        // Only the exact device names are taken.
        for id in ["console", "com10", "com0", "lpt", "null"] {
            assert!(WidgetId::parse(id).is_some(), "{id}");
        }
    }

    #[test]
    fn names_start_with_a_letter() {
        for name in ["a", "repo", "open_issues", "step2"] {
            assert!(is_name(name), "{name}");
        }
        let too_long = "a".repeat(theme::NAME_MAX_CHARS + 1);
        for name in [
            "",
            "2step",
            "_x",
            "Repo",
            "a-b",
            "a b",
            "a.b",
            too_long.as_str(),
        ] {
            assert!(!is_name(name), "{name:?}");
        }
    }

    #[test]
    fn a_larger_size_is_a_wider_card_on_the_grid() {
        let widths: Vec<f32> = [Size::Small, Size::Medium, Size::Large]
            .iter()
            .map(|size| size.card().width)
            .collect();
        assert!(widths[0] < widths[1] && widths[1] < widths[2]);
        for size in [Size::Small, Size::Medium, Size::Large] {
            let card = size.card();
            assert_eq!(card.height, theme::CARD_HEIGHT);
            assert_eq!(card.width % theme::GRID, 0.0);
            assert_eq!(card.height % theme::GRID, 0.0);
        }
        // Two small cards and the gap between them are as wide as a medium.
        assert_eq!(
            widths[1],
            2.0 * widths[0] + theme::CARD_GAP,
            "medium is two small cards"
        );
    }

    /// Relative luminance as WCAG defines it.
    fn luminance(color: Color) -> f32 {
        let linear = |channel: f32| {
            if channel <= 0.03928 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    }

    #[test]
    fn every_accent_is_readable_on_the_card() {
        for (card, light) in [(theme::CARD_SOLID, false), (LIGHT.shell, true)] {
            let card = luminance(card);
            for accent in Accent::ALL {
                let own = luminance(accent.color(light));
                let contrast = (own.max(card) + 0.05) / (own.min(card) + 0.05);
                assert!(
                    contrast >= theme::ACCENT_MIN_CONTRAST,
                    "{accent:?} has contrast {contrast}"
                );
            }
        }
    }
}
