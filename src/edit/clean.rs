//! Makes text fit to go into a field.
//!
//! Text that is typed, pasted or composed can hold anything. A field of
//! several lines takes it with every line break written as a line feed and
//! without other control characters, tabs excepted. A field of one line has
//! no line breaks at all: each becomes a space, and so does a tab.
//!
//! Text a field is created with is not cleaned this way in a field of
//! several lines. A note that was written with Windows line ends keeps
//! them until the user changes those lines.

use super::{Mode, cluster};

/// `text` as it may go into a field in `mode`, cut to at most `room` bytes
/// without splitting a character.
pub(super) fn insertable(text: &str, mode: Mode, room: usize) -> String {
    let mut clean = String::with_capacity(text.len().min(room));
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' && chars.peek() == Some(&'\n') {
            // The line feed that follows stands for both.
            continue;
        }
        match (kind(c), mode) {
            (Kind::Keep, _) | (Kind::Tab, Mode::MultiLine) => clean.push(c),
            (Kind::Break, Mode::MultiLine) => clean.push('\n'),
            (Kind::Break | Kind::Tab, Mode::SingleLine) => clean.push(' '),
            (Kind::Drop, _) => {}
        }
    }
    let end = cluster::floor(&clean, room);
    clean.truncate(end);
    clean
}

/// What a field of one line shows for text it is created with: the same
/// text, with every line break and tab as a space.
pub(super) fn single_line(text: &str) -> String {
    insertable(text, Mode::SingleLine, usize::MAX)
}

enum Kind {
    Keep,
    Tab,
    Break,
    Drop,
}

fn kind(c: char) -> Kind {
    match c {
        '\t' => Kind::Tab,
        // Line feed, vertical tab, form feed, carriage return, next line,
        // line separator and paragraph separator: all start a new line
        // somewhere.
        '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}' => Kind::Break,
        c if c.is_control() => Kind::Drop,
        _ => Kind::Keep,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn multi(text: &str) -> String {
        insertable(text, Mode::MultiLine, usize::MAX)
    }

    #[test]
    fn ordinary_text_passes_unchanged() {
        for text in [
            "",
            "Hallo, wereld!",
            "één coöperatie",
            "e\u{301}",
            "\u{1f468}\u{200d}\u{1f469}",
        ] {
            assert_eq!(multi(text), text);
            assert_eq!(single_line(text), text);
        }
    }

    #[test]
    fn several_lines_keep_their_breaks_as_line_feeds() {
        assert_eq!(multi("a\r\nb\rc\nd"), "a\nb\nc\nd");
        assert_eq!(multi("a\r\r\nb"), "a\n\nb");
        assert_eq!(multi("a\u{2028}b\u{2029}c\u{85}d"), "a\nb\nc\nd");
        assert_eq!(multi("a\tb"), "a\tb");
        assert_eq!(multi("\r"), "\n");
    }

    #[test]
    fn one_line_turns_breaks_and_tabs_into_spaces() {
        assert_eq!(single_line("a\r\nb\rc\nd\te"), "a b c d e");
        assert_eq!(single_line("a\n\nb"), "a  b");
        assert_eq!(single_line("\u{2028}"), " ");
    }

    #[test]
    fn other_control_characters_are_dropped() {
        assert_eq!(multi("a\0b\u{7}c\u{1b}[0m\u{7f}"), "abc[0m");
        assert_eq!(single_line("a\0b\u{8}"), "ab");
        assert_eq!(multi("\0"), "");
    }

    #[test]
    fn a_cut_never_splits_a_character() {
        let flag = "\u{1f1e7}\u{1f1ea}";
        let text = format!("ab{flag}e\u{301}");
        assert_eq!(insertable(&text, Mode::MultiLine, 0), "");
        assert_eq!(insertable(&text, Mode::MultiLine, 2), "ab");
        for room in 3..10 {
            assert_eq!(insertable(&text, Mode::MultiLine, room), "ab", "{room}");
        }
        assert_eq!(insertable(&text, Mode::MultiLine, 10), format!("ab{flag}"));
        assert_eq!(insertable(&text, Mode::MultiLine, 12), format!("ab{flag}"));
        assert_eq!(insertable(&text, Mode::MultiLine, 13), text);
        // The room is counted after cleaning: a Windows line end is one
        // byte by then.
        assert_eq!(insertable("a\r\nb", Mode::MultiLine, 2), "a\n");
    }
}
