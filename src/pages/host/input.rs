//! What the user does, taken to where it belongs: the small notch, the
//! page switcher, the strip of pages, or the page that drew the element.

use super::super::context::Context;
use super::super::effect::{Effect, How, Reply};
use super::super::input::{Input, Loose, Wheel};
use super::super::page::{Drag, Page, PageId};
use super::super::shared;
use super::drag::Pulled;
use super::keyboard::By;
use super::strip::Moved;
use super::wheel::Owner;
use super::{Face, Host, corner, focus, switcher};
use crate::geometry::Point;
use crate::ui::{Action, Event, Key, Role, Stroke};

impl Host {
    /// Takes in what the user did, and returns what the app has to do
    /// about it. It is resolved against what was drawn last. While the
    /// notch grows or shrinks, presses and keys mean nothing yet.
    pub fn input(&mut self, input: Input, cx: &Context<'_>) -> Vec<Effect> {
        let mut effects = Vec::new();
        match input {
            Input::Down { shift, ctrl, .. } => {
                self.how = How {
                    key: None,
                    clicks: 1,
                    shift,
                    ctrl,
                };
                self.blurred = false;
            }
            Input::Key(stroke) => {
                self.how = How {
                    key: Some(stroke.key),
                    clicks: 0,
                    shift: stroke.shift,
                    ctrl: stroke.ctrl,
                };
                self.blurred = false;
            }
            Input::Text(_) => self.blurred = false,
            Input::Blur => self.blurred = true,
            _ => {}
        }
        match self.face {
            Face::Small => {
                self.small.input(&mut self.kit, input, cx, &mut effects);
                let page = match cx.models.reminder {
                    Some(_) => Some(PageId::Calendar),
                    None => cx.models.notice.and_then(|notice| notice.page()),
                };
                if page.is_some() && effects.contains(&Effect::Open) {
                    self.open(page);
                }
            }
            Face::Open => self.open_input(input, cx, &mut effects),
            Face::Between | Face::Hidden => self.follow_pointer(input, cx),
        }
        effects
    }

    /// Shows `page`: as the user would by its tab, or, when the panel is
    /// not open, as the page it opens on.
    pub fn go_to(&mut self, page: PageId, cx: &Context<'_>) {
        if self.face == Face::Open {
            self.summon(page, By::Pointer, cx);
        } else {
            self.open(Some(page));
        }
    }

    /// Keeps the place of the pointer up to date, so the frame that
    /// comes knows what it is on.
    fn follow_pointer(&mut self, input: Input, cx: &Context<'_>) {
        let event = match input {
            Input::Move(at) => Event::Move(at),
            Input::Leave | Input::Cancel => Event::Leave,
            _ => return,
        };
        self.kit.handle(event, cx.env.now);
    }

