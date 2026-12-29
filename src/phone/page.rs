//! The page a phone opens: one document with its style and script inside,
//! that loads nothing from anywhere else.

use super::json;
use crate::strings::{Lang, Text};
use crate::theme::Color;
use crate::theme::phone as theme;

/// The page with a marker wherever a text, colour or number goes.
const TEMPLATE: &str = include_str!("page.html");

/// Builds the page in one language. `max_file_bytes` lets the page refuse
/// a file that is too large before it is sent; the server checks again.
pub fn render(lang: Lang, max_file_bytes: u64) -> String {
    let html = |text: Text| escape_html(text.get(lang));
    let script_texts = [
        ("nothing", Text::PhoneNothingOffered),
        ("download", Text::PhoneDownload),
        ("waiting", Text::PhoneWaiting),
        ("sending", Text::PhoneSending),
        ("sent", Text::PhoneSent),
        ("failed", Text::PhoneSendFailed),
        ("tooLarge", Text::PhoneTooLarge),
    ]
    .map(|(key, text)| format!("{key}:{}", json::string(text.get(lang))));

    let values = [
        ("%LANG%", lang.code().to_owned()),
        ("%TITLE%", html(Text::PhoneTitle)),
        ("%NOT_ENCRYPTED%", html(Text::PhoneNotEncrypted)),
        ("%NEEDS_SCRIPT%", html(Text::PhoneNeedsScript)),
        ("%STOPPED%", html(Text::PhoneStopped)),
        ("%FROM_PC%", html(Text::PhoneFromPc)),
        ("%NOTHING%", html(Text::PhoneNothingOffered)),
        ("%TO_PC%", html(Text::PhoneToPc)),
        ("%CHOOSE%", html(Text::PhoneChooseFiles)),
        ("%TEXTS%", format!("{{{}}}", script_texts.join(","))),
        ("%MAX_BYTES%", max_file_bytes.to_string()),
        ("%REFRESH_MS%", theme::PAGE_REFRESH.as_millis().to_string()),
        ("%MAX_WIDTH%", theme::PAGE_MAX_WIDTH.to_string()),
        ("%RADIUS%", theme::PAGE_RADIUS.to_string()),
        ("%BACKGROUND%", css(theme::PAGE_BACKGROUND)),
        ("%SURFACE%", css(theme::PAGE_SURFACE)),
        ("%BORDER%", css(theme::PAGE_BORDER)),
        ("%TEXT%", css(theme::PAGE_TEXT)),
        ("%MUTED%", css(theme::PAGE_MUTED)),
        ("%ACCENT%", css(theme::PAGE_ACCENT)),
        ("%WARNING%", css(theme::PAGE_WARNING)),
        ("%ERROR%", css(theme::PAGE_ERROR)),
        ("%DONE%", css(theme::PAGE_DONE)),
    ];
    values
        .iter()
        .fold(TEMPLATE.to_owned(), |page, (marker, value)| {
            page.replace(marker, value)
        })
}

