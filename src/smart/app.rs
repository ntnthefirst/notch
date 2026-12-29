//! Names of other programs, as the smart layer compares and remembers them.

use crate::theme::smart::NAME_MAX_CHARS;

/// The program's file name without its folder and without `.exe`, so the
/// host can pass whatever form Windows gave it.
pub fn stem(process: &str) -> &str {
    let file = process.rsplit(['\\', '/']).next().unwrap_or(process).trim();
    let cut = file.len().saturating_sub(".exe".len());
    match file.split_at_checked(cut) {
        Some((stem, tail)) if !stem.is_empty() && tail.eq_ignore_ascii_case(".exe") => stem,
        _ => file,
    }
}

/// A name that is safe to remember and to write on one line of text:
/// trimmed and lowercased. `None` when it is empty, too long or holds
/// control characters such as a tab or a line break.
pub fn name(raw: &str) -> Option<String> {
    let name = raw.trim().to_lowercase();
    let usable = !name.is_empty()
        && name.chars().count() <= NAME_MAX_CHARS
        && !name.chars().any(char::is_control);
    usable.then_some(name)
}

/// The name under which an app is remembered. `C:\Apps\Chrome.EXE` and
/// `chrome.exe` are the same app.
pub fn key(process: &str) -> Option<String> {
    name(stem(process))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stem_drops_folder_and_extension() {
        let cases = [
            ("chrome.exe", "chrome"),
            ("CHROME.EXE", "CHROME"),
            (r"C:\Program Files\App\My App.exe", "My App"),
            ("C:/tools/zoom.exe", "zoom"),
            ("explorer", "explorer"),
            ("  winword.exe  ", "winword"),
            ("archive.tar.exe", "archive.tar"),
            // A file that is only an extension keeps its name.
            (".exe", ".exe"),
            ("", ""),
        ];
        for (process, expected) in cases {
            assert_eq!(stem(process), expected, "{process:?}");
        }
    }

    #[test]
    fn the_stem_survives_names_that_are_not_ascii() {
        assert_eq!(stem("caf\u{e9}.exe"), "caf\u{e9}");
        assert_eq!(stem("\u{e9}\u{e9}"), "\u{e9}\u{e9}");
    }

    #[test]
    fn keys_ignore_case_folder_and_extension() {
        let expected = Some("chrome".to_owned());
        assert_eq!(key("chrome.exe"), expected);
        assert_eq!(key("Chrome.EXE"), expected);
        assert_eq!(key(r"C:\Apps\CHROME.exe"), expected);
        assert_eq!(key("chrome"), expected);
    }

    #[test]
    fn unusable_names_are_refused() {
        assert_eq!(name(""), None);
        assert_eq!(name("   "), None);
        assert_eq!(name("two\tfields"), None);
        assert_eq!(name("two\nlines"), None);
        assert_eq!(name(&"x".repeat(NAME_MAX_CHARS + 1)), None);
        assert_eq!(
            name(&"x".repeat(NAME_MAX_CHARS)).map(|n| n.len()),
            Some(NAME_MAX_CHARS)
        );
    }

    #[test]
    fn a_name_stays_the_same_when_cleaned_again() {
        for raw in ["Tray", " PDF ", "Mijn App", "\u{c9}t\u{e9}"] {
            let once = name(raw);
            assert_eq!(once.as_deref().and_then(name), once, "{raw:?}");
        }
    }
}
