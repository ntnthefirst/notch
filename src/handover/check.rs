//! Whether the files named on a command line can be handed to the panel.
//!
//! The panel is another process with another working folder, so every file
//! goes over as its whole path. A file that is not there, a name that is
//! not text and a list that is too long are turned down here, before
//! anything is sent.

use std::ffi::OsString;
use std::path::{Path, absolute};

use crate::strings::Text;
use crate::theme::handover::{FILES_MAX, PATH_MAX_UNITS};

/// Why files cannot be handed over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// No file was named.
    NoFiles,
    /// More files than are taken in one go.
    TooMany,
    /// The path of a file is longer than Windows knows paths to be, or
    /// than one message to the panel holds.
    TooLong,
    /// The name of a file is not text, so it cannot be written down.
    BadName,
    /// A file is not there.
    Missing,
}

impl Unfit {
    /// A short sentence for whoever named the files. It names none of
    /// them: a path can be private, and this may end up in a log.
    pub const fn text(self) -> Text {
        match self {
            Self::NoFiles => Text::HandoverNoFiles,
            Self::TooMany => Text::HandoverTooMany,
            Self::TooLong => Text::HandoverTooLong,
            Self::BadName => Text::HandoverBadName,
            Self::Missing => Text::HandoverMissing,
        }
    }
}

/// The whole paths of the files in `given`, in the order they came.
///
/// A path that is not whole is read from the working folder, as on any
/// command line. `is_there` says whether a whole path leads to something;
/// folders count, as they do when they are dragged to the panel.
pub fn files(given: &[OsString], is_there: impl Fn(&Path) -> bool) -> Result<Vec<String>, Unfit> {
    if given.is_empty() {
        return Err(Unfit::NoFiles);
    }
    if given.len() > FILES_MAX {
        return Err(Unfit::TooMany);
    }
    given.iter().map(|file| whole(file, &is_there)).collect()
}

fn whole(file: &OsString, is_there: impl Fn(&Path) -> bool) -> Result<String, Unfit> {
    // An empty name is the one thing that has no whole path.
    let path = absolute(file).map_err(|_| Unfit::Missing)?;
    let Some(text) = path.to_str() else {
        return Err(Unfit::BadName);
    };
    if text.encode_utf16().count() > PATH_MAX_UNITS {
        return Err(Unfit::TooLong);
    }
    if !is_there(&path) {
        return Err(Unfit::Missing);
    }
    Ok(text.to_owned())
}

/// Whether the path leads to a file or a folder. A link counts for itself,
/// wherever it points.
pub fn is_there(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

#[cfg(test)]
mod tests {
    use std::os::windows::ffi::OsStringExt;

    use super::*;
    use crate::storage::testing::TestDir;

    fn given(names: &[&str]) -> Vec<OsString> {
        names.iter().map(OsString::from).collect()
    }

    #[test]
    fn whole_paths_come_back_in_the_order_they_were_given() {
        let names = [
            r"C:\Mijn documenten\plan 2.pdf",
            "D:\\foto's\\caf\u{e9}.png",
            r"\\nas\share\a.txt",
        ];
        let checked = files(&given(&names), |_| true).unwrap();
        assert_eq!(checked, names.map(str::to_owned));
    }

    #[test]
    fn a_path_that_is_not_whole_is_read_from_the_working_folder() {
        let here = std::env::current_dir().unwrap();
        let checked = files(&given(&["Cargo.toml", r".\src\..\Cargo.toml"]), is_there).unwrap();
        let expected = here.join("Cargo.toml").to_str().unwrap().to_owned();
        assert_eq!(checked, [expected.clone(), expected]);
    }

    #[test]
    fn no_files_and_too_many_files_are_turned_down_before_any_is_looked_at() {
        let looked = std::cell::Cell::new(0);
        let count = |_: &Path| {
            looked.set(looked.get() + 1);
            true
        };
        assert_eq!(files(&[], count), Err(Unfit::NoFiles));

        let many = vec![OsString::from(r"C:\a.txt"); FILES_MAX + 1];
        assert_eq!(files(&many, count), Err(Unfit::TooMany));
        assert_eq!(looked.get(), 0);

        assert_eq!(files(&many[..FILES_MAX], count).unwrap().len(), FILES_MAX);
    }

    #[test]
    fn one_missing_file_turns_the_whole_list_down() {
        let missing = |path: &Path| !path.ends_with("weg.txt");
        let list = given(&[r"C:\a.txt", r"C:\weg.txt", r"C:\b.txt"]);
        assert_eq!(files(&list, missing), Err(Unfit::Missing));
        assert_eq!(files(&given(&[""]), |_| true), Err(Unfit::Missing));
    }

    #[test]
    fn a_name_that_is_not_text_is_turned_down() {
        // A lone half of a surrogate pair: Windows allows it in a name.
        let odd: Vec<u16> = r"C:\a".encode_utf16().chain([0xD800]).collect();
        let list = [OsString::from_wide(&odd)];
        assert_eq!(files(&list, |_| true), Err(Unfit::BadName));
    }

    #[test]
    fn a_path_longer_than_windows_knows_is_turned_down() {
        let long = format!(r"\\?\C:\{}", "a".repeat(PATH_MAX_UNITS));
        assert_eq!(files(&given(&[&long]), |_| true), Err(Unfit::TooLong));

        let fits = format!(r"\\?\C:\{}", "a".repeat(PATH_MAX_UNITS - 7));
        assert_eq!(files(&given(&[&fits]), |_| true), Ok(vec![fits]));
    }

    #[test]
    fn files_and_folders_on_disk_are_there_and_others_are_not() {
        let dir = TestDir::new("handover-check");
        let file = dir.path().join("a b.txt");
        std::fs::write(&file, b"x").unwrap();

        assert!(is_there(&file));
        assert!(is_there(dir.path()));
        assert!(!is_there(&dir.path().join("weg.txt")));

        let named = [file.clone().into_os_string()];
        assert_eq!(
            files(&named, is_there),
            Ok(vec![file.to_str().unwrap().to_owned()])
        );
        let gone = [dir.path().join("weg.txt").into_os_string()];
        assert_eq!(files(&gone, is_there), Err(Unfit::Missing));
    }

    #[test]
    fn every_reason_has_a_sentence_of_its_own() {
        let all = [
            Unfit::NoFiles,
            Unfit::TooMany,
            Unfit::TooLong,
            Unfit::BadName,
            Unfit::Missing,
        ];
        for (index, unfit) in all.iter().enumerate() {
            for other in &all[index + 1..] {
                assert_ne!(unfit.text(), other.text());
            }
        }
    }
}
