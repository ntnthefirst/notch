//! What is new in a release, as plain text for the settings. GitHub has it
//! as Markdown, which anybody who can make a release may write anything in.

use crate::theme::updates::{NOTES_MAX_CHARS, NOTES_MAX_LINES};

const BULLET: &str = "\u{2022} ";
const CUT: char = '\u{2026}';

/// The first lines of `markdown`, without its marks.
pub fn plain(markdown: &str) -> String {
    let mut out = String::new();
    let lines = markdown.lines().map(line_of);
    for (before, line) in lines.filter(|line| !line.is_empty()).enumerate() {
        let room = NOTES_MAX_CHARS.saturating_sub(out.chars().count() + 1);
        if before == NOTES_MAX_LINES || room == 0 {
            out.push(CUT);
            break;
        }
        if before > 0 {
            out.push('\n');
        }
        if line.chars().count() > room {
            out.extend(line.chars().take(room.saturating_sub(1)));
            out.push(CUT);
            break;
        }
        out.push_str(&line);
    }
    out
}

/// One line without the marks for a heading, a list, bold, code and links.
fn line_of(line: &str) -> String {
    let line = line.trim();
    let line = line.trim_start_matches('#').trim_start();
    let item = ["- ", "* ", "+ "]
        .iter()
        .find_map(|mark| line.strip_prefix(mark));
    let text = without_links(item.unwrap_or(line));
    let text: String = text
        .replace("**", "")
        .replace("__", "")
        .chars()
        .filter(|c| *c != '`' && is_shown(*c))
        .collect();
    let text = text.trim();
    // What is left of a ruler or of an empty item says nothing.
    if !text.chars().any(char::is_alphanumeric) {
        return String::new();
    }
    match item {
        Some(_) => format!("{BULLET}{text}"),
        None => text.to_owned(),
    }
}

/// `[words](address)` as its words.
fn without_links(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((words, before, after)) = next_link(rest) {
        out.push_str(before);
        out.push_str(words);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The words of the first link, what stands before it and what after it.
fn next_link(line: &str) -> Option<(&str, &str, &str)> {
    let middle = line.find("](")?;
    let start = line[..middle].rfind('[')?;
    let end = middle + line[middle..].find(')')?;
    let words = &line[start + 1..middle];
    Some((words, &line[..start], &line[end + 1..]))
}

/// Not for controls, nor for the marks that turn the direction of text:
/// with those a line can read as something else than it is.
fn is_shown(c: char) -> bool {
    let turns = matches!(
        c,
        '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
    );
    !c.is_control() && !turns
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_reads_as_plain_lines() {
        let text = "## New\r\n\r\n- **Mail** page, see [the guide](https://example.com/a)\r\n\
                    * `Ctrl+V` works\r\n\r\n---\r\n+ \r\nThanks to [a](b) and [c](d).\r\n";
        let plain = plain(text);
        let expected = "New\n\u{2022} Mail page, see the guide\n\u{2022} Ctrl+V works\n\
                        Thanks to a and c.";
        assert_eq!(plain, expected);
    }

    #[test]
    fn half_a_link_stays_as_it_is() {
        for line in ["a ](b", "[a](b", "a](b) c", "[a] (b)"] {
            assert_eq!(plain(line), line);
        }
    }

    #[test]
    fn a_long_story_is_cut() {
        let many = "- something new\n".repeat(NOTES_MAX_LINES + 5);
        let shown = plain(&many);
        assert_eq!(shown.lines().count(), NOTES_MAX_LINES);
        assert!(shown.ends_with(CUT));
        let exact = "one\n".repeat(NOTES_MAX_LINES);
        assert!(!plain(&exact).ends_with(CUT));

        let long = "\u{e9}".repeat(NOTES_MAX_CHARS * 2);
        let shown = plain(&long);
        assert!(shown.chars().count() <= NOTES_MAX_CHARS);
        assert!(shown.ends_with(CUT));
        let two = format!("{}\nmore", "a".repeat(NOTES_MAX_CHARS - 2));
        assert!(plain(&two).chars().count() <= NOTES_MAX_CHARS);
    }

    #[test]
    fn nothing_hidden_comes_through() {
        let text = "a\u{7}b\u{202e}c\u{200b}d\u{feff}\u{1b}[31m";
        assert_eq!(plain(text), "abcd[31m");
        assert_eq!(plain(""), "");
        assert_eq!(plain("\n \n***\n"), "");
    }
}
