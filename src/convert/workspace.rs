//! A folder of our own for the work of Office and LibreOffice.
//!
//! They open a copy in here, never the file of the user: they lock what
//! they open, may leave a mark beside it, and may have that very file
//! open for the user already. They also write in here, because they pick
//! the name of their result, or its extension, themselves. What they made
//! is copied to its place beside the original afterwards.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::output::copy;
use crate::strings::Text;
use crate::theme::convert::{NAME_ATTEMPTS, OFFICE_PATH_MAX, RENAME_PAUSE, RENAME_TRIES};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A folder nothing else knows of. It is removed, with all that was
/// written into it, when this value is dropped.
#[derive(Debug)]
pub struct Workspace {
    path: PathBuf,
}

impl Workspace {
    /// Where workspaces go on this PC: the user's own temporary folder.
    pub fn root() -> PathBuf {
        std::env::temp_dir()
    }

    /// Makes a new, empty folder under `root`.
    pub fn create(root: &Path) -> io::Result<Self> {
        for _ in 0..NAME_ATTEMPTS {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = root.join(format!("notch-{}-{number}", std::process::id()));
            // Making it fails when the name is taken, so a folder that
            // was made here is certain to be new and ours.
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Copies a file of the user in here, into a folder of its own. The
    /// number must be another one for every file.
    pub fn copy_of(&self, number: usize, source: &Path) -> Result<PathBuf, Text> {
        let folder = self.path.join(format!("copy-{number}"));
        fs::create_dir(&folder).map_err(|_| Text::ConvertCannotWrite)?;
        let path = path_of_copy(&folder, source).ok_or(Text::ConvertNothing)?;
        copy(source, &path)?;
        Ok(path)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        // Only ever the folder that was made above. A program that was
        // just ended, or a virus scanner, may hold a file for a moment.
        for _ in 0..RENAME_TRIES {
            match fs::remove_dir_all(&self.path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    std::thread::sleep(RENAME_PAUSE);
                }
                _ => return,
            }
        }
    }
}

/// Where the copy of a file goes. It keeps its name, because a document
/// may print that on its pages, unless Office could not open so long a
/// path.
fn path_of_copy(folder: &Path, source: &Path) -> Option<PathBuf> {
    let path = folder.join(source.file_name()?);
    if path.as_os_str().encode_wide().count() <= OFFICE_PATH_MAX {
        return Some(path);
    }
    let mut short = OsString::from("document.");
    short.push(source.extension().unwrap_or_default());
    Some(folder.join(short))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::scratch::Scratch;

    #[test]
    fn every_workspace_is_new_and_goes_with_its_contents() {
        let scratch = Scratch::new("workspace");
        let first = Workspace::create(scratch.path()).unwrap();
        let second = Workspace::create(scratch.path()).unwrap();
        assert_ne!(first.path(), second.path());
        assert_eq!(first.path().parent(), Some(scratch.path()));
        assert_eq!(fs::read_dir(first.path()).unwrap().count(), 0);

        fs::create_dir(first.path().join("profile")).unwrap();
        fs::write(first.path().join("profile").join("settings"), "x").unwrap();
        let (gone, stays) = (first.path().to_path_buf(), second.path().to_path_buf());
        drop(first);
        assert!(!gone.exists());
        assert!(stays.is_dir());
    }

    #[test]
    fn a_copy_has_the_name_of_the_original_and_goes_even_when_read_only() {
        let scratch = Scratch::new("workspace-copy");
        let original = scratch.path().join("Mijn brief.docx");
        fs::write(&original, "what it says").unwrap();
        let lock = |locked: bool| {
            let mut rights = fs::metadata(&original).unwrap().permissions();
            rights.set_readonly(locked);
            fs::set_permissions(&original, rights).unwrap();
        };
        lock(true);
        let room = Workspace::create(scratch.path()).unwrap();
        let copy = room.copy_of(0, &original).unwrap();
        assert_eq!(copy.file_name(), original.file_name());
        assert!(copy.starts_with(room.path()));
        assert_eq!(fs::read_to_string(&copy).unwrap(), "what it says");
        // Another file with the same name does not get in its way.
        assert_ne!(room.copy_of(1, &original).unwrap(), copy);

        let gone = scratch.path().join("gone.docx");
        assert_eq!(room.copy_of(2, &gone), Err(Text::ConvertCannotWrite));
        let folder = room.path().to_path_buf();
        drop(room);
        assert!(!folder.exists());
        assert_eq!(fs::read_to_string(&original).unwrap(), "what it says");
        lock(false);
    }

    #[test]
    fn a_path_too_long_for_office_gets_a_short_name() {
        let folder = Path::new(r"C:\Temp\notch-1-0\copy-0");
        let fits = "a".repeat(OFFICE_PATH_MAX - folder.as_os_str().len() - 6);
        let source = |stem: &str| PathBuf::from(format!(r"D:\{stem}.docx"));
        assert_eq!(
            path_of_copy(folder, &source(&fits)).unwrap().file_name(),
            source(&fits).file_name()
        );
        assert_eq!(
            path_of_copy(folder, &source(&format!("{fits}a"))).unwrap(),
            folder.join("document.docx")
        );
        assert_eq!(path_of_copy(folder, Path::new(r"D:\")), None);
    }

    #[test]
    fn a_root_that_is_not_there_is_an_error() {
        let scratch = Scratch::new("workspace-missing");
        assert!(Workspace::create(&scratch.path().join("nowhere")).is_err());
        assert!(Workspace::root().is_absolute());
    }
}
