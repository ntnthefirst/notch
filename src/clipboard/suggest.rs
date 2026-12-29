//! The one thing an item offers to do.
//!
//! A suggestion is data: a label, and what a click on it would do. Nothing
//! is done here, and nothing is done anywhere before that click.
//!
//! Links, colours, calculations, dates and addresses each get one. Plain
//! text, code, pictures and files get none: nothing fits them all.

use std::fmt;

use super::calc::Decimal;
use super::classify::colour::{Colour, Notation};
use super::classify::datetime::When;
use super::classify::{self, address, colour, datetime, link};
use super::item::{Item, Kind};
use crate::strings::Text;

/// What a click on a suggestion asks for.
#[derive(Clone, PartialEq, Eq)]
pub enum Action {
    /// Open this address in the browser.
    OpenLink(String),
    /// Put this text on the clipboard. The page shows it beside the
    /// label, so the answer to a sum is read without a click.
    CopyText(String),
    /// Start a new calendar entry at this moment.
    AddToCalendar(When),
    /// Look this place up on a map.
    OpenMap(String),
}

impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Everything an action carries comes from what was copied.
        f.write_str(match self {
            Self::OpenLink(_) => "OpenLink(..)",
            Self::CopyText(_) => "CopyText(..)",
            Self::AddToCalendar(_) => "AddToCalendar(..)",
            Self::OpenMap(_) => "OpenMap(..)",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub label: Text,
    pub action: Action,
}

/// The suggestion that fits an item, if its kind has one.
///
/// `decimal` is the decimal mark for the answer to a sum that shows none
/// itself, such as `7 / 2`.
pub fn suggest(item: &Item, decimal: Decimal) -> Option<Suggestion> {
    let text = item.text()?;
    let (label, action) = match item.kind() {
        Kind::Link => {
            let url = link::parse(text)?.url().to_owned();
            (Text::ClipOpenLink, Action::OpenLink(url))
        }
        Kind::Colour => other_notation(&colour::parse(text)?),
        Kind::Calculation => {
            let answer = classify::calculation(text)?.format(decimal);
            (Text::ClipCopyResult, Action::CopyText(answer))
        }
        Kind::DateTime => {
            let when = datetime::parse(text)?;
            (Text::ClipAddToCalendar, Action::AddToCalendar(when))
        }
        Kind::Address => {
            let place = address::parse(text)?.query().to_owned();
            (Text::ClipShowOnMap, Action::OpenMap(place))
        }
        Kind::Text | Kind::Code | Kind::Image | Kind::Files => return None,
    };
    Some(Suggestion { label, action })
}

/// A colour written as hex is offered as `rgb()`, any other as hex: the
/// notation that was copied is the one already at hand.
fn other_notation(colour: &Colour) -> (Text, Action) {
    match colour.notation {
        Notation::Hex => (Text::ClipCopyAsRgb, Action::CopyText(colour.rgb())),
        Notation::Rgb | Notation::Hsl => (Text::ClipCopyAsHex, Action::CopyText(colour.hex())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::classify::datetime::{Clock, Day};
    use crate::clipboard::item::{Capture, Content, Image, ItemId, PixelHandle};
    use std::path::PathBuf;
    use std::time::SystemTime;

    fn item(content: Content) -> Item {
        let capture = Capture {
            content,
            copied_at: SystemTime::UNIX_EPOCH,
            source_app: None,
        };
        Item::new(ItemId(1), capture)
    }

    fn offer(text: &str) -> Option<(Text, Action)> {
        suggest(&item(Content::text(text)), Decimal::Comma)
            .map(|suggestion| (suggestion.label, suggestion.action))
    }

    fn copy(label: Text, text: &str) -> Option<(Text, Action)> {
        Some((label, Action::CopyText(text.to_owned())))
    }

    #[test]
    fn a_link_offers_to_open_it() {
        let open = |url: &str| Some((Text::ClipOpenLink, Action::OpenLink(url.to_owned())));
        assert_eq!(
            offer("https://example.com/pad"),
            open("https://example.com/pad")
        );
        assert_eq!(
            offer("  www.example.com \n"),
            open("https://www.example.com")
        );
    }

    #[test]
    fn a_colour_offers_the_notation_it_was_not_copied_in() {
        assert_eq!(
            offer("#ff8800"),
            copy(Text::ClipCopyAsRgb, "rgb(255, 136, 0)")
        );
        assert_eq!(offer("#F80"), copy(Text::ClipCopyAsRgb, "rgb(255, 136, 0)"));
        assert_eq!(
            offer("rgb(255, 136, 0)"),
            copy(Text::ClipCopyAsHex, "#ff8800")
        );
        assert_eq!(
            offer("hsl(0, 100%, 50%)"),
            copy(Text::ClipCopyAsHex, "#ff0000")
        );
    }

    #[test]
    fn a_sum_offers_its_answer_in_the_style_it_was_written() {
        assert_eq!(offer("12 * (3 + 4)"), copy(Text::ClipCopyResult, "84"));
        assert_eq!(offer("1.234,5 + 1"), copy(Text::ClipCopyResult, "1.235,5"));
        assert_eq!(offer("1,234.5 + 1"), copy(Text::ClipCopyResult, "1,235.5"));
        // No decimal mark in sight: the one that was passed in decides.
        assert_eq!(offer("7 / 2"), copy(Text::ClipCopyResult, "3,5"));
        let english = suggest(&item(Content::text("7 / 2")), Decimal::Point);
        assert_eq!(
            english.map(|suggestion| suggestion.action),
            Some(Action::CopyText("3.5".to_owned()))
        );
    }

    #[test]
    fn a_date_offers_the_calendar() {
        let when = When {
            day: Some(Day::Date {
                year: Some(2026),
                month: 12,
                day: 29,
            }),
            time: Some(Clock {
                hour: 14,
                minute: 30,
            }),
            ..When::default()
        };
        assert_eq!(
            offer("29 december 2026 om 14:30"),
            Some((Text::ClipAddToCalendar, Action::AddToCalendar(when)))
        );
    }

    #[test]
    fn an_address_offers_the_map() {
        assert_eq!(
            offer("Naamsestraat 22\n3000 Leuven"),
            Some((
                Text::ClipShowOnMap,
                Action::OpenMap("Naamsestraat 22, 3000 Leuven".to_owned())
            ))
        );
    }

    #[test]
    fn the_other_kinds_offer_nothing() {
        assert_eq!(offer("Tot morgen!"), None);
        assert_eq!(offer("const x = 5;"), None);
        assert_eq!(offer("\u{1f600} \u{65e5}\u{672c}\u{8a9e}"), None);
        let picture = Content::Image(Image {
            width: 4,
            height: 4,
            pixels: PixelHandle(1),
            byte_len: 64,
        });
        assert_eq!(suggest(&item(picture), Decimal::Comma), None);
        let files = Content::Files(vec![PathBuf::from(r"C:\www.example.com")]);
        assert_eq!(suggest(&item(files), Decimal::Comma), None);
    }

    #[test]
    fn every_kind_with_a_suggestion_has_exactly_the_one_for_it() {
        let samples = [
            ("https://example.com", Kind::Link),
            ("#ff8800", Kind::Colour),
            ("2 + 2", Kind::Calculation),
            ("morgen om 14u30", Kind::DateTime),
            ("Damrak 1, 1012 LG Amsterdam", Kind::Address),
        ];
        for (text, kind) in samples {
            let item = item(Content::text(text));
            assert_eq!(item.kind(), kind, "{text}");
            assert!(suggest(&item, Decimal::Comma).is_some(), "{text}");
        }
    }

    #[test]
    fn debug_output_never_shows_what_was_copied() {
        for text in ["https://geheim.example.com", "29 december 2026", "2 + 2"] {
            let shown = format!("{:?}", suggest(&item(Content::text(text)), Decimal::Comma));
            assert!(!shown.contains("geheim"), "{shown}");
            assert!(!shown.contains("2026") && !shown.contains('4'), "{shown}");
        }
    }
}
