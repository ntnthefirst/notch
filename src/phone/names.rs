//! File names for received files: made safe for Windows, and never equal to
//! a name that is already taken.

use crate::theme::phone::{MAX_COPIES, MAX_EXTENSION_UNITS, MAX_NAME_UNITS};

/// Names Windows keeps for devices, whatever extension follows them.
const DEVICE_NAMES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];
/// Devices that come numbered, as in `COM1`. Windows also accepts the
/// superscript digits one to three here.
const NUMBERED_DEVICES: [&str; 2] = ["COM", "LPT"];
const DEVICE_DIGITS: &str = "0123456789\u{b9}\u{b2}\u{b3}";

/// Turns a name from a phone into one Windows accepts as a plain file name.
/// Only the last path component counts, so no name can point outside the
/// folder it is saved in. Letters of every script are kept as they are.
pub fn sanitize(raw: &str, fallback: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let cleaned: String = last
        .chars()
        .filter(|c| !c.is_control() && !changes_direction(*c))
        .map(|c| if is_forbidden(c) { '_' } else { c })
        .collect();
    // Windows drops trailing dots and spaces itself, which would make two
    // different names the same file.
    let trimmed = cleaned
        .trim_start()
        .trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if trimmed.is_empty() {
        return fallback.to_owned();
    }
    let named = if is_device(trimmed) {
        format!("_{trimmed}")
    } else {
        trimmed.to_owned()
    };
    shorten(&named)
}

fn is_forbidden(c: char) -> bool {
    matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*')
}

/// Invisible characters that reverse the reading order, which can make
/// `exe.jpg` look like a picture.
fn changes_direction(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Whether Windows would open a device instead of a file for this name.
/// Only the part before the first dot decides.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_uppercase();
    if DEVICE_NAMES.contains(&stem.as_str()) {
        return true;
    }
    NUMBERED_DEVICES.iter().any(|device| {
        let mut rest = stem.strip_prefix(device).unwrap_or_default().chars();
        matches!((rest.next(), rest.next()), (Some(digit), None) if DEVICE_DIGITS.contains(digit))
    })
}

/// Splits a name into what comes before its extension and the extension
/// with its dot. A leading dot is part of the name, not an extension.
fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    }
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Cuts a name down to the longest length we store, keeping the extension
/// when it is a reasonable one.
fn shorten(name: &str) -> String {
    if units(name) <= MAX_NAME_UNITS {
        return name.to_owned();
    }
    let (stem, extension) = split_extension(name);
    let (stem, extension) = if units(extension) > MAX_EXTENSION_UNITS {
        (name, "")
    } else {
        (stem, extension)
    };
    let room = MAX_NAME_UNITS - units(extension);
    let mut used = 0;
    let kept: String = stem
        .chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= room
        })
        .collect();
    // The cut may have exposed a space or dot at the end.
    let kept = kept.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    format!("{kept}{extension}")
}

