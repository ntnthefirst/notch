//! What a screen reader asks for, carried out as the user would do it.

use super::super::context::Context;
use super::super::effect::{Effect, How};
use super::super::input::Input;
use super::super::typing::Typing;
use super::{Face, Host};
use crate::accessibility::Request;
use crate::ui::{Action, Id, Key, Stroke};

impl Host {
    /// Carries out what a screen reader asked for, and returns what the
    /// app has to do about it. Scrolling to an element is left to the
    /// page, which does it when the element gets the keyboard.
    pub fn request(&mut self, request: Request, cx: &Context<'_>) -> Vec<Effect> {
        let mut effects = Vec::new();
        match request {
            Request::Act(action) => self.act(action, cx, &mut effects),
            Request::Focus(id) => self.focus_on(id),
            Request::Type { id, text } => {
                self.focus_on(id);
                let all = Stroke::new(Key::A).ctrl();
                effects.extend(self.input(Input::Key(all), cx));
                effects.extend(self.input(Input::Text(Typing::Pasted(text)), cx));
            }
            Request::Reveal(_) => {}
        }
        effects
    }

    fn focus_on(&mut self, id: Id) {
        self.blurred = false;
        self.kit.interaction_mut().set_focus(Some(id), true);
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        match self.face {
            Face::Open => {
                self.how = How::default();
                self.blurred = false;
                self.dispatch(action, cx, effects);
            }
            // The small notch only knows clicks.
            Face::Small => {
                let Action::Activate(id) = action else {
                    return;
                };
                let Some(rect) = self.kit.frame().get(id).map(|element| element.rect) else {
                    return;
                };
                let at = rect.center();
                let down = Input::Down {
                    at,
                    shift: false,
                    ctrl: false,
                };
                effects.extend(self.input(down, cx));
                effects.extend(self.input(Input::Up(at), cx));
            }
            Face::Between | Face::Hidden => {}
        }
    }
}
