//! The real folder.

use std::path::PathBuf;

use super::Downloads;
use crate::platform::folders;

/// The downloads of the user. Making it asks nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemDownloads;

impl Downloads for SystemDownloads {
    fn folder(&self) -> Option<PathBuf> {
        folders::downloads().ok()
    }
}
