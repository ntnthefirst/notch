//! Getting a frame onto the screen. The panel decides what a frame looks
//! like and where it goes. How it reaches the glass is behind this trait,
//! so another way of presenting can replace this one without the rest of
//! the panel noticing.

use crate::geometry::{Point, Rect, Step};
use crate::look::Look;
use crate::platform::bitmap::Pixels;
use crate::platform::layered::Surface;
use crate::platform::px::{PxPoint, PxSize};
use crate::platform::window::WindowId;
use crate::render::{Canvas, Factory, Result};
use crate::shell::{self, ShellGeometry};
use crate::theme::Palette;
use crate::theme::palette::DARK;
use crate::theme::panel::{CATCH, CLEAR};

/// One picture of the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Where the top-left corner of the window is on the desktop.
    pub origin: PxPoint,
    /// The size of the window.
    pub size: PxSize,
    /// Pixels per DIP.
    pub scale: f32,
    /// The shell as it is right now, in DIPs from the corner of the window.
    pub shell: ShellGeometry,
    /// The strip along the edge of the screen, in DIPs from the corner of
    /// the window, while something is dragged to it. Windows offers a drag
    /// only to a window that is not see-through where the pointer is, so
    /// the strip is filled with next to nothing.
    pub catch: Option<Rect>,
}

/// Draws what is on the shell, on top of it. It is told whether the canvas
/// is a new one: pictures that were handed to an earlier canvas cannot be
/// drawn on it.
pub type Drawing<'a> = dyn FnMut(&Canvas<'_>, bool) -> Result<()> + 'a;

/// Puts frames on screen.
pub trait Presenter {
    /// Shows `frame` in `window`, moving and resizing it to fit, with
    /// `content` drawn on the shell.
    fn present(&mut self, window: WindowId, frame: &Frame, content: &mut Drawing<'_>)
    -> Result<()>;

    /// Lets go of everything that was only needed to draw. Called when the
    /// panel is hidden; the next frame builds it again.
    fn release(&mut self);
}

/// Presents through a layered window: each frame is drawn in memory and
/// handed to Windows whole, with the opacity of every pixel.
pub struct LayeredPresenter {
    factory: Factory,
    surface: Option<Surface>,
    scale: f32,
    look: Look,
    palette: Palette,
    /// The texture of the glass, while there is glass to draw.
    grain: Option<Pixels>,
}

impl LayeredPresenter {
    pub fn new() -> Result<Self> {
        Ok(Self {
            factory: Factory::new()?,
            surface: None,
            scale: 0.0,
            look: Look::Solid,
            palette: DARK,
            grain: None,
        })
    }

    /// Draws every frame from now on in this look and these colours. It is
    /// solid and dark to begin with. Glass is for a panel with something blurred behind it, which
    /// is what [`GlassPresenter`](super::glass::GlassPresenter) sees to.
    pub(super) fn wear(&mut self, look: Look, palette: Palette) {
        self.look = look;
        self.palette = palette;
        self.grain = match look {
            Look::Glass => self.grain.take().or_else(shell::glass::grain),
            Look::Solid => None,
        };
    }

    /// How opaque a pixel of the last frame is.
    #[cfg(all(test, feature = "dev"))]
    pub(super) fn opacity_at(&self, x: i32, y: i32) -> Option<u8> {
        self.surface.as_ref()?.opacity_at(x, y)
    }

    /// Makes sure there is a surface for this frame: the one from the last
    /// frame when it still fits, a new one otherwise. Returns whether it is
    /// a new one.
    fn renew_surface(&mut self, frame: &Frame) -> Result<bool> {
        let fits = self.scale == frame.scale
            && self
                .surface
                .as_ref()
                .is_some_and(|surface| surface.size() == frame.size);
        if !fits {
            // The old one goes first, so the two never exist side by side.
            self.surface = None;
            self.scale = frame.scale;
            self.surface = Some(Surface::new(&self.factory, frame.size, frame.scale)?);
        }
        Ok(!fits)
    }
}

impl Presenter for LayeredPresenter {
    fn present(
        &mut self,
        window: WindowId,
        frame: &Frame,
        content: &mut Drawing<'_>,
    ) -> Result<()> {
        let geometry = frame.shell;
        let catch = frame.catch;
        let origin = frame.origin;
        let is_new = self.renew_surface(frame)?;
        let Some(surface) = &self.surface else {
            return Ok(());
        };
        surface.draw(&self.factory, |canvas| {
            canvas.clear(CLEAR);
            if let Some(strip) = catch {
                fill(canvas, &strip)?;
            }
            let palette = &self.palette;
            match (self.look, &self.grain) {
                (Look::Glass, Some(grain)) => shell::paint_glass(canvas, &geometry, palette, grain),
                _ => shell::paint(canvas, &geometry, palette),
            }?;
            content(canvas, is_new)
        })?;
        surface.show_on(window, origin)
    }

    fn release(&mut self) {
        self.surface = None;
        self.grain = None;
    }
}

/// Fills the strip that catches a drag.
fn fill(canvas: &Canvas<'_>, strip: &Rect) -> Result<()> {
    let right = strip.origin.x + strip.size.width;
    let bottom = strip.origin.y + strip.size.height;
    let corners = [
        Step::Line(Point::new(right, strip.origin.y)),
        Step::Line(Point::new(right, bottom)),
        Step::Line(Point::new(strip.origin.x, bottom)),
    ];
    canvas.fill_path(strip.origin, &corners, CATCH)
}

// Reading a pixel back is part of the test tooling.
#[cfg(all(test, feature = "dev"))]
mod tests {
    use super::*;

    #[test]
    fn the_strip_is_next_to_nothing_but_not_see_through() {
        let factory = Factory::new().unwrap();
        for (scale, size) in [(1.0, PxSize::new(800, 224)), (1.5, PxSize::new(1200, 336))] {
            let surface = Surface::new(&factory, size, scale).unwrap();
            surface
                .draw(&factory, |canvas| {
                    canvas.clear(CLEAR);
                    fill(canvas, &Rect::new(296.0, 0.0, 208.0, 2.0))
                })
                .unwrap();
            let px = |dips: f32| (dips * scale) as i32;
            for (x, y) in [(296.0, 0.0), (503.5, 0.0), (400.0, 1.5)] {
                let opacity = surface.opacity_at(px(x), px(y)).unwrap();
                assert!((1..=4).contains(&opacity), "{scale}: {x}, {y}: {opacity}");
            }
            for (x, y) in [(295.0, 0.0), (504.5, 0.0), (400.0, 2.5)] {
                assert_eq!(
                    surface.opacity_at(px(x), px(y)),
                    Some(0),
                    "{scale}: {x}, {y}"
                );
            }
        }
    }
}
