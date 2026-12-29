//! Lines of a text, and the places Up and Down aim for.
//!
//! A line ends at a line feed, at a carriage return, or at the two
//! together, which count as one break. Wrapping is the renderer's business:
//! the lines here are the ones the text itself has.

use std::ops::Range;

use super::cluster;

fn is_break(c: char) -> bool {
    matches!(c, '\n' | '\r')
}

/// How many bytes the line break at `at` takes; zero when there is none.
pub(super) fn break_len(text: &str, at: usize) -> usize {
    let rest = text.get(at..).unwrap_or_default();
    if rest.starts_with("\r\n") {
        2
    } else if rest.starts_with(is_break) {
        1
    } else {
        0
    }
}

/// Where the line that holds `at` starts.
pub(super) fn start(text: &str, at: usize) -> usize {
    let before = &text[..cluster::floor(text, at)];
    before.rfind(is_break).map_or(0, |found| found + 1)
}

/// Where the line that holds `at` ends, before its line break.
pub(super) fn end(text: &str, at: usize) -> usize {
    let at = cluster::floor(text, at);
    text[at..]
        .find(is_break)
        .map_or(text.len(), |found| at + found)
}

/// The line that holds the place `at`, without its line break.
pub fn containing(text: &str, at: usize) -> Range<usize> {
    start(text, at)..end(text, at)
}

/// Every line of a text, without its line break. A text always has at
/// least one line, and a text that ends in a break ends in an empty line.
pub fn ranges(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut next = Some(0);
    std::iter::from_fn(move || {
        let from = next?;
        let to = end(text, from);
        let width = break_len(text, to);
        next = (width > 0).then_some(to + width);
        Some(from..to)
    })
}

/// How many characters stand between the start of a line and `at`.
pub(super) fn column(text: &str, line_start: usize, at: usize) -> usize {
    let mut index = line_start;
    let mut column = 0;
    while index < at {
        index = cluster::next(text, index);
        column += 1;
    }
    column
}

/// The place `column` characters into the line `line`, or the end of the
/// line when it is shorter.
pub(super) fn at_column(text: &str, line: Range<usize>, column: usize) -> usize {
    let mut index = line.start;
    for _ in 0..column {
        if index >= line.end {
            break;
        }
        index = cluster::next(text, index);
    }
    index.min(line.end)
}

/// The line above the one that starts at `line_start`.
pub(super) fn above(text: &str, line_start: usize) -> Option<Range<usize>> {
    if line_start == 0 {
        return None;
    }
    let end = cluster::prev(text, line_start);
    Some(start(text, end)..end)
}

/// The line below the one that ends at `line_end`.
pub(super) fn below(text: &str, line_end: usize) -> Option<Range<usize>> {
    let width = break_len(text, line_end);
    (width > 0).then(|| {
        let from = line_end + width;
        from..end(text, from)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<&str> {
        ranges(text).map(|line| &text[line]).collect()
    }

    #[test]
    fn a_text_always_has_a_line() {
        assert_eq!(lines(""), [""]);
        assert_eq!(lines("melk"), ["melk"]);
        assert_eq!(lines("melk\n"), ["melk", ""]);
        assert_eq!(lines("\n"), ["", ""]);
    }

    #[test]
    fn every_kind_of_line_break_ends_a_line() {
        assert_eq!(lines("a\nb\r\nc\rd"), ["a", "b", "c", "d"]);
        assert_eq!(lines("a\r\n\r\nb"), ["a", "", "b"]);
        assert_eq!(lines("a\n\rb"), ["a", "", "b"]);
        assert_eq!(lines("a\r\r\nb"), ["a", "", "b"]);
    }

    #[test]
    fn a_line_is_found_from_any_place_in_it() {
        let text = "een\r\ntwee\ndrie";
        for at in 0..=3 {
            assert_eq!((start(text, at), end(text, at)), (0, 3), "{at}");
        }
        for at in 5..=9 {
            assert_eq!((start(text, at), end(text, at)), (5, 9), "{at}");
        }
        for at in 10..=14 {
            assert_eq!((start(text, at), end(text, at)), (10, 14), "{at}");
        }
        // Inside the line break counts as before it.
        assert_eq!((start(text, 4), end(text, 4)), (0, 3));
    }

    #[test]
    fn the_line_around_a_place_leaves_out_its_break() {
        let text = "een\r\ntwee\n";
        assert_eq!(containing(text, 1), 0..3);
        assert_eq!(containing(text, 3), 0..3);
        assert_eq!(containing(text, 5), 5..9);
        assert_eq!(containing(text, 10), 10..10);
        assert_eq!(containing(text, 99), 10..10);
        assert_eq!(containing("", 0), 0..0);
    }

    #[test]
    fn neighbouring_lines_are_found_across_any_break() {
        let text = "een\r\ntwee\ndrie";
        assert_eq!(above(text, 0), None);
        assert_eq!(above(text, 5), Some(0..3));
        assert_eq!(above(text, 10), Some(5..9));
        assert_eq!(below(text, 3), Some(5..9));
        assert_eq!(below(text, 9), Some(10..14));
        assert_eq!(below(text, 14), None);
        assert_eq!(below("a\n", 1), Some(2..2));
        assert_eq!(above("\nb", 1), Some(0..0));
    }

    #[test]
    fn columns_count_characters_not_bytes() {
        let text = "e\u{301}e\u{301}n\n\u{1f1e7}\u{1f1ea}x";
        assert_eq!(column(text, 0, 0), 0);
        assert_eq!(column(text, 0, 3), 1);
        assert_eq!(column(text, 0, 7), 3);
        let below = 8..text.len();
        assert_eq!(at_column(text, below.clone(), 0), 8);
        assert_eq!(at_column(text, below.clone(), 1), 16);
        assert_eq!(at_column(text, below.clone(), 2), 17);
        // A shorter line ends the walk.
        assert_eq!(at_column(text, below, 9), 17);
        assert_eq!(at_column(text, 0..7, 9), 7);
    }
}
