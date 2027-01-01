//! File operations the standard library does not offer.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::{Mutex, PoisonError};

use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE,
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_SYSTEM, FILE_SHARE_DELETE,
    FILE_SHARE_READ, MOVE_FILE_FLAGS, MoveFileExW,
};
use windows::core::HSTRING;

/// Whether a path can be handed to the shell or to another program as it
/// is. A path that is not whole would be looked up from wherever its
/// reader happens to run, and a null inside it would cut it short.
pub fn is_whole(path: &Path) -> bool {
    path.is_absolute() && !path.as_os_str().encode_wide().any(|unit| unit == 0)
}

/// How many of the last names are kept in [`OWN`].
const OWN_MOST: usize = 64;

/// The files this app gave their final name most recently, for whoever
/// watches a folder and has to tell them from those of others. In memory
/// only, and gone as soon as they have been asked about.
static OWN: Mutex<VecDeque<PathBuf>> = Mutex::new(VecDeque::new());

fn with_own<T>(visit: impl FnOnce(&mut VecDeque<PathBuf>) -> T) -> T {
    visit(&mut OWN.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Whether two paths are spelled the same but for capitals.
fn is_same(one: &Path, other: &Path) -> bool {
    one.to_string_lossy().to_lowercase() == other.to_string_lossy().to_lowercase()
}

/// Whether this app made the file at `path` a moment ago. It answers so
/// once: a later file by that name is somebody else's.
pub fn take_own(path: &Path) -> bool {
    with_own(|own| {
        let at = own.iter().position(|made| is_same(made, path));
        at.is_some_and(|at| own.remove(at).is_some())
    })
}

/// How a file stands that somebody else is writing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It has something in it and nobody writes in it.
    Complete,
    /// Somebody still has it open.
    Held,
    Empty,
    /// It is not there, or it is a folder, hidden, or not on this disk.
    Other,
}

/// Looks how the file at `path` stands. Its content is not read.
pub fn standing(path: &Path) -> Standing {
    /// The code for "in use by someone else".
    const IN_USE: i32 = 32;
    const APART: u32 = FILE_ATTRIBUTE_DIRECTORY.0
        | FILE_ATTRIBUTE_HIDDEN.0
        | FILE_ATTRIBUTE_SYSTEM.0
        | FILE_ATTRIBUTE_OFFLINE.0
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;
    let Ok(found) = fs::symlink_metadata(path) else {
        return Standing::Other;
    };
    if found.file_attributes() & APART != 0 || !found.is_file() {
        return Standing::Other;
    }
    if found.len() == 0 {
        return Standing::Empty;
    }
    // Windows refuses this for as long as anybody has the file open to
    // write in it. The file is closed again at once.
    let alone = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_DELETE.0)
        .open(path);
    match alone {
        Ok(_) => Standing::Complete,
        Err(error) if error.raw_os_error() == Some(IN_USE) => Standing::Held,
        Err(_) => Standing::Other,
    }
}

/// Gives a file a new name, and fails with `AlreadyExists` when that name
/// is taken. The standard library's rename would replace the other file.
/// From then on [`take_own`] knows the file as one of this app.
pub fn rename_to_free_name(from: &Path, to: &Path) -> io::Result<()> {
    // Before the move: whoever watches the folder hears of it at once.
    with_own(|own| {
        own.truncate(OWN_MOST - 1);
        own.push_front(to.to_path_buf());
    });
    let moved = rename(from, to);
    if moved.is_err() {
        take_own(to);
    }
    moved
}

fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let from = HSTRING::from(long_form(from)?.as_path());
    let to = HSTRING::from(long_form(to)?.as_path());
    // SAFETY: both strings are valid, null-terminated and outlive the call.
    // No flags means: never replace, never copy to another volume.
    let moved = unsafe { MoveFileExW(&from, &to, MOVE_FILE_FLAGS(0)) };
    // A Win32 error travels as an HRESULT with the code in its low word.
    moved.map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xFFFF))
}

