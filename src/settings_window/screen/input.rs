//! What the user does with the window, and what that asks of the app.

use super::{CONTENT, SIDE, Screen};
use crate::accessibility::Request;
use crate::hotkeys::Action as Hotkey;
use crate::pages::input::{Input, Wheel};
use crate::pages::typing::Typing;
use crate::settings::shortcut::{Key as ShortcutKey, Modifiers, Shortcut};
use crate::strings::Text;
use crate::theme::media::WHEEL_NOTCH;
use crate::ui::{Action, Event, Id, Phase, Pointed, Stroke, Typed};

use super::super::effect::SettingsEffect;
use super::super::fields::{self, LINK};
use super::super::first_run;
use super::super::model::Model;
use super::super::sections::{self, Act, Section};
use super::super::title_bar;
use crate::motion::Pace;

impl Screen {
    /// Takes in something the user did. `now` is the time the frames are
    /// drawn by.
    pub fn input(
        &mut self,
        input: Input,
        now: f64,
        pace: Pace,
        model: &Model,
    ) -> Vec<SettingsEffect> {
        let mut out = Vec::new();
        match input {
            Input::Move(at) => self.event(Event::Move(at), now, false, model, &mut out),
            Input::Down { at, shift, .. } => {
                self.event(Event::Down(at), now, shift, model, &mut out)
            }
            Input::Up(at) => self.event(Event::Up(at), now, false, model, &mut out),
            Input::Leave => self.event(Event::Leave, now, false, model, &mut out),
            Input::Cancel => {
                self.event(Event::Blur, now, false, model, &mut out);
                self.event(Event::Leave, now, false, model, &mut out);
            }
            Input::MiddleClick(_) => {}
            Input::Wheel(wheel) => self.wheel(wheel, now, pace),
            Input::Key(stroke) => self.key(stroke, now, pace, model, &mut out),
            Input::KeyUp(key) => self.event(Event::KeyUp(key), now, false, model, &mut out),
            Input::Text(typing) => self.text(&typing),
            Input::Blur => {
                self.state.record(None);
                self.event(Event::Blur, now, false, model, &mut out);
            }
        }
        out
    }

    /// What a screen reader asked for.
    pub fn request(
        &mut self,
        request: Request,
        model: &Model,
        pace: Pace,
        now: f64,
    ) -> Vec<SettingsEffect> {
        let mut out = Vec::new();
        match request {
            Request::Act(action) => self.act(action, false, model, &mut out),
            Request::Focus(id) => {
                self.kit.interaction_mut().set_focus(Some(id), true);
                self.scroll_to(id, now, pace);
            }
            Request::Type { id, text } => {
                if let Some(editor) = self.state.fields.get_mut(id) {
                    *editor = fields::filled(&text);
                    self.state.bad_link = false;
                }
            }
            Request::Reveal(id) => self.scroll_to(id, now, pace),
        }
        out
    }

    /// The keys pressed while a shortcut waits for them.
    pub fn record_key(
        &mut self,
        virtual_key: u16,
        modifiers: Modifiers,
        model: &Model,
    ) -> Vec<SettingsEffect> {
        const ESCAPE: u16 = 0x1B;
        let Some(action) = self.state.recording else {
            return Vec::new();
        };
        if virtual_key == ESCAPE {
            self.state.record(None);
            return Vec::new();
        }
        // Ctrl, Alt and the like by themselves are not a key yet.
        let Some(key) = ShortcutKey::from_virtual_key(virtual_key) else {
            return Vec::new();
        };
        let lang = model.lang();
        let shortcuts = &model.settings.shortcuts;
        match Shortcut::new(modifiers, key) {
            Err(error) => self.state.refused = Some(error.sentence(lang).to_owned()),
            Ok(chosen) => {
                let taken = Hotkey::ALL
                    .into_iter()
                    .any(|other| other != action && other.shortcut(shortcuts) == Some(chosen));
                if taken {
                    self.state.refused = Some(Text::ShortcutDuplicate.get(lang).to_owned());
                } else {
                    self.state.record(None);
                    return vec![SettingsEffect::Shortcut(action, Some(chosen))];
                }
            }
        }
        Vec::new()
    }

    /// The window is closing. A first run that is closed counts as seen.
    pub fn closing(&mut self, model: &Model) -> Vec<SettingsEffect> {
        let mut out = Vec::new();
        self.state.record(None);
        self.state.close_account();
        if self.state.first_run.take().is_some() {
            let mut act = Act {
                model,
                state: &mut self.state,
                out: &mut out,
            };
            act.change(|s| s.general.first_run_done = true);
        }
        out
    }

    fn event(
        &mut self,
        event: Event,
        now: f64,
        shift: bool,
        model: &Model,
        out: &mut Vec<SettingsEffect>,
    ) {
        let action = self.kit.handle(event, now);
        self.act(action, shift, model, out);
    }

    fn act(&mut self, action: Action, shift: bool, model: &Model, out: &mut Vec<SettingsEffect>) {
        match action {
            Action::Activate(id) => self.activate(id, model, out),
            Action::Point { id, pointed } => self.point(id, pointed, shift, model, out),
            Action::None | Action::Unused | Action::Adjust { .. } => {}
        }
    }

