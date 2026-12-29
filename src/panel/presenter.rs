//! Getting a frame onto the screen. The panel decides what a frame looks
//! like and where it goes. How it reaches the glass is behind this trait,
//! so another way of presenting can replace this one without the rest of
//! the panel noticing.

use crate::platform::layered::Surface;
use crate::platform::px::{PxPoint, PxSize};
use crate::platform::window::WindowId;
use crate::render::{Factory, Result};
use crate::shell::{self, ShellGeometry};
use crate::theme::panel::CLEAR;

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
}

/// Puts frames on screen.
pub trait Presenter {
    /// Shows `frame` in `window`, moving and resizing it to fit.
    fn present(&mut self, window: WindowId, frame: &Frame) -> Result<()>;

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
}

impl LayeredPresenter {
    pub fn new() -> Result<Self> {
        Ok(Self {
            factory: Factory::new()?,
            surface: None,
            scale: 0.0,
        })
    }

    /// The surface for this frame: the one from the last frame when it
    /// still fits, a new one otherwise.
    fn surface_for(&mut self, frame: &Frame) -> Result<&Surface> {
        let fits = self.scale == frame.scale
            && self
                .surface
                .as_ref()
                .is_some_and(|surface| surface.size() == frame.size);
        if !fits {
            // The old one goes first, so the two never exist side by side.
            self.surface = None;
            self.scale = frame.scale;
        }
        match &mut self.surface {
            Some(surface) => Ok(surface),
            empty => Ok(empty.insert(Surface::new(&self.factory, frame.size, frame.scale)?)),
        }
    }
}

impl Presenter for LayeredPresenter {
    fn present(&mut self, window: WindowId, frame: &Frame) -> Result<()> {
        let geometry = frame.shell;
        let origin = frame.origin;
        self.surface_for(frame)?;
        let Some(surface) = &self.surface else {
            return Ok(());
        };
        surface.draw(&self.factory, |canvas| {
            canvas.clear(CLEAR);
            shell::paint(canvas, &geometry)
        })?;
        surface.show_on(window, origin)
    }

    fn release(&mut self) {
        self.surface = None;
    }
}
