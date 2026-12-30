//! What is dragged onto a page by another program, and what a page lets
//! the user drag out.
//!
//! A drag from outside is not input: the program it comes from waits for
//! an answer, which is what the pointer shows. So it reaches a page by
//! calls of its own, [`Page::hovered`](super::Page::hovered) and
//! [`Page::dropped`](super::Page::dropped).

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use super::page::PageId;
use crate::geometry::Point;
use crate::platform::bitmap::Pixels;
use crate::shelf::payload::Offer;

/// One step of a drag that comes from another program. Pulling at the page
/// itself with the mouse is [`Drag`](super::Drag).
#[derive(Clone, Copy, Debug)]
pub enum Hover<'a> {
    /// It is over the panel, at a point in DIPs from its corner. Text is
    /// only known when it is dropped.
    Over { offer: &'a Offer, at: Point },
    /// It went away, was dropped, or went on to another page.
    Gone,
}

/// The page that takes what no other page has a use for.
pub(super) const fn taker(offer: &Offer) -> PageId {
    match offer {
        Offer::Files(_) => PageId::Tray,
        Offer::Text => PageId::Notes,
    }
}

/// Files on their way out of the panel, under the pointer.
#[derive(Clone, PartialEq, Eq)]
pub struct Carried {
    pub files: Vec<PathBuf>,
    /// What the pointer drags along, held in the middle.
    pub picture: Option<Arc<Pixels>>,
}

/// Paths can be private, so this only counts them.
impl fmt::Debug for Carried {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Carried({})", self.files.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_carried_out_never_shows_up_in_debug_output() {
        let carried = Carried {
            files: vec![PathBuf::from(r"C:\Users\ada\geheim.pdf")],
            picture: None,
        };
        assert_eq!(format!("{carried:?}"), "Carried(1)");
    }
}
