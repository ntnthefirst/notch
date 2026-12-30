//! The real window in front, and the selection Explorer tells of.

use std::path::PathBuf;

use windows::core::Error;

use super::{Front, FrontWindow, Unread, WindowId};
use crate::platform::com::{Apartment, Threading};
use crate::platform::foreground;

/// The desktop of this PC. Making it asks nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemFront;

impl Front for SystemFront {
    fn current(&self) -> Option<FrontWindow> {
        foreground::current()
    }

    fn selected_files(&self, window: WindowId, most: usize) -> Result<Vec<PathBuf>, Unread> {
        let unread = |error: Error| Unread(error.code().0);
        let _apartment = Apartment::enter(Threading::Single).map_err(unread)?;
        foreground::selected_files(window, most).map_err(unread)
    }
}