    fn activate(&mut self, id: Id, model: &Model, out: &mut Vec<SettingsEffect>) {
        if let Some(effect) = title_bar::pressed(id) {
            out.push(effect);
            return;
        }
        let chosen = (0..Section::ALL.len()).find(|&n| SIDE.item(n as u64) == id);
        if let Some(n) = chosen {
            self.state.go(Section::ALL[n]);
            return;
        }
        self.state.notice = None;
        let section = self.state.section;
        let mut act = Act {
            model,
            state: &mut self.state,
            out,
        };
        if act.state.first_run.is_some() {
            first_run::activate(id, &mut act);
        } else {
            sections::activate(section, id, &mut act);
        }
    }

    /// The mouse on a text field or on the handle of a page.
    fn point(
        &mut self,
        id: Id,
        pointed: Pointed,
        shift: bool,
        model: &Model,
        out: &mut Vec<SettingsEffect>,
    ) {
        if let Some(editor) = self.state.fields.get_mut(id) {
            self.kit.point_text(id, editor, pointed, shift);
            return;
        }
        if pointed.phase == Phase::Down {
            return;
        }
        let frame = self.kit.frame();
        let middles: Vec<(Id, f32)> = sections::handles(&model.settings.pages)
            .into_iter()
            .filter_map(|id| frame.get(id).map(|e| (id, e.rect.center().y)))
            .collect();
        let mut act = Act {
            model,
            state: &mut self.state,
            out,
        };
        sections::dragged(id, pointed.at.y, &middles, &mut act);
    }

    fn wheel(&mut self, wheel: Wheel, now: f64, pace: Pace) {
        let notches = -wheel.dy as f32 / WHEEL_NOTCH as f32;
        let scroll = if wheel.at.x < self.split {
            &mut self.state.side
        } else {
            &mut self.state.scroll
        };
        scroll.wheel(notches, now, pace);
    }

    fn key(
        &mut self,
        stroke: Stroke,
        now: f64,
        pace: Pace,
        model: &Model,
        out: &mut Vec<SettingsEffect>,
    ) {
        use crate::ui::Key;
        let focused = self.kit.interaction().focused();
        if let Some(id) = focused
            && let Some(editor) = self.state.fields.get_mut(id)
            && !matches!(stroke.key, Key::Tab | Key::BackTab)
        {
            match self.kit.type_key(id, editor, stroke) {
                Typed::Used => {
                    self.state.bad_link = false;
                    self.state.bad_account = None;
                }
                Typed::Copy => copy(id, editor.copy().map(str::to_owned), out),
                Typed::Cut => copy(id, editor.cut(), out),
                Typed::Paste => out.push(SettingsEffect::Paste),
                Typed::Unused if stroke.key == Key::Enter => {
                    let section = self.state.section;
                    let mut act = Act {
                        model,
                        state: &mut self.state,
                        out,
                    };
                    sections::entered(section, id, &mut act);
                }
                Typed::Unused if stroke.key == Key::Escape => self.escape(model, out),
                Typed::Unused => {}
            }
            return;
        }
        let action = self.kit.handle(Event::KeyDown(stroke.key), now);
        if matches!(stroke.key, Key::Tab | Key::BackTab) {
            self.reveal(now, pace);
        }
        if action != Action::Unused {
            self.act(action, stroke.shift, model, out);
            return;
        }
        match stroke.key {
            Key::Escape => self.escape(model, out),
            Key::Up => self.state.scroll.wheel(-1.0, now, pace),
            Key::Down => self.state.scroll.wheel(1.0, now, pace),
            _ => {}
        }
    }

    /// Escape takes back the last thing begun, and closes the window when
    /// there is none.
    fn escape(&mut self, model: &Model, out: &mut Vec<SettingsEffect>) {
        if self.state.pending.take().is_some() || self.state.editing.take().is_some() {
            return;
        }
        if self.state.account.is_some() {
            let mut act = Act {
                model,
                state: &mut self.state,
                out,
            };
            sections::leave_account(&mut act);
            return;
        }
        out.extend(self.closing(model));
        out.push(SettingsEffect::Close);
    }

    /// Scrolls to what the keyboard moved to.
    fn reveal(&mut self, now: f64, pace: Pace) {
        let Some(id) = self.kit.interaction().focused() else {
            return;
        };
        self.scroll_to(id, now, pace);
    }

    /// Brings an element of the content into view.
    pub fn scroll_to(&mut self, id: Id, now: f64, pace: Pace) {
        let frame = self.kit.frame();
        let Some(element) = frame.get(id) else {
            return;
        };
        if element.parent.is_none() || element.rect.left() < self.view.left() - 1.0 {
            return;
        }
        let offset = frame.get(CONTENT).map(|_| self.state.scroll.offset(now));
        let Some(offset) = offset else {
            return;
        };
        let top = element.rect.top() - self.view.top() + offset;
        self.state
            .scroll
            .reveal(top, top + element.rect.height(), now, pace);
    }

    fn text(&mut self, typing: &Typing) {
        let Some(id) = self.kit.interaction().focused() else {
            return;
        };
        if let Some(editor) = self.state.fields.get_mut(id)
            && typing.enter(editor)
        {
            self.state.bad_link &= id != LINK;
            self.state.mail.problem = None;
            self.state.bad_account = None;
        }
    }
}

/// A secret goes into its field and not out of it.
fn copy(field: Id, text: Option<String>, out: &mut Vec<SettingsEffect>) {
    if fields::is_secret(field) {
        return;
    }
    if let Some(text) = text {
        out.push(SettingsEffect::Copy(text.into()));
    }
}
