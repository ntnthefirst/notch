//! Showing the window of another app live inside the panel.
//!
//! Windows sits behind [`LiveView`]. A test profile gets the fake, so no
//! test ever puts a window on the screen or shows what the user is
//! looking at.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemLiveView;

use crate::calls::WindowId;
use crate::platform::px::{PxRect, PxSize};
use crate::platform::window::WindowId as PanelId;
use crate::strings::{Lang, Text};

/// Why there is no live picture of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotShown {
    /// The window was closed.
    Gone,
    /// Windows keeps no picture of a window that is minimised.
    Minimized,
    /// Holds the code Windows gave.
    Failed(i32),
}

impl NotShown {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> String {
        let (text, code) = match self {
            Self::Gone => (Text::WindowGone, None),
            Self::Minimized => (Text::LiveMinimized, None),
            Self::Failed(code) => (Text::LiveFailed, Some(code)),
        };
        text.with_code(lang, code)
    }
}

/// What shows and where, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    /// The part of the window, from the corner of what its program draws.
    pub part: PxRect,
    /// The place on the desktop.
    pub at: PxRect,
}

/// What the app asks of the live picture. It belongs to the thread of the
/// panel window.
pub trait LiveView {
    /// Starts a picture of `source` above `panel`, in place of the one
    /// there was. Nothing shows until [`LiveView::place`] says where.
    /// Returns the size of what there is to see.
    fn open(&mut self, panel: PanelId, source: WindowId) -> Result<PxSize, NotShown>;
    /// The size of what there is to see now: the user can resize the
    /// window, minimise it or close it at any time.
    fn size(&self) -> Result<PxSize, NotShown>;
    /// Shows the picture there, or with `None` hides it for now, which
    /// always works.
    fn place(&mut self, placed: Option<Placed>) -> Result<(), NotShown>;
    /// Ends the picture and lets go of everything.
    fn close(&mut self);
    /// A second picture beside this one, with a life of its own: the
    /// window of the call has one while the video of a player has another.
    fn another(&self) -> Box<dyn LiveView>;
}

#[cfg(test)]
mod tests {
    use super::fake::FakeLiveView;
    use super::*;

    const PANEL: PanelId = PanelId::from_raw(1);
    const VIDEO: WindowId = WindowId(7);
    const SIZE: PxSize = PxSize::new(1_280, 720);

    #[test]
    fn a_window_shows_where_it_is_placed_until_it_is_closed() {
        let scene = FakeLiveView::new();
        let mut live: Box<dyn LiveView> = Box::new(scene.clone());
        assert_eq!(live.open(PANEL, VIDEO), Err(NotShown::Gone));
        scene.put_window(VIDEO, SIZE);
        assert_eq!(live.open(PANEL, VIDEO), Ok(SIZE));
        assert_eq!(scene.shown(), None);
        let placed = Placed {
            part: PxRect::new(0, 0, 1_280, 720),
            at: PxRect::new(10, 10, 266, 154),
        };
        live.place(Some(placed)).unwrap();
        assert_eq!(scene.shown(), Some(placed));
        live.close();
        assert_eq!((scene.shown(), scene.source()), (None, None));
        assert_eq!(live.size(), Err(NotShown::Gone));
    }

    #[test]
    fn a_window_that_stops_showing_says_why() {
        let scene = FakeLiveView::new();
        let mut live = scene.clone();
        scene.put_window(VIDEO, SIZE);
        live.open(PANEL, VIDEO).unwrap();
        let placed = Placed {
            part: PxRect::new(0, 0, 1_280, 720),
            at: PxRect::new(10, 10, 266, 154),
        };
        for reason in [NotShown::Minimized, NotShown::Gone, NotShown::Failed(-1)] {
            scene.fail_with(Some(reason));
            assert_eq!(live.size(), Err(reason));
            assert_eq!(live.place(Some(placed)), Err(reason));
            assert_eq!(live.place(None), Ok(()));
            for lang in Lang::ALL {
                assert!(!reason.sentence(lang).is_empty());
            }
        }
    }
}
