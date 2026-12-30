//! What the user does, taken to where it belongs: the small notch, the
//! page switcher, the strip of pages, or the page that drew the element.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::input::{Input, Loose, Wheel};
use super::super::page::{Page, PageId};
use super::keyboard::By;
use super::strip::Moved;
use super::wheel::Owner;
use super::{Face, Host, focus, switcher};
use crate::geometry::Point;
use crate::ui::{Action, Event, Key, Stroke};

impl Host {
    /// Takes in what the user did, and returns what the app has to do
    /// about it. It is resolved against what was drawn last. While the
    /// notch grows or shrinks, presses and keys mean nothing yet.
    pub fn input(&mut self, input: Input, cx: &Context<'_>) -> Vec<Effect> {
        let mut effects = Vec::new();
        match input {
            Input::Down { shift, .. } => {
                self.shift = shift;
                self.blurred = false;
            }
            Input::Key(_) | Input::Text(_) => self.blurred = false,
            Input::Blur => self.blurred = true,
            _ => {}
        }
        match self.face {
            Face::Small => self.small.input(&mut self.kit, input, cx, &mut effects),
            Face::Open => self.open_input(input, cx, &mut effects),
            Face::Between | Face::Hidden => self.follow_pointer(input, cx),
        }
        effects
    }

    /// Shows `page`, as the user would by its tab.
    pub fn go_to(&mut self, page: PageId, cx: &Context<'_>) {
        self.go(page, By::Pointer, cx);
    }

    /// Keeps the place of the pointer up to date, so the frame that
    /// comes knows what it is on.
    fn follow_pointer(&mut self, input: Input, cx: &Context<'_>) {
        let event = match input {
            Input::Move(at) => Event::Move(at),
            Input::Leave => Event::Leave,
            _ => return,
        };
        self.kit.handle(event, cx.env.now);
    }

    fn open_input(&mut self, input: Input, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        let now = cx.env.now;
        match input {
            Input::Move(at) => self.moved(at, cx, effects),
            Input::Down { at, .. } => match self.kit.handle(Event::Down(at), now) {
                // A press beside every control may become a swipe.
                Action::Unused => self.strip.pressed(at, now),
                action => self.dispatch(action, cx, effects),
            },
            Input::Up(at) => {
                if self.let_go(cx) {
                    self.kit.handle(Event::Move(at), now);
                } else {
                    self.event(Event::Up(at), cx, effects);
                }
            }
            Input::Leave => {
                self.let_go(cx);
                self.event(Event::Leave, cx, effects);
            }
            Input::Wheel(wheel) => self.wheel(wheel, cx, effects),
            Input::Key(stroke) => self.key(stroke, cx, effects),
            Input::KeyUp(key) => self.event(Event::KeyUp(key), cx, effects),
            Input::Text(typing) => {
                self.loose(Loose::Text(typing), cx, effects);
            }
            Input::Blur => self.event(Event::Blur, cx, effects),
            Input::MiddleClick(_) => {}
        }
    }

    /// Hands an event to the kit, and what it makes of it to its owner.
    fn event(&mut self, event: Event, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        let action = self.kit.handle(event, cx.env.now);
        self.dispatch(action, cx, effects);
    }

    fn moved(&mut self, at: Point, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        let swiping = self.strip.is_swiping();
        if self.strip.moved(at, cx.env.now) == Moved::Passed {
            self.event(Event::Move(at), cx, effects);
        } else if !swiping {
            // The pages go with the pointer now: nothing on them is under
            // it any more.
            self.kit.handle(Event::Leave, cx.env.now);
        }
    }

    /// The press on the strip is over. Returns whether it was a swipe.
    fn let_go(&mut self, cx: &Context<'_>) -> bool {
        let from = self.current();
        let swiped = self.strip.released(cx.env.now, cx.env.pace);
        if swiped {
            self.turned(from, By::Pointer);
        }
        swiped
    }

