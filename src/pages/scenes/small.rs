//! The small notch in each of its states, side by side on one sheet.
//! Each stands on a body of its own, without the shoulders that fuse the
//! real one to the top edge.

use super::World;
use super::world::minutes;
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::geometry::{Point, Rect, Size};
use crate::pages::{Host, Input, Wheel};
use crate::render::{Canvas, Painter, Result};
use crate::strings::Lang;
use crate::theme::color::SHELL;
use crate::theme::kit::SPACE_ZONE;
use crate::theme::media::WHEEL_NOTCH;
use crate::theme::scene::MARGIN;
use crate::theme::shell::{SMALL_CORNER, SMALL_HEIGHT, SMALL_WIDTH};

const COLUMNS: usize = 2;
const ROWS: usize = 9;

pub(super) const SIZE: Size = Size::new(
    COLUMNS as f32 * (SMALL_WIDTH + MARGIN) + MARGIN,
    ROWS as f32 * (SMALL_HEIGHT + SPACE_ZONE) + SPACE_ZONE,
);

/// What the user does on the notch before it is drawn again.
#[derive(Clone, Copy)]
enum Gesture {
    None,
    /// Two notches of the wheel, away from the user.
    ScrollUp,
    MiddleClick,
}

/// The eighteen states of the sheet, in reading order.
fn states(lang: Lang) -> [(World, Gesture); COLUMNS * ROWS] {
    let world = || World::new(lang);
    let quiet = || World::quiet(lang);
    let mut no_artwork = world();
    no_artwork.has_artwork = false;
    let (short, long) = match lang {
        Lang::Nl => ("Tandarts", "Feestje van tante Godelieve in Oudenaarde"),
        Lang::En => ("Dentist", "Birthday party of aunt Godelieve in Oudenaarde"),
    };
    [
        (quiet(), Gesture::None),
        (world(), Gesture::None),
        (world().paused(), Gesture::None),
        (no_artwork, Gesture::None),
        (quiet().at(minutes(3)).with_call(State::Full), Gesture::None),
        (world().with_focus(State::Full), Gesture::None),
        // The last seconds of the tea.
        (
            quiet().at(minutes(2) + 18_000).with_timer(false),
            Gesture::None,
        ),
        (quiet().at(0).with_timer(true), Gesture::None),
        (quiet().with_finished_job(0, false), Gesture::None),
        (quiet().with_finished_job(0, true), Gesture::None),
        (World::before_meeting(lang), Gesture::None),
        (World::before_meeting(lang).at(minutes(6)), Gesture::None),
        (world(), Gesture::ScrollUp),
        (World::long(lang), Gesture::MiddleClick),
        (world().with_reminder(short, Some(10)), Gesture::None),
        (world().with_reminder(short, Some(0)), Gesture::None),
        (world().with_reminder(long, Some(180)), Gesture::None),
        (world().with_reminder(long, None), Gesture::None),
    ]
}

/// One state on its own, on the stage of an open page.
pub(super) fn one(canvas: &Canvas<'_>, variant: &Variant, world: &World) -> Result<()> {
    let body = Rect::new(MARGIN, SPACE_ZONE, SMALL_WIDTH, SMALL_HEIGHT);
    Painter::new(canvas)?.fill_rounded(body, SMALL_CORNER, SHELL);
    let mut host = Host::new()?;
    world.lend(variant.scale.factor(), |cx| {
        host.draw_small(canvas, cx, body)
    })?;
    Ok(())
}

pub(super) fn states_sheet(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    sheet(canvas, variant, 1.0)
}

/// The same sheet under the largest text Windows can ask for.
pub(super) fn large_text(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    sheet(canvas, variant, 2.25)
}

fn sheet(canvas: &Canvas<'_>, variant: &Variant, text: f32) -> Result<()> {
    let scale = variant.scale.factor();
    for (index, (world, gesture)) in states(variant.lang).iter().enumerate() {
        let (column, row) = (index % COLUMNS, index / COLUMNS);
        let body = Rect::new(
            MARGIN + column as f32 * (SMALL_WIDTH + MARGIN),
            SPACE_ZONE + row as f32 * (SMALL_HEIGHT + SPACE_ZONE),
            SMALL_WIDTH,
            SMALL_HEIGHT,
        );
        let mut host = Host::new()?;
        host.set_text_scale(text);
        let draw = |host: &mut Host| -> Result<()> {
            Painter::new(canvas)?.fill_rounded(body, SMALL_CORNER, SHELL);
            world.lend(scale, |cx| host.draw_small(canvas, cx, body))?;
            Ok(())
        };
        draw(&mut host)?;
        let at = Point::new(body.center().x, body.center().y);
        let input = match gesture {
            Gesture::None => continue,
            Gesture::ScrollUp => Input::Wheel(Wheel {
                at,
                dx: 0,
                dy: 2 * WHEEL_NOTCH,
            }),
            Gesture::MiddleClick => Input::MiddleClick(at),
        };
        world.lend(scale, |cx| host.input(input, cx));
        draw(&mut host)?;
    }
    Ok(())
}
