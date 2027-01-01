//! The calendar page in every state: the strip, the month, moments of
//! the way between them, a line being typed, an event that is open, and
//! what a day without anything, words that are too long, large text and
//! the contrast themes make of it.

use super::{Stage, World};
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::pages::calendar::{Notice, handles};
use crate::pages::{Host, Input, PageId, Typing, Wheel};
use crate::render::{Canvas, Result};
use crate::strings::Lang;
use crate::theme::Palette;
use crate::theme::gallery::{DESERT, NIGHT_SKY};
use crate::theme::media::WHEEL_NOTCH;
use crate::ui::Id;

/// Longer than anything on the page takes to come to rest, in seconds.
const REST: f64 = 3.0;
/// Moments of the unfolding, in seconds after the click.
const EARLY: f64 = 0.08;
const HALFWAY: f64 = 0.15;
const LATE: f64 = 0.26;

/// The page on a stage, for a user who does something on it.
struct Play<'a> {
    stage: Stage<'a>,
    world: World,
}

impl<'a> Play<'a> {
    fn new(canvas: &'a Canvas<'a>, variant: &'a Variant, world: World) -> Result<Self> {
        let stage = Stage::new(canvas, variant, PageId::Calendar)?;
        let mut play = Self { stage, world };
        play.after(0.0)?;
        Ok(play)
    }

    /// Lets time go by and draws what is there then.
    fn after(&mut self, seconds: f64) -> Result<()> {
        self.world.wait(seconds);
        self.stage.draw(&self.world)
    }

    fn does(&mut self, what: impl Fn(&mut Host, &mut dyn FnMut(&mut Host, Input))) {
        self.stage.act(&self.world, |host, cx| {
            what(host, &mut |host, input| {
                host.input(input, cx);
            });
        });
    }

    /// Clicks on `id` and moves the pointer out of the way.
    fn click(&mut self, id: Id) {
        self.does(|host, give| {
            let Some(at) = host.kit().frame().get(id).map(|it| it.rect.center()) else {
                return;
            };
            give(host, Input::Move(at));
            give(
                host,
                Input::Down {
                    at,
                    shift: false,
                    ctrl: false,
                },
            );
            give(host, Input::Up(at));
            give(host, Input::Leave);
        });
    }

    fn enter(&mut self, text: &str) {
        self.click(handles::FIELD);
        self.does(|host, give| {
            for typed in text.chars() {
                give(host, Input::Text(Typing::Char(typed)));
            }
        });
    }
}

fn show(canvas: &Canvas<'_>, variant: &Variant, world: &World, text: f32) -> Result<()> {
    Stage::show(canvas, variant, PageId::Calendar, world, text)
}

/// The page as it stands `seconds` after the strip began to unfold.
fn unfolded(canvas: &Canvas<'_>, variant: &Variant, world: World, seconds: f64) -> Result<()> {
    let mut play = Play::new(canvas, variant, world)?;
    play.click(handles::UNFOLD);
    play.after(seconds)
}

/// A morning with something going on, something next, and something over.
pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::new(variant.lang), 1.0)
}

pub(super) fn early(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    unfolded(canvas, variant, World::new(variant.lang), EARLY)
}

pub(super) fn halfway(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    unfolded(canvas, variant, World::new(variant.lang), HALFWAY)
}

pub(super) fn late(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    unfolded(canvas, variant, World::new(variant.lang), LATE)
}

pub(super) fn month(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    unfolded(canvas, variant, World::new(variant.lang), REST)
}

/// The strip on its way to another day, across the end of a month.
pub(super) fn sliding(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut play = Play::new(canvas, variant, World::new(variant.lang))?;
    play.does(|host, give| {
        let days = host.kit().frame().get(handles::DAYS);
        let Some(at) = days.map(|days| days.rect.center()) else {
            return;
        };
        for _ in 0..20 {
            let (dx, dy) = (0, -WHEEL_NOTCH);
            give(host, Input::Wheel(Wheel { at, dx, dy }));
        }
    });
    play.after(HALFWAY)
}

const fn typed(lang: Lang) -> &'static str {
    match lang {
        Lang::Nl => "elke maandag 9u yoga",
        Lang::En => "every monday 9am yoga",
    }
}

/// A line being typed, and what it is read as.
pub(super) fn typing(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut play = Play::new(canvas, variant, World::new(variant.lang))?;
    play.enter(typed(variant.lang));
    play.after(0.0)
}

pub(super) fn typing_in_month(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut play = Play::new(canvas, variant, World::new(variant.lang))?;
    play.click(handles::UNFOLD);
    play.after(REST)?;
    play.enter(typed(variant.lang));
    play.after(REST)
}

/// The row of an event is clicked: the one at `index`.
fn opened(canvas: &Canvas<'_>, variant: &Variant, world: World, index: usize) -> Result<()> {
    let mut play = Play::new(canvas, variant, world)?;
    play.click(handles::event_id(index));
    play.after(REST)
}

/// An event of the user's own that is open.
pub(super) fn event(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    opened(canvas, variant, World::new(variant.lang), 2)
}

/// A meeting of another calendar that is about to start.
pub(super) fn meeting(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::before_meeting(variant.lang), 1.0)
}

/// Something was deleted a moment ago.
pub(super) fn deleted(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::new(variant.lang);
    world.notice = Some(Notice::Deleted(match variant.lang {
        Lang::Nl => "Boodschappen",
        Lang::En => "Groceries",
    }));
    show(canvas, variant, &world, 1.0)
}

/// A day with to-dos among its events, one from last week still open.
pub(super) fn todos(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::new(variant.lang).with_todos(), 1.0)
}

/// The same under the month, with its rings.
pub(super) fn todos_in_month(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    unfolded(canvas, variant, World::new(variant.lang).with_todos(), REST)
}

/// A to-do being typed, with the switch in its preview.
pub(super) fn typing_todo(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut play = Play::new(canvas, variant, World::new(variant.lang))?;
    play.enter(match variant.lang {
        Lang::Nl => "todo kaas kopen vrijdag",
        Lang::En => "to do buy cheese friday",
    });
    play.after(0.0)
}

/// No calendar added and nothing typed yet.
pub(super) fn nothing(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::quiet(variant.lang), 1.0)
}

/// A calendar that is fetched for the first time.
pub(super) fn waiting(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = World::quiet(variant.lang).with_calendar(State::Waiting);
    show(canvas, variant, &world, 1.0)
}

/// Fetching fails; what was there still shows.
pub(super) fn failing(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = World::new(variant.lang).with_calendar(State::Failing);
    show(canvas, variant, &world, 1.0)
}

pub(super) fn busy(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::long(variant.lang), 1.0)
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::long(variant.lang), 1.5)
}

/// The largest text Windows can ask for.
pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::long(variant.lang), 2.25)
}

/// A dark contrast theme, with the month open.
pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::before_meeting(variant.lang);
    world.palette = Palette::high_contrast(&NIGHT_SKY);
    unfolded(canvas, variant, world, REST)
}

/// A light contrast theme.
pub(super) fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::before_meeting(variant.lang);
    world.palette = Palette::high_contrast(&DESERT);
    show(canvas, variant, &world, 1.0)
}