    /// The wheel is for the page first. A sideways movement the page has
    /// no use for turns the page.
    fn wheel(&mut self, wheel: Wheel, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        let now_ms = cx.now_ms();
        let owner = self.swipe.owner(now_ms);
        if owner != Some(Owner::Strip) && self.loose(Loose::Wheel(wheel), cx, effects) {
            self.swipe.hold(Owner::Page, now_ms);
            return;
        }
        if owner == Some(Owner::Page) || !wheel.is_sideways() {
            // It keeps the owner it has for as long as it goes on.
            if let Some(owner) = owner {
                self.swipe.hold(owner, now_ms);
            }
            return;
        }
        self.swipe.hold(Owner::Strip, now_ms);
        let from = self.current();
        if self
            .strip
            .scrolled(wheel.dx, cx.env.now, now_ms, cx.env.pace)
        {
            self.turned(from, By::Pointer);
        }
    }

    /// A key: Ctrl+Tab turns the page from anywhere, then the kit has it
    /// for the control that has the keyboard, then the page, and what
    /// nobody used turns the page with the arrows or closes the panel.
    fn key(&mut self, stroke: Stroke, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        if stroke.ctrl && matches!(stroke.key, Key::Tab | Key::BackTab) {
            let back = stroke.shift || stroke.key == Key::BackTab;
            self.step(if back { -1 } else { 1 }, true, By::Keys, cx);
            return;
        }
        let action = self.kit.handle(Event::KeyDown(stroke.key), cx.env.now);
        if action != Action::Unused {
            self.dispatch(action, cx, effects);
            return;
        }
        if self.loose(Loose::Key(stroke), cx, effects) {
            return;
        }
        match stroke.key {
            Key::Left => self.step(-1, false, By::Keys, cx),
            Key::Right => self.step(1, false, By::Keys, cx),
            Key::Escape => effects.push(Effect::Close),
            _ => {}
        }
    }

    /// Takes what the kit made of an event to the tab or the page whose
    /// element it is about.
    fn dispatch(&mut self, action: Action, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        let id = match action {
            Action::Activate(id) | Action::Adjust { id, .. } | Action::Point { id, .. } => id,
            Action::None | Action::Unused => return,
        };
        if let Some(page) = switcher::page_of(id, self.book.order()) {
            if matches!(action, Action::Activate(_)) {
                self.go(page, By::Pointer, cx);
            }
            return;
        }
        let owner = focus::owner(self.kit.frame(), id, self.book.on_screen());
        if let Some(owner) = owner {
            self.ask(owner, cx, effects, |page, reply| {
                page.act(action, cx, reply)
            });
        }
    }

    /// Hands the page that is open something no element took. Returns
    /// whether the page used it.
    fn loose(&mut self, input: Loose, cx: &Context<'_>, effects: &mut Vec<Effect>) -> bool {
        let Some(open) = self.current() else {
            return false;
        };
        self.ask(open, cx, effects, |page, reply| {
            page.loose(input, cx, reply)
        })
    }

    /// Lets the page `id` answer. Going to another page is the host's to
    /// do; the rest of what it asks for goes to the app.
    fn ask<T: Default>(
        &mut self,
        id: PageId,
        cx: &Context<'_>,
        effects: &mut Vec<Effect>,
        answer: impl FnOnce(&mut dyn Page, &mut Reply<'_>) -> T,
    ) -> T {
        let Some(page) = self.book.page(id) else {
            return T::default();
        };
        let mut asked = Vec::new();
        let answered = answer(page, &mut Reply::new(&mut self.kit, self.shift, &mut asked));
        let mut destination = None;
        for effect in asked {
            match effect {
                Effect::GoTo(page) => destination = Some(page),
                other => effects.push(other),
            }
        }
        if let Some(page) = destination {
            self.go(page, By::Pointer, cx);
        }
        answered
    }

    pub(super) fn go(&mut self, page: PageId, by: By, cx: &Context<'_>) {
        let Some(index) = self.book.index_of(page) else {
            return;
        };
        let from = self.current();
        if self.strip.go_to(index, cx.env.now, cx.env.pace) {
            self.turned(from, by);
        }
    }

    pub(super) fn step(&mut self, by: isize, around: bool, how: By, cx: &Context<'_>) {
        let from = self.current();
        if self.strip.step(by, around, cx.env.now, cx.env.pace) {
            self.turned(from, how);
        }
    }
}
