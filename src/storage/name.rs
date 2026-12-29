//! Which file names the data folder accepts.
//!
//! Names come from the code, but parts of them may one day come from
//! content, such as the id of a note. The rule is therefore strict enough
//! that no name can point outside the data folder or mean something special
//! to Windows.

use std::path::PathBuf;

/// Names Windows reserves for devices, whatever extension follows them.
const DEVICES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// The path of `name` below the data folder, when the name is acceptable:
/// one or more parts separated by `/`, each made of ASCII letters, digits,
/// `-`, `_` and `.`, not starting or ending with a dot, and not a device.
pub(super) fn relative_path(name: &str) -> Option<PathBuf> {
    let mut path = PathBuf::new();
    for part in name.split('/') {
        if !is_plain(part) {
            return None;
        }
        path.push(part);
    }
    Some(path)
}

fn is_plain(part: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.');
    let stem = part.split('.').next().unwrap_or(part);
    !part.is_empty()
        && part.bytes().all(allowed)
        && !part.starts_with('.')
        && !part.ends_with('.')
        && !DEVICES.contains(&stem.to_ascii_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn plain_names_are_accepted() {
        for name in [
            "settings.json",
            "settings.json.bad-12",
            "settings.json.tmp-1f2c-a",
            "Notes_2026-01-05.txt",
            "a",
            "console.log",
            "com10.txt",
        ] {
            assert_eq!(relative_path(name), Some(PathBuf::from(name)), "{name}");
        }
    }

    #[test]
    fn a_slash_names_a_subfolder() {
        assert_eq!(
            relative_path("notes/2026/today.json").as_deref(),
            Some(Path::new("notes").join("2026").join("today.json").as_path())
        );
    }

    #[test]
    fn names_that_could_leave_the_folder_are_refused() {
        for name in [
            "",
            ".",
            "..",
            "../settings.json",
            "notes/../../settings.json",
            "/settings.json",
            "notes//today.json",
            "notes/",
            "\\settings.json",
            "notes\\today.json",
            "C:settings.json",
            "C:/settings.json",
            "\\\\server\\share\\file",
            "settings.json:stream",
        ] {
            assert_eq!(relative_path(name), None, "{name}");
        }
    }

    #[test]
    fn names_windows_treats_specially_are_refused() {
        for name in [
            "nul",
            "NUL.json",
            "con.txt",
            "Com1.log",
            "lpt9",
            "notes/aux.json",
            "prn.tar.gz",
            "trailing.",
            ".hidden",
            "space name.json",
            "star*.json",
            "what?.json",
            "pipe|.json",
            "quote\".json",
            "angle<.json",
            "tab\t.json",
            "caf\u{e9}.json",
        ] {
            assert_eq!(relative_path(name), None, "{name}");
        }
    }
}
