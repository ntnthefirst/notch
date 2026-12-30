//! The pictures of files, as the page asks for them while it draws.

use std::cell::RefCell;
use std::io;
use std::path::Path;

use super::worker::Wake;
use crate::pages::tray::model::Pictures;
use crate::platform::thumbnails::{Found, Purpose, Thumbnails};

/// Starts the thread that makes the pictures.
pub type MakeThumbnails = Box<dyn Fn(Wake) -> io::Result<Thumbnails>>;

pub(super) struct Album {
    make: MakeThumbnails,
    wake: Wake,
    /// From the first picture that is asked for.
    thumbnails: RefCell<Option<Thumbnails>>,
}

impl Album {
    pub(super) fn new(make: MakeThumbnails, wake: Wake) -> Self {
        Self {
            make,
            wake,
            thumbnails: RefCell::new(None),
        }
    }

    /// Takes in the pictures that are ready. Returns whether there is one
    /// to draw.
    pub(super) fn take_in(&self) -> bool {
        let mut thumbnails = self.thumbnails.borrow_mut();
        thumbnails
            .as_mut()
            .is_some_and(|thumbnails| thumbnails.take_finished() > 0)
    }

    /// The picture of this file may be another one now.
    pub(super) fn forget(&self, path: &Path) {
        if let Some(thumbnails) = self.thumbnails.borrow_mut().as_mut() {
            thumbnails.forget(path);
        }
    }

    #[cfg(all(test, feature = "dev"))]
    pub(super) fn kept_bytes(&self) -> usize {
        let thumbnails = self.thumbnails.borrow();
        thumbnails.as_ref().map_or(0, Thumbnails::kept_bytes)
    }

    /// Nobody looks at the pictures any more.
    pub(super) fn clear(&self) {
        if let Some(thumbnails) = self.thumbnails.borrow_mut().as_mut() {
            thumbnails.clear();
        }
    }
}

impl Pictures for Album {
    fn find(&self, path: &Path, purpose: Purpose, scale: f32) -> Found {
        let mut thumbnails = self.thumbnails.borrow_mut();
        if thumbnails.is_none() {
            // Without the thread every file shows its icon.
            *thumbnails = (self.make)(Wake::clone(&self.wake)).ok();
        }
        thumbnails.as_mut().map_or(Found::Failed, |thumbnails| {
            thumbnails.get(path, purpose.edge_px(scale))
        })
    }
}
