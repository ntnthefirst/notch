//! File operations the standard library does not offer.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf, Prefix};

use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
use windows::core::HSTRING;

/// Whether a path can be handed to the shell or to another program as it
/// is. A path that is not whole would be looked up from wherever its
/// reader happens to run, and a null inside it would cut it short.
pub fn is_whole(path: &Path) -> bool {
    path.is_absolute() && !path.as_os_str().encode_wide().any(|unit| unit == 0)
}

/// Gives a file a new name, and fails with `AlreadyExists` when that name
/// is taken. The standard library's rename would replace the other file.
pub fn rename_to_free_name(from: &Path, to: &Path) -> io::Result<()> {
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
fn long_form(path: &Path) -> io::Result<PathBuf> {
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
    fn a_missing_file_is_an_error() {
        let folder = Scratch::new("rename-missing");
        let error = rename_to_free_name(&folder.path().join("no"), &folder.path().join("x"));
        assert_eq!(error.unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
