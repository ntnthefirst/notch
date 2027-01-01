//! The small notch in each of its states, side by side on one sheet.
//! Each stands on a body of its own, without the shoulders that fuse the
//! real one to the top edge.

use super::World;
use super::world::minutes;
use crate::ai::Tool;
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::geometry::{Point, Rect, Size};
use crate::pages::{Host, Input, Wheel};
use crate::render::{Canvas, Painter, Result};
use crate::smart::context::Offer;
use crate::strings::Lang;
use crate::theme::Palette;
use crate::theme::glass::SHELL_RIM_WIDTH;
use crate::theme::kit::SPACE_ZONE;
use crate::theme::media::WHEEL_NOTCH;
use crate::theme::scene::MARGIN;
use crate::theme::shell::{SMALL_CORNER, SMALL_HEIGHT, SMALL_WIDTH};

const COLUMNS: usize = 2;
const ROWS: usize = 9;

const SMART_ROWS: usize = 5;

pub(super) const SIZE: Size = size(ROWS);
pub(super) const SMART_SIZE: Size = size(SMART_ROWS);

const fn size(rows: usize) -> Size {
    Size::new(
        COLUMNS as f32 * (SMALL_WIDTH + MARGIN) + MARGIN,
        rows as f32 * (SMALL_HEIGHT + SPACE_ZONE) + SPACE_ZONE,
    )
}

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

/// What the smart layer shows, in reading order: a question, a download
/// that can be converted and one that cannot, a nudge, and an offer for
/// each app in front.
fn smart_states(lang: Lang) -> [(World, Gesture); 2 * SMART_ROWS] {
    let world = || World::new(lang);
    let app = |name, offers, files| world().in_front(name, offers, files).offered_on_the_notch();
    let explorer = match lang {
        Lang::Nl => "Verkenner",
        Lang::En => "Explorer",
    };
    [
        world().asked_by(Some(Tool::ClaudeCode)),
        world().asked_by(None),
        world().with_download("verslag.docx", true),
        world().with_download("installatie-3.2.1-x64.exe", false),
        world().with_nudge().with_nudge_on_the_notch(),
        app("Microsoft Edge", &[Offer::SmallScreen], 0),
        app(explorer, &[Offer::Convert], 3),
        app("Word", &[Offer::SaveAsPdf], 0),
        app("Zoom", &[Offer::MuteMicrophone, Offer::Mirror], 0),
        app("Teams", &[Offer::Mirror], 0),
    ]
    .map(|world| (world, Gesture::None))
}

/// What one of them stands on, with the line around it where there is one.
fn stand(canvas: &Canvas<'_>, body: Rect, palette: &Palette) -> Result<()> {
    let painter = Painter::new(canvas)?;
    painter.fill_rounded(body, SMALL_CORNER, palette.shell);
    let line = SHELL_RIM_WIDTH;
    let inside = body.grown(-line / 2.0);
    painter.stroke_rounded(inside, SMALL_CORNER - line / 2.0, line, palette.edge);
    Ok(())
}

/// One state on its own, on the stage of an open page.
pub(super) fn one(canvas: &Canvas<'_>, variant: &Variant, world: &World) -> Result<()> {
    let body = Rect::new(MARGIN, SPACE_ZONE, SMALL_WIDTH, SMALL_HEIGHT);
    stand(canvas, body, &world.palette)?;
    let mut host = Host::new()?;
    world.lend(variant.scale.factor(), |cx| {
        host.draw_small(canvas, cx, body)
    })?;
    Ok(())
}

pub(super) fn states_sheet(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    sheet(canvas, variant, 1.0, &states(variant.lang))
}

/// What the smart layer shows by itself and offers.
pub(super) fn smart_sheet(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    sheet(canvas, variant, 1.0, &smart_states(variant.lang))
}

/// The same sheet under the largest text Windows can ask for.
pub(super) fn large_text(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    sheet(canvas, variant, 2.25, &states(variant.lang))
}

fn sheet(
    canvas: &Canvas<'_>,
    variant: &Variant,
    text: f32,
    states: &[(World, Gesture)],
) -> Result<()> {
    let scale = variant.scale.factor();
    for (index, (world, gesture)) in states.iter().enumerate() {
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
            stand(canvas, body, &world.palette)?;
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
