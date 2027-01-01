//! Presents the panel as glass: the picture of the layered presenter, with
//! what lies behind the panel blurred in a second window right below it.
//!
//! # Wiring
//!
//! The presenter and the chooser are made in `src/app/parts/glass.rs`, and
//! `src/app/running.rs` starts the watch, which has the panel drawn again
//! when the look changed. What draws the content of a frame takes its
//! colours from [`Chooser::palette`], after the presenter was asked for the
//! frame: when glass fails, the chooser says solid from that very frame on.
//!
//! The blur only exists while the panel shows. Nothing of it is kept when
//! the panel hides, except the queue the compositor needs on this thread.

#[cfg(feature = "dev")]
use std::cell::Cell;
use std::rc::Rc;

use super::presenter::{Drawing, Frame, LayeredPresenter, Presenter};
use crate::look::{Chooser, Look};
use crate::platform::backdrop::{Backdrop, Pane, Queue};
use crate::platform::px::PxRect;
use crate::platform::window::WindowId;
use crate::render::Result;
use crate::shell::ShellGeometry;
use crate::shell::glass::glass_height;
use crate::theme::glass::{BLUR_FROM, BLUR_INSET, BLUR_LEAD};

/// Something that shows the blur below the panel.
trait Blur {
    fn show(&mut self, at: PxRect, pane: Pane) -> Result<()>;
    fn hide(&mut self);
}

impl Blur for Backdrop {
    fn show(&mut self, at: PxRect, pane: Pane) -> Result<()> {
        Backdrop::show(self, at, pane)
    }

    fn hide(&mut self) {
        Backdrop::hide(self);
    }
}

/// A blur that is nowhere, for a test of what happens around it.
#[cfg(feature = "dev")]
struct Pretended(Rc<Cell<bool>>);

#[cfg(feature = "dev")]
impl Blur for Pretended {
    fn show(&mut self, _: PxRect, _: Pane) -> Result<()> {
        match self.0.get() {
            true => Err(windows::Win32::Foundation::E_FAIL.into()),
            false => Ok(()),
        }
    }

    fn hide(&mut self) {}
}

type Maker = Box<dyn FnMut(WindowId) -> Result<Box<dyn Blur>>>;

/// Presents glass while the chooser says so and the solid panel otherwise.
pub struct GlassPresenter {
    picture: LayeredPresenter,
    chooser: Rc<Chooser>,
    // Before the maker: the queue in there has to outlive the blur.
    blur: Option<Box<dyn Blur>>,
    make: Maker,
    /// The body of the shell in the frame before this one.
    before: Option<ShellGeometry>,
}

impl GlassPresenter {
    pub fn new(chooser: Rc<Chooser>) -> Result<Self> {
        let mut queue = None;
        let make = move |panel| -> Result<Box<dyn Blur>> {
            // Made on first use: a panel that is never glass never has it.
            let queue = match &mut queue {
                Some(queue) => queue,
                none => none.insert(Queue::for_this_thread()?),
            };
            Ok(Box::new(Backdrop::new(queue, panel)?))
        };
        Self::with(chooser, Box::new(make))
    }

    /// With a blur that only pretends, and fails while `broken` is set.
    #[cfg(feature = "dev")]
    pub fn pretending(chooser: Rc<Chooser>, broken: Rc<Cell<bool>>) -> Result<Self> {
        let make =
            move |_| -> Result<Box<dyn Blur>> { Ok(Box::new(Pretended(Rc::clone(&broken)))) };
        Self::with(chooser, Box::new(make))
    }

    fn with(chooser: Rc<Chooser>, make: Maker) -> Result<Self> {
        Ok(Self {
            picture: LayeredPresenter::new()?,
            chooser,
            blur: None,
            make,
            before: None,
        })
    }

    fn glass(&mut self, window: WindowId, frame: &Frame, content: &mut Drawing<'_>) -> Result<()> {
        self.back(window, frame)?;
        self.picture.wear(Look::Glass, self.chooser.palette());
        self.picture.present(window, frame, content)
    }

    /// Puts the blur behind the glass part of this frame.
    fn back(&mut self, window: WindowId, frame: &Frame) -> Result<()> {
        let before = self.before.replace(frame.shell);
        let Some(pane) = pane(&frame.shell, before.as_ref(), frame.scale) else {
            if let Some(blur) = &mut self.blur {
                blur.hide();
            }
            return Ok(());
        };
        let blur = match &mut self.blur {
            Some(blur) => blur,
            none => none.insert((self.make)(window)?),
        };
        blur.show(PxRect::at(frame.origin, frame.size), pane)
    }
}

impl Presenter for GlassPresenter {
    fn present(
        &mut self,
        window: WindowId,
        frame: &Frame,
        content: &mut Drawing<'_>,
    ) -> Result<()> {
        if self.chooser.look() == Look::Glass {
            if self.glass(window, frame, content).is_ok() {
                return Ok(());
            }
            // This same frame is solid then.
            self.chooser.glass_failed();
        }
        self.blur = None;
        self.before = None;
        self.picture.wear(Look::Solid, self.chooser.palette());
        self.picture.present(window, frame, content)
    }

    fn release(&mut self) {
        self.blur = None;
        self.before = None;
        self.picture.release();
    }
}

/// The part of the window to blur for a shell, in pixels. Nothing while
/// the shell is as good as solid.
///
/// It stays inside the shell on every side, and starts at the top, under
/// the solid part. The picture and the blur reach the screen by different ways,
/// and the blur may be a frame late: while the shell shrinks it is
/// therefore cut to about where the shell will be in the next frame, so it never
/// sticks out.
fn pane(shell: &ShellGeometry, before: Option<&ShellGeometry>, scale: f32) -> Option<Pane> {
    if glass_height(shell) < BLUR_FROM {
        return None;
    }
    let before = before.unwrap_or(shell);
    let narrower = BLUR_LEAD * ((before.width - shell.width) / 2.0).max(0.0);
    let lower = BLUR_LEAD * (before.height - shell.height).max(0.0);
    let left = shell.left + BLUR_INSET + narrower;
    let width = shell.width - 2.0 * (BLUR_INSET + narrower);
    let height = shell.height - BLUR_INSET - lower;
    let corner = shell.corner.min(width / 2.0).min(height / 2.0);
    (width > 0.0 && height > 0.0).then_some(Pane {
        left: left * scale,
        top: 0.0,
        width: width * scale,
        height: height * scale,
        corner: corner.max(0.0) * scale,
    })
}

#[cfg(test)]
mod tests;
