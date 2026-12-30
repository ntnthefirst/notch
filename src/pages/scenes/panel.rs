//! The open panel around its pages: the switcher under pointer and
//! keyboard, a page sliding in, and the notch growing from small to
//! open with the artwork on its way.

use super::stage::{body_of, ground};
use super::{Stage, World};
use crate::dev::scenes::Variant;
use crate::geometry::Point;
use crate::pages::host::Between;
use crate::pages::{Input, PageId};
use crate::render::{Canvas, Result};
use crate::shell::ShellGeometry;
use crate::theme::gallery::UNDER_WAY;
use crate::theme::kit::TOOLTIP_DELAY;
use crate::theme::pages::{BAND, TAB, TAB_GAP};
use crate::theme::scene::MARGIN;
use crate::theme::shell::{OPEN_WIDTH, SMALL_WIDTH};
use crate::ui::{Key, Stroke};

/// The middle of the tab at `index` among `count`, on the stage.
fn tab_center(index: usize, count: usize) -> Point {
    let step = TAB + TAB_GAP;
    let width = count as f32 * step - TAB_GAP;
    let left = MARGIN + (OPEN_WIDTH - width) / 2.0;
    Point::new(left + index as f32 * step + TAB / 2.0, BAND / 2.0)
}

/// The switcher with the keyboard on the open page and the pointer
/// resting on another tab long enough for its name to show.
pub(super) fn switcher(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::new(variant.lang);
    let mut stage = Stage::new(canvas, variant, PageId::Home)?;
    stage.draw(&world)?;
    stage.act(&world, |host, cx| {
        let tab = Stroke {
            key: Key::Tab,
            shift: false,
            ctrl: false,
        };
        host.input(Input::Key(tab), cx);
        let count = host.pages().len();
        host.input(Input::Move(tab_center(4, count)), cx);
    });
    stage.draw(&world)?;
    world.wait(f64::from(TOOLTIP_DELAY) + UNDER_WAY);
    stage.draw(&world)?;
    // Long enough for the tooltip to have faded in.
    world.wait(1.0);
    stage.draw(&world)
}

/// On the way from the home page to the next one.
pub(super) fn sliding(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::new(variant.lang);
    let mut stage = Stage::new(canvas, variant, PageId::Home)?;
    stage.draw(&world)?;
    stage.act(&world, |host, cx| host.go_to(PageId::Calendar, cx));
    world.wait(UNDER_WAY);
    stage.draw(&world)
}

pub(super) fn growing_early(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    growing(canvas, variant, 0.3)
}

pub(super) fn growing_late(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    growing(canvas, variant, 0.7)
}

/// The value `progress` of the way from `from` to `to`.
fn between(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}

/// The notch `progress` of the way from small to open while music
/// plays: both views over each other, and the artwork between its two
/// places.
fn growing(canvas: &Canvas<'_>, variant: &Variant, progress: f32) -> Result<()> {
    let world = World::new(variant.lang);
    let open = ShellGeometry::open(MARGIN);
    let small = ShellGeometry::small(MARGIN + (OPEN_WIDTH - SMALL_WIDTH) / 2.0);
    let now = ShellGeometry {
        left: between(small.left, open.left, progress),
        width: between(small.width, open.width, progress),
        height: between(small.height, open.height, progress),
        shoulder: between(small.shoulder, open.shoulder, progress),
        corner: between(small.corner, open.corner, progress),
    };
    let mut stage = Stage::new(canvas, variant, PageId::Home)?;
    let scale = stage.scale();
    let host = &mut stage.host;
    let frame = Between {
        small: body_of(&small),
        open: body_of(&open),
        body: body_of(&now),
        progress,
    };
    ground(canvas, &now, &world.palette)?;
    world.lend(scale, |cx| host.draw_between(canvas, cx, frame))?;
    Ok(())
}
