//! A host off screen for the tests of a page: draw, click, type and see
//! what it asks the app for. It draws into memory; no window, no mouse.

use super::{World, shelf};
use crate::dev::offscreen::{Offscreen, Pixels, Target};
use crate::geometry::{Point, Rect, Size};
use crate::pages::{Context, Effect, Host, How, Input, PageId, Typing, Wants};
use crate::shelf::payload::{Feedback, Offer, Payload};
use crate::theme::color::SHELL;
use crate::theme::shell::{OPEN_HEIGHT, OPEN_WIDTH, SMALL_HEIGHT, SMALL_WIDTH};
use crate::ui::{Element, Id, Key, Needs, Stroke};

/// The open panel and the small notch in the image, both against its top
/// edge as on the screen.
pub const PANEL: Rect = Rect::new(0.0, 0.0, OPEN_WIDTH, OPEN_HEIGHT);
pub const NOTCH: Rect = Rect::new(
    (OPEN_WIDTH - SMALL_WIDTH) / 2.0,
    0.0,
    SMALL_WIDTH,
    SMALL_HEIGHT,
);

/// Longer than anything on a page takes to come to rest, in seconds.
const REST: f64 = 3.0;

pub struct Bench<'a> {
    target: Target<'a>,
    scale: f32,
    pub host: Host,
    pub world: World,
}

impl<'a> Bench<'a> {
    /// A host with every page there is, before its first frame.
    pub fn new(offscreen: &'a Offscreen, world: World) -> Self {
        Self::with_host(offscreen, world, Host::with_pages(&shelf()).unwrap(), 1.0)
    }

    pub fn with_host(offscreen: &'a Offscreen, world: World, host: Host, scale: f32) -> Self {
        let size = Size::new(OPEN_WIDTH, OPEN_HEIGHT);
        Self {
            target: offscreen.target(size, scale).unwrap(),
            scale,
            host,
            world,
        }
    }

    /// The panel, open on `page` and at rest.
    pub fn open(offscreen: &'a Offscreen, world: World, page: PageId) -> Self {
        let mut bench = Self::new(offscreen, world);
        bench.host.open(Some(page));
        bench.settle();
        bench
    }

    /// Draws one frame of the open panel.
    pub fn draw(&mut self) -> Needs {
        let (host, scale) = (&mut self.host, self.scale);
        let drawn = self.target.draw(|canvas| {
            self.world
                .lend(scale, |cx| host.draw_open(canvas, cx, PANEL))
        });
        drawn.unwrap()
    }

    /// What one more frame looks like, drawn on black as in the app: the
    /// other frames of a bench are drawn over each other.
    pub fn pixels(&mut self) -> Pixels {
        let cleared = self.target.draw(|canvas| {
            canvas.clear(SHELL);
            Ok(())
        });
        cleared.unwrap();
        self.draw();
        self.target.pixels().unwrap()
    }

    /// Draws one frame of the small notch.
    pub fn draw_small(&mut self) -> Needs {
        let (host, scale) = (&mut self.host, self.scale);
        let drawn = self.target.draw(|canvas| {
            self.world
                .lend(scale, |cx| host.draw_small(canvas, cx, NOTCH))
        });
        drawn.unwrap()
    }

    /// Lets everything that moves on the open panel come to rest.
    pub fn settle(&mut self) -> Needs {
        self.draw();
        self.world.wait(REST);
        self.draw();
        self.draw()
    }

    /// The user does something; returns what the app is asked to do.
    pub fn act(&mut self, input: Input) -> Vec<Effect> {
        let host = &mut self.host;
        self.world.lend(self.scale, |cx| host.input(input, cx))
    }

    /// A click in the middle of the element `id`, and the frame after it.
    pub fn click(&mut self, id: Id) -> Vec<Effect> {
        let at = self.element(id).rect.center();
        self.click_at(at)
    }

    pub fn click_at(&mut self, at: Point) -> Vec<Effect> {
        self.click_with(at, How::default())
    }

    /// A click with the Shift and Ctrl of `how` held.
    pub fn click_with(&mut self, at: Point, how: How) -> Vec<Effect> {
        let mut effects = self.act(Input::Move(at));
        effects.extend(self.act(Input::Down {
            at,
            shift: how.shift,
            ctrl: how.ctrl,
        }));
        effects.extend(self.act(Input::Up(at)));
        self.draw();
        effects
    }

    /// The button goes down on the element `id`, travels by `(dx, dy)` and
    /// is let go there.
    pub fn pull(&mut self, id: Id, dx: f32, dy: f32) -> Vec<Effect> {
        let at = self.element(id).visible.center();
        let end = Point::new(at.x + dx, at.y + dy);
        let mut effects = self.act(Input::Down {
            at,
            shift: false,
            ctrl: false,
        });
        effects.extend(self.act(Input::Move(end)));
        effects.extend(self.act(Input::Up(end)));
        self.draw();
        effects
    }

    /// Another program drags something over `at`, and the frame after it.
    pub fn hover(&mut self, offer: &Offer, at: Point) -> Feedback {
        let host = &mut self.host;
        let lent = |cx: &Context<'_>| host.drag_over(offer, at, cx);
        let answer = self.world.lend(self.scale, lent);
        self.draw();
        answer
    }

    /// It is dropped there.
    pub fn drop(&mut self, payload: Payload, at: Point) -> (Feedback, Vec<Effect>) {
        let host = &mut self.host;
        let lent = |cx: &Context<'_>| host.dropped(payload, at, cx);
        let answer = self.world.lend(self.scale, lent);
        self.draw();
        answer
    }

    /// A key, pressed and let go, and the frame after it.
    pub fn press(&mut self, stroke: Stroke) -> Vec<Effect> {
        let mut effects = self.act(Input::Key(stroke));
        effects.extend(self.act(Input::KeyUp(stroke.key)));
        self.draw();
        effects
    }

    pub fn key(&mut self, key: Key) -> Vec<Effect> {
        self.press(Stroke::new(key))
    }

    /// Types `text` into whatever has the keyboard.
    pub fn enter(&mut self, text: &str) -> Vec<Effect> {
        let mut effects = Vec::new();
        for typed in text.chars() {
            effects.extend(self.act(Input::Text(Typing::Char(typed))));
        }
        self.draw();
        effects
    }

    /// The element `id` of the last frame.
    pub fn element(&self, id: Id) -> Element {
        *self.host.kit().frame().get(id).unwrap()
    }

    /// Whether the last frame has the element `id`.
    pub fn has(&self, id: Id) -> bool {
        self.host.kit().frame().get(id).is_some()
    }

    /// What the element `id` is called.
    pub fn name(&self, id: Id) -> &str {
        let frame = self.host.kit().frame();
        frame.name(frame.get(id).unwrap())
    }

    /// The element that has the keyboard.
    pub fn focused(&self) -> Option<Id> {
        self.host.kit().interaction().focused()
    }

    pub fn wants(&self) -> Wants {
        self.world.lend(self.scale, |cx| self.host.wants(cx))
    }
}
