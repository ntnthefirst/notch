//! A folder of our own for programs that will not write where they are
//! told: Office and LibreOffice pick the name of their result, or its
//! extension, themselves. They write here, and what they made is copied
//! to its place beside the original afterwards.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::theme::convert::NAME_ATTEMPTS;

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
}

impl Drop for Workspace {
    fn drop(&mut self) {
        // Only ever the folder that was made above.
        let _ = fs::remove_dir_all(&self.path);
    }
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
    fn a_root_that_is_not_there_is_an_error() {
        let scratch = Scratch::new("workspace-missing");
        assert!(Workspace::create(&scratch.path().join("nowhere")).is_err());
        assert!(Workspace::root().is_absolute());
    }
}