/// The spelling of a path that Windows accepts at any length. In its
/// everyday spelling a path stops working at some 260 characters, which a
/// deep folder and a long file name reach together. The standard library
/// does the same for its own calls.
pub(super) fn long_form(path: &Path) -> io::Result<PathBuf> {
    // The long spelling is taken literally, so the path has to be whole
    // and tidy first: no `..`, no forward slashes.
    let full = std::path::absolute(path)?;
    let mut parts = full.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Ok(full);
    };
    let mut long = OsString::from(r"\\?\");
    match prefix.kind() {
        Prefix::Disk(_) => long.push(full.as_os_str()),
        Prefix::UNC(server, share) => {
            long.push(r"UNC\");
            long.push(server);
            long.push(r"\");
            long.push(share);
            long.push(parts.as_path().as_os_str());
        }
        // Already in the long spelling, or not a file path at all.
        _ => return Ok(full),
    }
    Ok(PathBuf::from(long))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::scratch::Scratch;
    use super::*;

    #[test]
    fn a_path_is_whole_when_it_names_its_drive_and_holds_no_null() {
        assert!(is_whole(Path::new(r"C:\Users\me\a.txt")));
        assert!(is_whole(Path::new(r"\\server\share\a.txt")));
        for path in ["", "a.txt", r"folder\a.txt", r"\a.txt", r"C:a.txt"] {
            assert!(!is_whole(Path::new(path)), "{path}");
        }
        assert!(!is_whole(Path::new("C:\\a\0b.txt")));
    }

    #[test]
    fn a_file_moves_to_a_free_name() {
        let folder = Scratch::new("rename-free");
        let from = folder.path().join("a.part");
        let to = folder.path().join("a été.txt");
        fs::write(&from, b"content").unwrap();

        rename_to_free_name(&from, &to).unwrap();
        assert!(!from.exists());
        assert_eq!(fs::read(&to).unwrap(), b"content");
    }

    #[test]
    fn a_taken_name_is_never_replaced() {
        let folder = Scratch::new("rename-taken");
        let from = folder.path().join("new.part");
        let to = folder.path().join("existing.txt");
        fs::write(&from, b"new").unwrap();
        fs::write(&to, b"precious").unwrap();

        let error = rename_to_free_name(&from, &to).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&to).unwrap(), b"precious");
        assert_eq!(fs::read(&from).unwrap(), b"new");
    }

    #[test]
    fn a_folder_with_the_name_is_not_replaced_either() {
        let folder = Scratch::new("rename-folder");
        let from = folder.path().join("new.part");
        let to = folder.path().join("taken");
        fs::write(&from, b"new").unwrap();
        fs::create_dir(&to).unwrap();

        assert!(rename_to_free_name(&from, &to).is_err());
        assert!(to.is_dir());
        assert!(from.is_file());
    }

    #[test]
    fn a_path_longer_than_the_old_limit_still_moves() {
        let folder = Scratch::new("rename-long");
        let deep = folder
            .path()
            .join("d".repeat(100))
            .join("e".repeat(100))
            .join("f".repeat(100));
        fs::create_dir_all(&deep).unwrap();
        let from = deep.join(format!("{}.part", "n".repeat(120)));
        let to = deep.join("n".repeat(120));
        assert!(to.as_os_str().len() > 400);
        fs::write(&from, b"content").unwrap();
        fs::write(deep.join("taken"), b"precious").unwrap();

        let error = rename_to_free_name(&from, &deep.join("taken")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        rename_to_free_name(&from, &to).unwrap();
        assert!(!from.exists());
        assert_eq!(fs::read(&to).unwrap(), b"content");
        assert_eq!(fs::read(deep.join("taken")).unwrap(), b"precious");
    }

    #[test]
    fn the_long_spelling_of_a_path() {
        let long = |path: &str| long_form(Path::new(path)).unwrap();
        assert_eq!(long(r"C:\a\b.txt"), Path::new(r"\\?\C:\a\b.txt"));
        assert_eq!(long(r"C:\a\x\..\b.txt"), Path::new(r"\\?\C:\a\b.txt"));
        assert_eq!(long("C:/a/b.txt"), Path::new(r"\\?\C:\a\b.txt"));
        assert_eq!(
            long(r"\\server\share\a\b.txt"),
            Path::new(r"\\?\UNC\server\share\a\b.txt")
        );
        // Already long: left as it is.
        assert_eq!(long(r"\\?\C:\a\b.txt"), Path::new(r"\\?\C:\a\b.txt"));
        assert_eq!(
            long(r"\\?\UNC\server\share\a"),
            Path::new(r"\\?\UNC\server\share\a")
        );
        // A path that is not whole is completed from the current folder.
        let relative = long("b.txt");
        assert!(relative.as_os_str().to_string_lossy().starts_with(r"\\?\"));
        assert!(relative.ends_with("b.txt"));
    }

    #[test]
    fn a_file_that_got_its_name_here_is_known_once() {
        let folder = Scratch::new("rename-own");
        let from = folder.path().join("a.part");
        let to = folder.path().join("A.txt");
        fs::write(&from, b"content").unwrap();
        rename_to_free_name(&from, &to).unwrap();
        assert!(!take_own(&from));
        assert!(take_own(&folder.path().join("a.TXT")));
        assert!(!take_own(&to));
        // One that did not get its name is not ours.
        fs::write(&from, b"content").unwrap();
        rename_to_free_name(&from, &to).unwrap_err();
        assert!(!take_own(&to));
    }

    #[test]
    fn a_file_is_complete_once_nobody_writes_in_it() {
        use std::io::Write;

        let folder = Scratch::new("standing");
        let path = folder.path().join("a.txt");
        assert_eq!(standing(&path), Standing::Other);
        assert_eq!(standing(folder.path()), Standing::Other);
        let mut file = fs::File::create(&path).unwrap();
        assert_eq!(standing(&path), Standing::Empty);
        file.write_all(b"content").unwrap();
        assert_eq!(standing(&path), Standing::Held);
        drop(file);
        assert_eq!(standing(&path), Standing::Complete);
        // Somebody who only reads does not count.
        let _reader = fs::File::open(&path).unwrap();
        assert_eq!(standing(&path), Standing::Complete);
        let hidden = folder.path().join("hidden.txt");
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        options.attributes(FILE_ATTRIBUTE_HIDDEN.0);
        options.open(&hidden).unwrap().write_all(b"x").unwrap();
        assert_eq!(standing(&hidden), Standing::Other);
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let folder = Scratch::new("rename-missing");
        let error = rename_to_free_name(&folder.path().join("no"), &folder.path().join("x"));
        assert_eq!(error.unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
