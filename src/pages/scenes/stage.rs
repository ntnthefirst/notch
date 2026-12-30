//! The open panel on an image, for a scene of a page.

use super::{World, shelf};
use crate::dev::scenes::Variant;
use crate::geometry::{Rect, Size};
use crate::pages::{Context, Host, PageId};
use crate::render::{Canvas, Painter, Result};
use crate::shell::{self, ShellGeometry};
use crate::theme::Palette;
use crate::theme::palette::DARK;
use crate::theme::scene::MARGIN;
use crate::theme::shell::{OPEN_HEIGHT, OPEN_WIDTH};

/// The size of a scene of the open panel: free space on both sides and
/// below. The top of the image is the top edge of the screen.
pub const OPEN: Size = Size::new(OPEN_WIDTH + 2.0 * MARGIN, OPEN_HEIGHT + MARGIN);

/// The rectangle the body of a shell covers.
pub(super) fn body_of(geometry: &ShellGeometry) -> Rect {
    Rect::new(geometry.left, 0.0, geometry.width, geometry.height)
}

/// Draws what the notch stands on: the black shell, or under a contrast
/// theme a body in the colour that theme gives a window, which the shell
/// has no drawing for yet.
pub(super) fn ground(
    canvas: &Canvas<'_>,
    geometry: &ShellGeometry,
    palette: &Palette,
) -> Result<()> {
    if palette.shell == DARK.shell {
        return shell::paint(canvas, geometry);
    }
    let body = body_of(geometry);
    // Taller than the body, so its upper corners fall off the stage.
    let fused = Rect::new(
        body.left(),
        body.top() - geometry.corner,
        body.width(),
        body.height() + geometry.corner,
    );
    Painter::new(canvas)?.fill_rounded(fused, geometry.corner, palette.shell);
    Ok(())
}

/// The open panel, with the pages that are built and a stand-in for
/// every other.
pub struct Stage<'a> {
    pub(super) canvas: &'a Canvas<'a>,
    variant: &'a Variant,
    pub host: Host,
}

impl<'a> Stage<'a> {
    /// A panel that is about to open on `page`.
    pub fn new(canvas: &'a Canvas<'a>, variant: &'a Variant, page: PageId) -> Result<Self> {
        let mut host = Host::with_pages(&shelf())?;
        host.open(Some(page));
        Ok(Self {
            canvas,
            variant,
            host,
        })
    }

    /// The one frame most scenes are: `page` as `world` has it, with text
    /// `text` times its usual size.
    pub fn show(
        canvas: &Canvas<'_>,
        variant: &Variant,
        page: PageId,
        world: &World,
        text: f32,
    ) -> Result<()> {
        let mut stage = Stage::new(canvas, variant, page)?;
        stage.host.set_text_scale(text);
        stage.draw(world)
    }

    /// Pixels per DIP of the image.
    pub fn scale(&self) -> f32 {
        self.variant.scale.factor()
    }

    /// Draws the panel as `world` has it, over everything drawn before.
    pub fn draw(&mut self, world: &World) -> Result<()> {
        let geometry = ShellGeometry::open(MARGIN);
        ground(self.canvas, &geometry, &world.palette)?;
        let (canvas, scale, host) = (self.canvas, self.scale(), &mut self.host);
        world.lend(scale, |cx| host.draw_open(canvas, cx, body_of(&geometry)))?;
        Ok(())
    }

    /// Lets the user do something in `world`, at its time.
    pub fn act(&mut self, world: &World, act: impl FnOnce(&mut Host, &Context<'_>)) {
        let (scale, host) = (self.scale(), &mut self.host);
        world.lend(scale, |cx| act(host, cx));
    }
}
