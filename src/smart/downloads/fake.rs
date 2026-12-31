//! A folder of a test, with real files in it.

use std::fs;
use std::path::{Path, PathBuf};

use super::Downloads;

/// A folder with downloads below the test profile.
#[derive(Clone, Debug)]
pub struct FakeDownloads {
    folder: PathBuf,
}

impl FakeDownloads {
    pub fn new(data: &Path) -> Self {
        Self {
            folder: data.join("downloads"),
        }
    }
}

impl Downloads for FakeDownloads {
    /// Makes the folder, as Windows has made that of the user.
    fn folder(&self) -> Option<PathBuf> {
        fs::create_dir_all(&self.folder).ok()?;
        Some(self.folder.clone())
    }
}