/// Picks the name to save under: the wanted one when it is free, otherwise
/// a numbered copy such as `photo (2).jpg`. `None` when every number up to
/// the limit is taken as well.
pub fn free_name(wanted: &str, is_taken: impl Fn(&str) -> bool) -> Option<String> {
    if !is_taken(wanted) {
        return Some(wanted.to_owned());
    }
    let (stem, extension) = split_extension(wanted);
    (2..=MAX_COPIES)
        .map(|number| format!("{stem} ({number}){extension}"))
        .find(|candidate| !is_taken(candidate))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(raw: &str) -> String {
        sanitize(raw, "file")
    }

    #[test]
    fn ordinary_names_pass_unchanged() {
        assert_eq!(clean("photo.jpg"), "photo.jpg");
        assert_eq!(clean("IMG 2024-05-01 (1).HEIC"), "IMG 2024-05-01 (1).HEIC");
        assert_eq!(clean(".gitignore"), ".gitignore");
        assert_eq!(clean("archive.tar.gz"), "archive.tar.gz");
    }

    #[test]
    fn unicode_is_kept() {
        assert_eq!(clean("Foto été.jpg"), "Foto été.jpg");
        assert_eq!(clean("写真 日本語.png"), "写真 日本語.png");
        assert_eq!(clean("Ελληνικά.txt"), "Ελληνικά.txt");
    }

    #[test]
    fn paths_are_reduced_to_their_last_component() {
        assert_eq!(clean("../../Windows/System32/evil.dll"), "evil.dll");
        assert_eq!(clean("..\\..\\Start Menu\\run.lnk"), "run.lnk");
        assert_eq!(clean("C:\\Users\\someone\\secret.txt"), "secret.txt");
        assert_eq!(clean("/etc/passwd"), "passwd");
        assert_eq!(clean("\\\\server\\share\\x.txt"), "x.txt");
        assert_eq!(clean("a/b\\c/d.txt"), "d.txt");
    }

    #[test]
    fn names_that_are_only_dots_or_nothing_fall_back() {
        for raw in [
            "",
            ".",
            "..",
            "...",
            "   ",
            " . . ",
            "/",
            "dir/",
            "..\\",
            "\u{0}\u{1}",
        ] {
            assert_eq!(clean(raw), "file", "{raw:?}");
        }
    }

    #[test]
    fn forbidden_and_control_characters_are_removed() {
        assert_eq!(clean("a<b>c\"d|e?f*g.txt"), "a_b_c_d_e_f_g.txt");
        // A colon would otherwise name an alternate data stream.
        assert_eq!(clean("notes.txt:hidden"), "notes.txt_hidden");
        assert_eq!(clean("C:evil.exe"), "C_evil.exe");
        assert_eq!(clean("line\r\nbreak\t.txt\0"), "linebreak.txt");
        assert_eq!(clean("bell\u{7}del\u{7f}c1\u{85}.txt"), "belldelc1.txt");
    }

    #[test]
    fn direction_overrides_cannot_disguise_an_extension() {
        assert_eq!(clean("photo\u{202e}gpj.exe"), "photogpj.exe");
        assert_eq!(clean("a\u{2066}b\u{2069}\u{200f}.txt"), "ab.txt");
    }

    #[test]
    fn trailing_dots_and_spaces_are_dropped() {
        assert_eq!(clean("name. . ."), "name");
        assert_eq!(clean("  spaced name.txt  "), "spaced name.txt");
        assert_eq!(clean("report.pdf."), "report.pdf");
    }

    #[test]
    fn device_names_are_defused() {
        for raw in [
            "CON",
            "con",
            "nul.txt",
            "Aux.tar.gz",
            "COM1",
            "lpt9.log",
            "PRN ",
            "COM\u{b9}",
        ] {
            let name = clean(raw);
            assert!(name.starts_with('_'), "{raw:?} became {name:?}");
        }
        assert_eq!(clean("NUL.txt"), "_NUL.txt");
        assert_eq!(clean("conin$"), "_conin$");
    }

    #[test]
    fn names_that_only_resemble_devices_are_left_alone() {
        for raw in [
            "CONSOLE.txt",
            "COM10",
            "COM",
            "LPT",
            "null",
            "my.con",
            "aux1",
        ] {
            assert_eq!(clean(raw), raw);
        }
    }

    #[test]
    fn overlong_names_are_shortened_and_keep_their_extension() {
        let long = format!("{}.jpeg", "a".repeat(10_000));
        let name = clean(&long);
        assert_eq!(units(&name), MAX_NAME_UNITS);
        assert!(name.ends_with(".jpeg"));

        // An absurd extension is not worth keeping.
        let name = clean(&format!("x.{}", "e".repeat(5_000)));
        assert_eq!(units(&name), MAX_NAME_UNITS);

        // A megabyte of name is handled without trouble.
        assert!(units(&clean(&"\u{e9}".repeat(1_000_000))) <= MAX_NAME_UNITS);
    }

    #[test]
    fn shortening_never_splits_a_character() {
        // Each of these takes two UTF-16 units.
        let name = clean(&format!("{}.txt", "\u{1d11e}".repeat(200)));
        assert!(units(&name) <= MAX_NAME_UNITS);
        assert!(name.ends_with(".txt"));
        assert!(name.chars().all(|c| c == '\u{1d11e}' || ".txt".contains(c)));
    }

    #[test]
    fn a_free_name_is_used_as_it_is() {
        assert_eq!(
            free_name("photo.jpg", |_| false).as_deref(),
            Some("photo.jpg")
        );
    }

    #[test]
    fn a_taken_name_gets_the_first_free_number() {
        let taken = ["photo.jpg", "photo (2).jpg", "photo (3).jpg"];
        let name = free_name("photo.jpg", |name| taken.contains(&name));
        assert_eq!(name.as_deref(), Some("photo (4).jpg"));
    }

    #[test]
    fn the_number_goes_before_the_last_extension() {
        let numbered = |wanted: &str| free_name(wanted, |name| name == wanted);
        assert_eq!(
            numbered("archive.tar.gz").as_deref(),
            Some("archive.tar (2).gz")
        );
        assert_eq!(numbered("README").as_deref(), Some("README (2)"));
        assert_eq!(numbered(".gitignore").as_deref(), Some(".gitignore (2)"));
    }

    #[test]
    fn a_folder_full_of_copies_gives_no_name() {
        assert_eq!(free_name("photo.jpg", |_| true), None);
    }
}
