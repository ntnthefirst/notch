//! A small live picture of the window of another app, with zoom and pan:
//! the video that plays on the media page, the call on the page of calls.
//!
//! Windows makes the picture. The window manager draws the window of the
//! other app a second time, as a thumbnail inside a window of this app,
//! and keeps it moving by itself: no frame of it ever passes through this
//! process. It is a layer of its own that lies on top of everything the
//! window under it draws. Protected video stays black in it, and a window
//! that is minimised has no picture.
//!
//! # What the panel window has to do
//!
//! The panel is a layered window that hands Windows a finished picture of
//! itself, and Windows does not promise that a thumbnail shows in a
//! window of that kind. So the live view has a small window of its own,
//! which the real port makes, moves and takes away. It is a plain window
//! without a frame, owned by the panel, so it always lies directly above
//! it. It never becomes the active window, is not in the taskbar or in
//! Alt+Tab, and lets every press and every turn of the wheel through to
//! the panel below it, which is where zoom and pan are handled. The panel
//! window itself does not change. What it owes the live view is this:
//!
//! 1. Hand the port the panel window when the picture starts, on the
//!    thread that runs the messages of the panel.
//! 2. After every frame of the open panel, say where the frame of the
//!    picture is: the rectangle of the element the page drew for it, or
//!    nothing. Nothing while the page slides, while the notch grows or
//!    shrinks, while the panel is dragged, and when the element is not
//!    there. The layer cannot be faded, clipped by the shape of the panel
//!    or drawn over, so it is only there while the page stands still.
//! 3. Close it before the panel hides and before it is destroyed.
//!
//! [`view`] works out what shows and where, without Windows.

pub mod port;
pub mod view;

pub use port::{LiveView, NotShown, Placed};
pub use view::{Placement, View};

use crate::geometry::{Rect, Size};
use crate::platform::px::{PxPoint, PxRect, PxSize};

/// The size of a window in the unit [`View`] works in.
pub fn size_of(source: PxSize) -> Size {
    Size::new(source.width as f32, source.height as f32)
}

/// A placement in the panel as whole pixels: the part of the window, and
/// the place on screen. `panel` is where the panel has its top left
/// corner on screen, `scale` how many pixels a DIP is there. `None` when
/// nothing of it is left after rounding.
pub fn on_screen(placement: &Placement, panel: PxPoint, scale: f32) -> Option<Placed> {
    let round = |rect: Rect, scale: f32, origin: PxPoint| {
        let at = |value: f32, origin: i32| (value * scale).round() as i32 + origin;
        PxRect::new(
            at(rect.left(), origin.x),
            at(rect.top(), origin.y),
            at(rect.right(), origin.x),
            at(rect.bottom(), origin.y),
        )
    };
    let placed = Placed {
        part: round(placement.part, 1.0, PxPoint::default()),
        at: round(placement.at, scale, panel),
    };
    let shows = |rect: &PxRect| rect.width() > 0 && rect.height() > 0;
    (shows(&placed.part) && shows(&placed.at)).then_some(placed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_placement_lands_on_whole_pixels_of_the_screen() {
        let placement = Placement {
            part: Rect::new(10.4, 20.6, 800.0, 400.0),
            at: Rect::new(16.0, 40.0, 270.0, 152.0),
        };
        let placed = on_screen(&placement, PxPoint::new(-600, 0), 1.5).unwrap();
        assert_eq!(placed.at, PxRect::new(-576, 60, -171, 288));
        assert_eq!(placed.part, PxRect::new(10, 21, 810, 421));
    }

    #[test]
    fn a_placement_without_a_pixel_is_none() {
        let placement = Placement {
            part: Rect::new(0.0, 0.0, 0.2, 400.0),
            at: Rect::new(16.0, 40.0, 270.0, 152.0),
        };
        assert_eq!(on_screen(&placement, PxPoint::default(), 1.0), None);
    }
}
