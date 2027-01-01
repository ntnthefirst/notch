//! How the page writes about an item, and the address of the map.

use std::time::{Duration, UNIX_EPOCH};

use crate::clipboard::item::{Content, Item};
use crate::media::source;
use crate::pages::context::Context;
use crate::strings::{Lang, Text};
use crate::theme::clock::{HOUR_MS, MINUTE_MS};

const MAP_SEARCH: &str = "https://www.openstreetmap.org/search?query=";
const HOURS_PER_DAY: u64 = 24;

/// The start of `text` on one line: every run of white space is one space.
pub(super) fn one_line(text: &str, most: usize) -> String {
    let mut line = String::new();
    let words = text.split_whitespace();
    for (index, word) in words.enumerate() {
        if line.len() >= most {
            break;
        }
        if index > 0 {
            line.push(' ');
        }
        line.extend(word.chars().take(most));
    }
    line.chars().take(most).collect()
}

/// The start of `text` with its own lines, without the white space before
/// and after it.
pub(super) fn start_of(text: &str, most: usize) -> String {
    text.trim()
        .chars()
        .filter(|c| *c != '\r')
        .take(most)
        .collect()
}

/// What stands for an item in its row.
pub(in crate::pages) fn title(item: &Item, lang: Lang, most: usize) -> String {
    match item.content() {
        Content::Image(image) => {
            let word = Text::ClipPicture.get(lang);
            format!("{word} {} \u{d7} {}", image.width, image.height)
        }
        Content::Text(_) | Content::Files(_) => one_line(&item.label(), most),
    }
}

/// Where an item came from and how long ago: "Chrome \u{b7} 5 min geleden".
pub(super) fn origin(item: &Item, cx: &Context<'_>) -> String {
    let ago = ago(item, cx);
    match item.source_app() {
        Some(app) => format!("{} \u{b7} {ago}", source::name(app)),
        None => ago,
    }
}

fn ago(item: &Item, cx: &Context<'_>) -> String {
    let now = UNIX_EPOCH + Duration::from_millis(cx.wall.unix_ms);
    let since = now.duration_since(item.copied_at()).unwrap_or_default();
    let ms = u64::try_from(since.as_millis()).unwrap_or(u64::MAX);
    let lang = cx.lang;
    let (amount, unit) = if ms < MINUTE_MS {
        return Text::ClipJustNow.get(lang).to_owned();
    } else if ms < HOUR_MS {
        (ms / MINUTE_MS, Text::UnitMinutes.get(lang))
    } else if ms < HOURS_PER_DAY * HOUR_MS {
        (ms / HOUR_MS, Text::UnitHours.get(lang))
    } else {
        let days = ms / (HOURS_PER_DAY * HOUR_MS);
        let unit = Text::CalendarDays.get(lang).to_lowercase();
        return format!("{days} {unit} {}", Text::ClipAgo.get(lang));
    };
    format!("{amount} {unit} {}", Text::ClipAgo.get(lang))
}

/// The address that shows `place` on a map. Everything but letters and
/// digits is written as bytes, so nothing of the place can change what the
/// address means.
pub(super) fn map_address(place: &str) -> String {
    let mut address = String::from(MAP_SEARCH);
    for byte in place.bytes() {
        if byte.is_ascii_alphanumeric() {
            address.push(char::from(byte));
        } else {
            address.push_str(&format!("%{byte:02X}"));
        }
    }
    address
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_becomes_one_line_of_at_most_so_many_characters() {
        assert_eq!(one_line("  een\r\n\ttwee  drie ", 100), "een twee drie");
        assert_eq!(one_line("abcdef ghi", 4), "abcd");
        assert_eq!(one_line("\u{e9}\u{e9}\u{e9}", 2), "\u{e9}\u{e9}");
        assert_eq!(one_line("", 8), "");
        assert_eq!(start_of("\n a\r\nb \n", 8), "a\nb");
    }

    #[test]
    fn a_place_cannot_change_what_the_map_address_means() {
        let address = map_address("A&b=1 #2 \u{e9}");
        assert_eq!(address, format!("{MAP_SEARCH}A%26b%3D1%20%232%20%C3%A9"));
    }
}