/// The language for a visitor: the first one in the browser's
/// `Accept-Language` list that the page speaks, otherwise the fallback.
pub fn language(accept_language: Option<&str>, fallback: Lang) -> Lang {
    accept_language
        .unwrap_or_default()
        .split(',')
        .find_map(|entry| {
            let tag = entry.split(';').next().unwrap_or_default().trim();
            let primary = tag.split('-').next().unwrap_or_default();
            Lang::ALL
                .into_iter()
                .find(|lang| primary.eq_ignore_ascii_case(lang.code()))
        })
        .unwrap_or(fallback)
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// A colour as CSS understands it.
fn css(color: Color) -> String {
    let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(color.r),
        byte(color.g),
        byte(color.b)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: u64 = 123_456_789;

    #[test]
    fn the_page_exists_in_dutch_and_english() {
        let dutch = render(Lang::Nl, MAX);
        let english = render(Lang::En, MAX);
        assert!(dutch.contains("<html lang=\"nl\">"));
        assert!(english.contains("<html lang=\"en\">"));
        assert!(dutch.contains("<h1>Bestanden delen met je pc</h1>"));
        assert!(english.contains("<h1>Share files with your PC</h1>"));
        assert_ne!(dutch, english);
    }

    #[test]
    fn it_says_clearly_that_the_connection_is_not_encrypted() {
        assert!(render(Lang::Nl, MAX).contains("Deze verbinding is niet versleuteld."));
        assert!(render(Lang::En, MAX).contains("This connection is not encrypted."));
    }

    #[test]
    fn every_marker_is_filled_in() {
        for lang in Lang::ALL {
            let page = render(lang, MAX);
            // A percent sign on its own is fine: the style sheet has some.
            let marker = page
                .match_indices('%')
                .find(|(at, _)| page[at + 1..].starts_with(|c: char| c.is_ascii_uppercase()));
            assert_eq!(marker, None, "a marker was left in the {lang:?} page");
            assert!(page.contains("const MAX_BYTES = 123456789;"));
            assert!(page.contains("const REFRESH_MS = 5000;"));
            assert!(page.contains("background:#0a0a0c"));
        }
    }

    #[test]
    fn the_page_loads_nothing_from_elsewhere() {
        for lang in Lang::ALL {
            let page = render(lang, MAX);
            for needle in [
                "http:", "https:", "//", "src=", "@import", "url(", "<img", "<iframe",
            ] {
                // The only "//" allowed would be a comment, and there are none.
                assert!(!page.contains(needle), "{needle:?} in the {lang:?} page");
            }
            assert_eq!(page.matches("<script").count(), 1);
            assert_eq!(page.matches("<style").count(), 1);
            // The one link is an empty icon, so no browser asks for one.
            assert_eq!(page.matches("<link").count(), 1);
            assert!(page.contains("<link rel=\"icon\" href=\"data:,\">"));
        }
    }

    #[test]
    fn the_script_only_talks_to_the_three_routes() {
        let page = render(Lang::En, MAX);
        assert!(page.contains("fetch(\"files\""));
        assert!(page.contains("\"file/\" + file.id"));
        assert!(page.contains("\"upload?name=\" + encodeURIComponent(job.file.name)"));
        assert_eq!(page.matches("fetch(").count(), 1);
        assert_eq!(page.matches(".open(").count(), 1);
        // Names from the list are shown as text, never as markup.
        assert!(!page.contains("innerHTML"));
        assert!(!page.contains("document.write"));
        assert!(!page.contains("eval("));
    }

    #[test]
    fn the_page_is_small_and_plain() {
        for lang in Lang::ALL {
            let page = render(lang, MAX);
            assert!(page.len() < 12 * 1024, "{} bytes", page.len());
            assert!(page.starts_with("<!DOCTYPE html>"));
            assert!(page.trim_end().ends_with("</html>"));
            assert_eq!(page.chars().find(|c| *c as u32 >= 0x2190), None);
        }
    }

    #[test]
    fn texts_are_escaped_for_where_they_go() {
        assert_eq!(
            escape_html("<b a=\"1\">Tom & 'Jerry'</b>"),
            "&lt;b a=&quot;1&quot;&gt;Tom &amp; &#39;Jerry&#39;&lt;/b&gt;"
        );
        assert_eq!(escape_html("plain été"), "plain été");
    }

    #[test]
    fn colours_become_css() {
        assert_eq!(css(Color::rgb(0, 128, 255)), "#0080ff");
        assert_eq!(css(Color::rgb(255, 255, 255)), "#ffffff");
    }

    #[test]
    fn the_language_follows_the_phone() {
        let pick = |header: &str| language(Some(header), Lang::En);
        assert_eq!(pick("nl-BE,nl;q=0.9,en-US;q=0.8,en;q=0.7"), Lang::Nl);
        assert_eq!(pick("NL"), Lang::Nl);
        assert_eq!(pick("fr-BE, nl-BE;q=0.8, en;q=0.5"), Lang::Nl);
        assert_eq!(language(Some("en-GB,nl;q=0.9"), Lang::Nl), Lang::En);
        assert_eq!(language(Some(" en ; q=1"), Lang::Nl), Lang::En);
    }

    #[test]
    fn an_unknown_language_gets_the_language_of_the_pc() {
        for fallback in Lang::ALL {
            assert_eq!(language(None, fallback), fallback);
            for header in [
                "",
                "fr-FR,de;q=0.8",
                "*",
                ",,;;",
                "nln-XX",
                "english",
                "\u{1}\u{2}",
            ] {
                assert_eq!(language(Some(header), fallback), fallback, "{header:?}");
            }
        }
    }
}
