//! What stands on the shell, as the panel sees it. The panel draws the
//! shell, decides when it comes and goes and when a frame is due; whoever
//! is connected draws on it and hears what the user does there.

use std::fmt;

use super::presenter::Frame;
use crate::geometry::Rect;
use crate::motion::Pace;
use crate::pages::{Between, Input};
use crate::platform::window::WindowId;
use crate::render::{Canvas, Result};
use crate::settings::pages::Page;
use crate::shell::ShellGeometry;
use crate::ui::Needs;

use super::clock::Tick;

/// What of the content a frame has room for, in DIPs from the corner of
/// the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    /// The small notch, with its body here. While it slides out of the top
    /// of the screen part of the body lies above it.
    Small(Rect),
    /// The notch on its way between small and open.
    Between(Between),
    /// The open panel, with its body here.
    Open(Rect),
}

impl View {
    /// The view that goes with a shell of this shape. Nothing when there
    /// is no shell to draw on.
    pub fn on(shell: &ShellGeometry) -> Option<Self> {
        // Not above zero, which a shape that is no number is not either.
        if !(shell.width > 0.0 && shell.height > 0.0) {
            return None;
        }
        let centre = shell.left + shell.width / 2.0;
        let body = |rest: &ShellGeometry| {
            Rect::new(centre - rest.width / 2.0, 0.0, rest.width, rest.height)
        };
        let (small, open) = (ShellGeometry::small(0.0), ShellGeometry::open(0.0));
        if shell.width <= small.width {
            let above = small.height - shell.height;
            return Some(Self::Small(body(&small).moved(0.0, -above.max(0.0))));
        }
        if shell.width >= open.width {
            return Some(Self::Open(body(&open)));
        }
        Some(Self::Between(Between {
            small: body(&small),
            open: body(&open),
            body: Rect::new(shell.left, 0.0, shell.width, shell.height),
            progress: (shell.width - small.width) / (open.width - small.width),
        }))
    }
}

/// One frame, for whoever draws on the shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    pub view: View,
    /// Pixels per DIP.
    pub scale: f32,
    pub now: Tick,
    /// How fast things move: not at all when Windows does not animate.
    pub pace: Pace,
    /// Where the corner of the window is on the desktop, in pixels.
    pub origin: crate::platform::px::PxPoint,
}

impl Scene {
    pub(super) fn of(frame: &Frame, now: Tick, pace: Pace) -> Option<Self> {
        Some(Self {
            view: View::on(&frame.shell)?,
            scale: frame.scale,
            now,
            pace,
            origin: frame.origin,
        })
    }
}

/// Whoever stands on the panel. Every call comes on the thread of the
/// panel, and may ask the panel for something on the spot.
pub trait Content {
    /// Draws what `scene` has room for, and says what it needs next. With
    /// `fresh` the canvas is a new one: pictures from earlier frames
    /// cannot be drawn on it.
    fn draw(&self, canvas: &Canvas<'_>, scene: &Scene, fresh: bool) -> Result<Needs>;

    /// That frame is on screen.
    fn drawn(&self, scene: &Scene);

    /// The user did something on the shell. Returns whether the press of
    /// the main button that is going on, or that just ended, belongs to
    /// something in particular. The panel leaves such a press alone;
    /// any other may turn out to put the panel away, or to open it.
    fn input(&self, input: Input) -> bool;

    /// The panel is asked for this page, and opens on it.
    fn show(&self, page: Page);

    /// The panel goes from the screen. The window is still there.
    fn hidden(&self);

    /// Where the caret of the field that has the keyboard is.
    fn caret(&self) -> Option<Rect>;

    /// A screen reader asks what is on the panel, with the two values of
    /// its message. Nothing leaves the answer to Windows.
    fn object(&self, _window: WindowId, _wparam: usize, _lparam: isize) -> Option<isize> {
        None
    }
}

impl fmt::Debug for dyn Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Content")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(width: f32, height: f32) -> ShellGeometry {
        ShellGeometry {
            left: 400.0 - width / 2.0,
            width,
            height,
            ..ShellGeometry::small(0.0)
        }
    }

    #[test]
    fn at_rest_the_view_is_the_body_of_the_shell() {
        let small = ShellGeometry::small(296.0);
        let body = Rect::new(296.0, 0.0, small.width, small.height);
        assert_eq!(View::on(&small), Some(View::Small(body)));
        let open = ShellGeometry::open(40.0);
        let body = Rect::new(40.0, 0.0, open.width, open.height);
        assert_eq!(View::on(&open), Some(View::Open(body)));
    }

    #[test]
    fn the_small_notch_slides_along_with_its_shell() {
        let Some(View::Small(body)) = View::on(&shell(208.0, 12.0)) else {
            panic!("no small notch");
        };
        assert_eq!((body.top(), body.bottom()), (-20.0, 12.0));
        // A spring that overshoots does not pull it off the edge.
        let Some(View::Small(body)) = View::on(&shell(208.0, 34.0)) else {
            panic!("no small notch");
        };
        assert_eq!(body.top(), 0.0);
    }

    #[test]
    fn halfway_both_bodies_stand_where_they_belong() {
        let halfway = f32::midpoint(208.0, 720.0);
        let Some(View::Between(between)) = View::on(&shell(halfway, 100.0)) else {
            panic!("not between");
        };
        assert!((between.progress - 0.5).abs() < 1e-6);
        assert_eq!(between.small.left(), 296.0);
        assert_eq!(between.open.left(), 40.0);
        assert_eq!(
            between.body,
            Rect::new(400.0 - halfway / 2.0, 0.0, halfway, 100.0)
        );
    }

    #[test]
    fn past_its_full_width_the_panel_stands_still() {
        assert_eq!(
            View::on(&shell(731.0, 212.0)),
            View::on(&shell(720.0, 208.0))
        );
    }

    #[test]
    fn without_a_shell_there_is_nothing_to_draw_on() {
        assert_eq!(View::on(&shell(208.0, 0.0)), None);
        assert_eq!(View::on(&shell(208.0, f32::NAN)), None);
    }
}
