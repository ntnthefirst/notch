//! What the clipboard page is lent, and what it asks for. The history is
//! the app's: the page has no more than the search, a scroll position and
//! which item is chosen.

use std::fmt;

use crate::clipboard::history::History;
use crate::clipboard::item::{Image, ItemId};
use crate::platform::thumbnails::Found;

/// The copied pictures, decoded to the size they are shown at. Asking
/// never waits: what is not there yet is made, and the page is drawn again
/// when it is ready.
pub trait Pictures {
    /// The picture with its longest side at most `longest` pixels.
    fn find(&self, image: &Image, longest: u32) -> Found;
}

/// Everything the clipboard page shows.
#[derive(Clone, Copy)]
pub struct ClipModel<'a> {
    pub history: &'a History,
    /// Nothing that is copied now is kept.
    pub paused: bool,
    /// Something that went wrong with the clipboard, until the user does
    /// the next thing.
    pub problem: Option<&'a str>,
    pub pictures: &'a dyn Pictures,
}

/// What the page asks the app for, beside what every page can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipEffect {
    /// Put this item back and paste it into the window the user came
    /// from, as plain text or with everything it holds.
    Paste {
        id: ItemId,
        plain: bool,
    },
    Pin {
        id: ItemId,
        pinned: bool,
    },
    Delete(ItemId),
    /// Remove every item that is not pinned.
    ClearAll,
    /// Remove every item, the pinned ones too: asked under Privacy.
    ForgetAll,
    /// Stop keeping what is copied, or keep it again.
    Pause(bool),
}

/// Says how much there is and never what.
impl fmt::Debug for ClipModel<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClipModel")
            .field("items", &self.history.len())
            .field("paused", &self.paused)
            .finish_non_exhaustive()
    }
}
