//! Making text that another program wrote safe to keep and to show.
//!
//! A message from an AI tool can be megabytes long, span lines, or carry
//! characters that change how the text around them is drawn. What is kept
//! is one plain line of a known length.

use crate::theme::ai as limits;

/// Marks where a text was cut.
const ELLIPSIS: char = '\u{2026}';

/// One line of at most `max_chars` characters. Line breaks, tabs and
/// control characters become single spaces, characters that are invisible
/// or reorder text are dropped, and a text that is too long ends in an
/// ellipsis. The cut never splits a character.
pub fn clip(text: &str, max_chars: usize) -> String {
    let mut line = String::new();
    let mut length = 0;
    let mut gap = false;
    for character in text.chars().filter(|character| !is_hidden(*character)) {
        if character.is_whitespace() || character.is_control() {
            gap = length > 0;
            continue;
        }
        let wanted = length + 1 + usize::from(gap);
        if wanted > max_chars {
            return cut(line, length, max_chars);
        }
        if gap {
            line.push(' ');
            gap = false;
        }
        line.push(character);
        length = wanted;
    }
    line
}

/// Shortens `line`, which holds `length` characters, so that it fits in
/// `max_chars` together with the ellipsis.
fn cut(mut line: String, mut length: usize, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    while length >= max_chars {
        line.pop();
        length -= 1;
    }
    line.truncate(line.trim_end().len());
    line.push(ELLIPSIS);
    line
}

/// Characters that show nothing themselves but can hide text or change
/// the order in which the text around them is drawn. A question must read
/// the same on screen as it was written.
const fn is_hidden(character: char) -> bool {
    matches!(
        character,
        '\u{00ad}'
            | '\u{061c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{feff}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

/// The name to show for the folder a session works in: its last part.
pub fn project_name(cwd: &str) -> String {
    let trimmed = cwd.trim().trim_end_matches(['/', '\\']);
    let last = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    clip(last, limits::PROJECT_MAX_CHARS)
}

/// Whether two spellings name the same Windows folder. An empty folder is
/// unknown and equals nothing, not even another unknown one.
pub fn same_folder(left: &str, right: &str) -> bool {
    let normal = |folder: &str| {
        folder
            .trim()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    let (left, right) = (normal(left), normal(right));
    !left.is_empty() && left == right
}

/// An id as a session or a client gives it: printable ASCII without
/// spaces, of a sane length. Anything else is not an id.
pub fn id(text: &str) -> Option<&str> {
    let plain = text.bytes().all(|byte| byte.is_ascii_graphic());
    (plain && !text.is_empty() && text.len() <= limits::ID_MAX_CHARS).then_some(text)
}

/// The name of a widget or of an action: lower-case letters, digits, `-`
/// and `_`, starting with a letter or a digit.
pub fn name(text: &str) -> Option<&str> {
    let allowed = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    let starts_well = text.bytes().next().is_some_and(allowed);
    let plain = text
        .bytes()
        .all(|byte| allowed(byte) || matches!(byte, b'-' | b'_'));
    (starts_well && plain && text.len() <= limits::NAME_MAX_CHARS).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_plain_text_is_kept_as_it_is() {
        assert_eq!(clip("Klaar met de tests", 40), "Klaar met de tests");
        assert_eq!(clip("", 40), "");
    }

    #[test]
    fn lines_tabs_and_control_characters_become_single_spaces() {
        assert_eq!(clip("  one\r\n\ttwo\u{7}three \u{0} ", 40), "one two three");
        assert_eq!(clip("\n\n\n", 40), "");
    }

    #[test]
    fn long_text_is_cut_with_an_ellipsis_within_the_limit() {
        let cut = clip("abcdefghij", 5);
        assert_eq!(cut, "abcd\u{2026}");
        assert_eq!(cut.chars().count(), 5);
        assert_eq!(clip("abcde", 5), "abcde");
    }

    #[test]
    fn a_cut_never_leaves_a_space_before_the_ellipsis() {
        assert_eq!(clip("ab cdef", 4), "ab\u{2026}");
        assert_eq!(clip("abc def", 4), "abc\u{2026}");
    }

    #[test]
    fn a_cut_never_splits_a_character() {
        let text = "\u{1f600}\u{1f600}\u{1f600}\u{1f600}";
        let cut = clip(text, 3);
        assert_eq!(cut, "\u{1f600}\u{1f600}\u{2026}");
        let accents = "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}";
        assert_eq!(clip(accents, 4).chars().count(), 4);
    }

    #[test]
    fn tiny_limits_do_not_panic() {
        assert_eq!(clip("abc", 0), "");
        assert_eq!(clip("abc", 1), "\u{2026}");
        assert_eq!(clip("a", 1), "a");
    }

    #[test]
    fn characters_that_hide_or_reorder_text_are_dropped() {
        let spoof = "Ja\u{202e}een\u{202c} \u{200b}of\u{feff} nee\u{2066}\u{e0041}";
        assert_eq!(clip(spoof, 40), "Jaeen of nee");
    }

    #[test]
    fn huge_input_stops_at_the_limit() {
        let huge = "x".repeat(2_000_000);
        assert_eq!(clip(&huge, 10).chars().count(), 10);
    }

    #[test]
    fn the_project_is_the_last_part_of_the_folder() {
        assert_eq!(project_name(r"C:\Users\someone\code\notch"), "notch");
        assert_eq!(project_name("C:/Users/someone/code/notch/"), "notch");
        assert_eq!(project_name("/home/someone/web site"), "web site");
        assert_eq!(project_name(r"C:\"), "C:");
        assert_eq!(project_name(""), "");
        assert_eq!(project_name("  "), "");
    }

    #[test]
    fn a_long_project_name_is_cut() {
        let name = project_name(&format!(r"C:\code\{}", "p".repeat(200)));
        assert_eq!(name.chars().count(), limits::PROJECT_MAX_CHARS);
    }

    #[test]
    fn spellings_of_one_folder_are_the_same_folder() {
        assert!(same_folder(r"C:\Code\Notch", "c:/code/notch/"));
        assert!(!same_folder(r"C:\Code\Notch", r"C:\Code\Other"));
        assert!(!same_folder("", ""));
        assert!(!same_folder(r"C:\Code", ""));
    }

    #[test]
    fn ids_are_printable_ascii_of_a_sane_length() {
        assert_eq!(id("0c5f-41aa_x.7"), Some("0c5f-41aa_x.7"));
        assert_eq!(id(""), None);
        assert_eq!(id("has space"), None);
        assert_eq!(id("tab\tinside"), None);
        assert_eq!(id("caf\u{e9}"), None);
        assert_eq!(id(&"a".repeat(limits::ID_MAX_CHARS + 1)), None);
        assert!(id(&"a".repeat(limits::ID_MAX_CHARS)).is_some());
    }

    #[test]
    fn names_are_lower_case_and_start_with_a_letter_or_digit() {
        for good in ["weather", "ci-status", "build_2", "7days"] {
            assert_eq!(name(good), Some(good));
        }
        for bad in ["", "-x", "_x", "Weather", "a b", "a.b", "a/b", "caf\u{e9}"] {
            assert_eq!(name(bad), None, "{bad}");
        }
        assert_eq!(name(&"a".repeat(limits::NAME_MAX_CHARS + 1)), None);
    }
}
