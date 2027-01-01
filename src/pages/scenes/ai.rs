//! The AI page in every state: the sessions beside the switches, a
//! question with three and with six answers, the list while questions
//! wait, what linking changes, and what goes wrong.

use super::{Stage, World};
use crate::ai::Tool;
use crate::ai::link::{Roots, Route, places};
use crate::dev::sample::{State, ai};
use crate::dev::scenes::Variant;
use crate::geometry::Point;
use crate::pages::ai::{AiView, BACK, Change, LinkState, ToolLink, switch_id};
use crate::pages::{Input, PageId};
use crate::render::{Canvas, Result};
use crate::strings::Lang;
use crate::theme::Palette;
use crate::theme::gallery::{DESERT, NIGHT_SKY};
use crate::ui::Id;

impl World {
    /// What the AI tools do in `state`, as heard at the time the clocks
    /// stand at now.
    #[must_use]
    pub fn with_ai(mut self, state: State) -> Self {
        let sample = super::world::known(ai::sample(state, self.lang));
        let roots = Roots {
            home: Some(r"C:\Users\voorbeeld".into()),
            roaming: Some(r"C:\Users\voorbeeld\AppData\Roaming".into()),
            claude_config_dir: None,
            codex_home: None,
        };
        let file = |tool| places(tool, &roots).map(|found| found.servers.display().to_string());
        let tools = sample.links.iter().map(|(tool, linked)| ToolLink {
            tool: *tool,
            state: Some(match linked {
                Some(linked) => LinkState::On {
                    hooks: *linked == crate::ai::link::Linked::Full,
                },
                None if state == State::Failing => LinkState::NotFound,
                None => LinkState::Off,
            }),
            route: linked.map(|_| match tool {
                Tool::ClaudeDesktop => Route::Program,
                _ => Route::Address,
            }),
            busy: false,
            changes: vec![Change {
                file: file(*tool).unwrap_or_default(),
                what: crate::strings::Text::AiAddsServer,
            }],
        });
        let tools = tools.collect();
        self.ai = Some(AiView {
            linked: false,
            connection: None,
            at_ms: self.now_ms(),
            sessions: sample.sessions(),
            questions: sample.questions(),
            notices: sample.notices(),
            tools,
            said: (state == State::Failing).then_some(crate::strings::Text::AiToolMissing),
        });
        self
    }
}

/// Long enough for answers that just appeared to take a press.
const ARMED: f64 = 1.0;

/// An ordinary morning without a question.
pub fn sessions(lang: Lang) -> World {
    let mut world = World::quiet(lang).with_ai(State::Full);
    if let Some(ai) = world.ai.as_mut() {
        ai.questions.clear();
    }
    world
}

/// One tool waits for an answer.
pub fn asked(lang: Lang) -> World {
    World::quiet(lang).with_ai(State::Waiting)
}

/// A question as long as they come, with six answers.
pub fn six_answers(lang: Lang) -> World {
    let mut world = World::quiet(lang).with_ai(State::Busy);
    if let Some(ai) = world.ai.as_mut() {
        ai.questions.retain(|question| question.options.len() > 3);
        ai.questions.truncate(1);
    }
    world
}

/// Everything at once, without the questions.
pub fn crowded(lang: Lang) -> World {
    let mut world = World::quiet(lang).with_ai(State::Busy);
    if let Some(ai) = world.ai.as_mut() {
        ai.questions.clear();
    }
    world
}

pub fn nothing_linked(lang: Lang) -> World {
    World::quiet(lang).with_ai(State::Empty)
}

pub fn not_there(lang: Lang) -> World {
    World::quiet(lang).with_ai(State::Failing)
}

/// The page at rest: drawn, and drawn again when its answers count.
fn show(canvas: &Canvas<'_>, variant: &Variant, mut world: World, text: f32) -> Result<()> {
    let mut stage = Stage::new(canvas, variant, PageId::Ai)?;
    stage.host.set_text_scale(text);
    stage.draw(&world)?;
    world.wait(ARMED);
    stage.draw(&world)
}

/// The page after a click on the element `id`.
fn clicked(canvas: &Canvas<'_>, variant: &Variant, mut world: World, id: Id) -> Result<()> {
    let mut stage = Stage::new(canvas, variant, PageId::Ai)?;
    stage.draw(&world)?;
    world.wait(ARMED);
    stage.draw(&world)?;
    let frame = stage.host.kit().frame();
    let at = frame
        .get(id)
        .map_or(Point::new(0.0, 0.0), |e| e.rect.center());
    stage.act(&world, |host, cx| {
        for input in [
            Input::Down {
                at,
                shift: false,
                ctrl: false,
            },
            Input::Up(at),
            Input::Leave,
        ] {
            host.input(input, cx);
        }
    });
    stage.draw(&world)?;
    world.wait(ARMED);
    stage.draw(&world)
}

pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, sessions(variant.lang), 1.0)
}

pub(super) fn question(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, asked(variant.lang), 1.0)
}

pub(super) fn many_answers(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, six_answers(variant.lang), 1.0)
}

pub(super) fn overview(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = World::quiet(variant.lang).with_ai(State::Full);
    clicked(canvas, variant, world, BACK)
}

pub(super) fn confirm(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let id = switch_id(crate::ai::Tool::ClaudeDesktop);
    clicked(canvas, variant, sessions(variant.lang), id)
}

pub(super) fn empty(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, nothing_linked(variant.lang), 1.0)
}

pub(super) fn failing(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, not_there(variant.lang), 1.0)
}

pub(super) fn loading(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, World::quiet(variant.lang), 1.0)
}

pub(super) fn busy(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, crowded(variant.lang), 1.0)
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, crowded(variant.lang), 1.5)
}

pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, crowded(variant.lang), 2.25)
}

pub(super) fn question_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, six_answers(variant.lang), 2.25)
}

fn in_contrast(canvas: &Canvas<'_>, variant: &Variant, palette: Palette) -> Result<()> {
    let mut world = asked(variant.lang);
    world.palette = palette;
    show(canvas, variant, world, 1.0)
}

pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    in_contrast(canvas, variant, Palette::high_contrast(&NIGHT_SKY))
}

pub(super) fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    in_contrast(canvas, variant, Palette::high_contrast(&DESERT))
}

/// The tile of the home page while a tool waits.
pub(super) fn home_question(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = World::new(variant.lang).with_ai(State::Waiting);
    Stage::show(canvas, variant, PageId::Home, &world, 1.0)
}

/// The small notch while a tool waits, over an empty stage.
pub(super) fn small_question(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = World::new(variant.lang).with_ai(State::Waiting);
    super::small::one(canvas, variant, &world)
}
