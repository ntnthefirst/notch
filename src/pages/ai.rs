//! The AI page: what the tools are doing, a question one of them puts to
//! the user, and the switches that link them.
//!
//! An answer here gives a tool permission to do something, so nothing is
//! answered that the user did not clearly pick. Answers that just
//! appeared take nothing for a moment, a question that ended is never
//! replaced by the next one on the same spot, and what the user picked is
//! checked against the model before it is asked of the app.

mod answers;
mod confirm;
mod effect;
mod model;
mod overview;
mod tools;
mod words;

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

pub use answers::{BACK, answer_id};
pub use confirm::LINK;
pub use effect::AiEffect;
pub use model::{AiView, Change, Connected, LinkState, ToolLink};
pub use tools::switch_id;

use super::context::Context;
use super::effect::{Effect, Reply};
use super::input::{Loose, Wheel};
use super::layout::hairline_between;
use super::page::{Page, PageId, Want, Wants};
use super::shared::Place;
use crate::ai::Tool;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::ai_page::{ARM_SECONDS, SIDE_WIDTH};
use crate::theme::pages::ZONE_GAP;
use crate::ui::{Action, Id, Key, Scroll, Status, Ui};

/// Every element of the page is named under this.
const AI: Id = Id::new("ai");
const LOADING: Id = AI.child("loading");

/// What the page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Face {
    List,
    Question(u64),
    /// What linking this tool would change.
    Confirm(Tool),
}

/// The question as it was drawn: its words and answers.
#[derive(Debug, PartialEq, Eq)]
struct Drawn {
    id: u64,
    text: String,
    options: Vec<String>,
}

#[derive(Default)]
pub struct AiPage {
    /// What the last frame showed.
    face: Option<Face>,
    confirm: Option<Tool>,
    /// The question on screen.
    shown: Option<u64>,
    /// The user went to the list, or the question on screen ended: the
    /// next one is theirs to open.
    overview: bool,
    /// A question was open at the last frame.
    asked: bool,
    /// On the clock of the frames: before this, answers take nothing.
    armed_at: f64,
    drawn: Option<Drawn>,
    /// The answer that was last scrolled into view for the keyboard.
    revealed: Option<Id>,
    list: Scroll,
    side: Scroll,
    text: Scroll,
    answers: Scroll,
}

impl AiPage {
    /// Brings what shows in line with the model.
    fn follow(&mut self, model: &AiView, now_ms: u64) -> Face {
        let gone = |id| model.question(id, now_ms).is_none();
        if self.shown.is_some_and(gone) {
            self.shown = None;
            self.overview = true;
        }
        match model.open(now_ms).next() {
            None => {
                self.overview = false;
                self.asked = false;
            }
            Some(first) => {
                if !self.asked && !self.overview {
                    self.shown = Some(first.id);
                    self.confirm = None;
                }
                self.asked = true;
            }
        }
        match (self.shown, self.confirm) {
            (Some(id), _) => Face::Question(id),
            (None, Some(tool)) => Face::Confirm(tool),
            (None, None) => Face::List,
        }
    }

    /// Whether controls that may have appeared under the pointer can be
    /// used already. Starts the wait when what shows changed.
    fn arm(&mut self, face: Face, now: f64) -> bool {
        if self.face != Some(face) {
            let from_question = matches!(self.face, Some(Face::Question(_)));
            if face != Face::List || from_question {
                self.armed_at = now + ARM_SECONDS;
            }
            if let Face::Question(_) = face {
                self.text = Scroll::default();
                self.answers = Scroll::default();
                self.revealed = None;
            }
            self.face = Some(face);
        }
        now >= self.armed_at
    }

    /// The wheel moves whichever list it is over.
    fn wheel(&mut self, wheel: Wheel, cx: &Context<'_>, reply: &Reply<'_>) -> bool {
        let area = reply
            .kit
            .frame()
            .scroll_area_at(wheel.at)
            .map(|area| area.id);
        let scroll = match area {
            Some(overview::LIST) => &mut self.list,
            Some(tools::LIST) => &mut self.side,
            Some(answers::TEXT) => &mut self.text,
            Some(answers::ANSWERS) => &mut self.answers,
            Some(confirm::BODY_ID) => &mut self.text,
            _ => return false,
        };
        if wheel.is_sideways() {
            return false;
        }
        wheel.scroll(scroll, cx);
        true
    }
}

impl Page for AiPage {
    fn id(&self) -> PageId {
        PageId::Ai
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        let Some(model) = cx.models.ai else {
            let loading = Status::loading(Text::AiLoading.get(cx.lang));
            return ui.status(LOADING, place.area(), loading);
        };
        let face = self.follow(model, cx.now_ms());
        let armed = self.arm(face, cx.env.now);
        if !armed {
            ui.wake_at(self.armed_at);
        }
        match face {
            Face::Question(id) => answers::draw(ui, place.area(), cx, model, self, (id, armed)),
            Face::Confirm(tool) => {
                confirm::draw(ui, place.area(), cx, model, &mut self.text, (tool, armed))
            }
            Face::List => {
                let (list, side) = place.area().split_right(SIDE_WIDTH, 2.0 * ZONE_GAP);
                hairline_between(ui, list, side);
                overview::draw(ui, list, cx, model, &mut self.list)?;
                tools::draw(ui, side, cx, model, &mut self.side, armed)
            }
        }
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let (Action::Activate(id), Some(model)) = (action, cx.models.ai) else {
            return;
        };
        let armed = cx.env.now >= self.armed_at;
        let asked = match self.face {
            Some(Face::Question(question)) => answers::act(id, question, cx, model, self, armed),
            Some(Face::Confirm(tool)) => {
                let (done, asked) = confirm::act(id, tool, model, armed);
                if done {
                    self.confirm = None;
                }
                asked
            }
            Some(Face::List) => {
                if let Some(question) = overview::opens(id, cx, model) {
                    self.shown = Some(question);
                    self.overview = false;
                    None
                } else if let Some(tool) = tools::switched(id, model, armed) {
                    match tool.state {
                        Some(LinkState::On { .. }) => Some(AiEffect::Unlink(tool.tool)),
                        _ => {
                            self.confirm = Some(tool.tool);
                            None
                        }
                    }
                } else {
                    overview::closes(id, model)
                }
            }
            None => None,
        };
        if let Some(effect) = asked {
            reply.ask(Effect::Ai(effect));
        }
    }

    fn loose(&mut self, input: Loose, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        match input {
            Loose::Wheel(wheel) => self.wheel(wheel, cx, reply),
            Loose::Key(stroke) => match (stroke.key, self.face) {
                (Key::Escape, Some(Face::Confirm(_))) => {
                    self.confirm = None;
                    true
                }
                // A long question is read with the arrows.
                (Key::Up | Key::Down, Some(Face::Question(_))) => {
                    let notch = if stroke.key == Key::Up { -1.0 } else { 1.0 };
                    self.text.wheel(notch, cx.env.now, cx.env.pace);
                    true
                }
                _ => false,
            },
            Loose::Text(_) => false,
        }
    }

    fn shown(&mut self, _: &Context<'_>) {
        *self = Self::default();
    }

    fn wants(&self, _: &Context<'_>) -> Wants {
        Wants::NONE.with(Want::AiTools)
    }
}