    fn open_input(&mut self, input: Input, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        let now = cx.env.now;
        match input {
            Input::Move(at) => self.moved(at, cx, effects),
            Input::Down { at, .. } => {
                let action = self.kit.handle(Event::Down(at), now);
                self.how.clicks = self.kit.interaction().clicks();
                self.press(at);
                match action {
                    // A press beside every control may become a swipe.
                    Action::Unused => self.strip.pressed(at, now),
                    action => self.dispatch(action, cx, effects),
                }
            }
            Input::Up(at) => {
                self.grip = None;
                if self.let_go(cx, effects) {
                    self.kit.handle(Event::Move(at), now);
                } else {
                    self.event(Event::Up(at), cx, effects);
                }
            }
            Input::Leave => {
                self.let_go(cx, effects);
                self.event(Event::Leave, cx, effects);
            }
            Input::Cancel => {
                self.grip = None;
                self.let_go(cx, effects);
                self.event(Event::Blur, cx, effects);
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

    /// A press may turn out to take something along or to pull at the
    /// page, unless it is on a control that follows the pointer itself.
    fn press(&mut self, at: Point) {
        let frame = self.kit.frame();
        let held = self.kit.interaction().pressed();
        let follows = held.and_then(|id| frame.get(id)).is_some_and(|held| {
            matches!(held.role, Role::Slider | Role::TextField | Role::Viewport)
        });
        self.grip = held.filter(|_| !follows).map(|_| at);
        if follows {
            self.pull.forget();
        } else {
            self.pull.pressed(at);
        }
    }

    /// Hands a movement of the mouse to what it pulls at. Returns whether
    /// there is such a thing.
    fn pulled(&mut self, at: Point, cx: &Context<'_>, effects: &mut Vec<Effect>) -> bool {
        let now = cx.env.now;
        match self.pull.moved(at, now) {
            Pulled::Nothing => false,
            Pulled::By(by) => self.drag(Drag::Move { by }, cx, effects),
            Pulled::Begins(from) => {
                if !self.drag(Drag::Begin { from }, cx, effects) {
                    return false;
                }
                // The control under it lets go: it will not be clicked,
                // and nothing is under the pointer while it pulls.
                self.pull.hold(at, now);
                self.strip.forget_press();
                self.kit.handle(Event::Blur, now);
                self.kit.handle(Event::Leave, now);
                true
            }
        }
    }

    fn drag(&mut self, drag: Drag, cx: &Context<'_>, effects: &mut Vec<Effect>) -> bool {
        let Some(open) = self.current() else {
            return false;
        };
        self.ask(open, cx, effects, |page, reply| page.drag(drag, cx, reply))
    }

    fn moved(&mut self, at: Point, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        // What the user takes along comes first: it belongs to the element
        // under the press, and a pull to all of the page.
        if self.lift(at, cx, effects) {
            self.pull.forget();
            self.event(Event::Move(at), cx, effects);
            return;
        }
        if self.pulled(at, cx, effects) {
            return;
        }
        let swiping = self.strip.is_swiping();
        if self.strip.moved(at, cx.env.now) == Moved::Passed {
            self.event(Event::Move(at), cx, effects);
        } else if !swiping {
            // The pages go with the pointer now: nothing on them is under
            // it any more.
            self.kit.handle(Event::Leave, cx.env.now);
        }
    }

    /// The press is over. Returns whether it was a swipe or a pull.
    fn let_go(&mut self, cx: &Context<'_>, effects: &mut Vec<Effect>) -> bool {
        if let Some(velocity) = self.pull.released(cx.env.now) {
            self.drag(Drag::End { velocity }, cx, effects);
            return true;
        }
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
        let focused = self.kit.interaction().focused();
        match stroke.key {
            // The last button of the band is an end, as the last tab is.
            Key::Left | Key::Right if focused.is_some_and(corner::has) => {}
            Key::Left => self.step(-1, false, By::Keys, cx),
            Key::Right => self.step(1, false, By::Keys, cx),
            Key::Escape => effects.push(Effect::Close),
            _ => {}
        }
    }

    /// Takes what the kit made of an event to the tab, the button or the
    /// page whose element it is about.
    pub(super) fn dispatch(&mut self, action: Action, cx: &Context<'_>, effects: &mut Vec<Effect>) {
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
        if let Some(effect) = corner::effect(id, self.pinned) {
            if matches!(action, Action::Activate(_)) {
                effects.push(effect);
            }
            return;
        }
        if let Some(effect) = shared::goes(id, cx) {
            if matches!(action, Action::Activate(_)) {
                effects.push(effect);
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
    pub(super) fn ask<T: Default>(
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
        let answered = answer(page, &mut Reply::new(&mut self.kit, self.how, &mut asked));
        let mut destination = None;
        for effect in asked {
            match effect {
                Effect::GoTo(page) => destination = Some(page),
                other => effects.push(other),
            }
        }
        if let Some(page) = destination {
            self.summon(page, By::Pointer, cx);
        }
        answered
    }

    /// Goes to a page that was asked for, which may have no tab yet.
    pub(super) fn summon(&mut self, page: PageId, by: By, cx: &Context<'_>) {
        self.rearrange(|book| book.ask(page));
        self.go(page, by, cx);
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
