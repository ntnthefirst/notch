//! The page and its calendars together, the way the run loop has them:
//! what the user does becomes a change, and the next frame shows it.

use super::*;
use crate::dev::offscreen::{Offscreen, Target};
use crate::geometry::{Rect, Size};
use crate::motion::Pace;
use crate::pages::calendar::handles;
use crate::pages::{Context, Effect, Host, Input, Models, PageId, Typing, Want};
use crate::theme::palette::DARK;
use crate::theme::shell::{OPEN_HEIGHT, OPEN_WIDTH};
use crate::ui::{Env, Id, Key, Stroke};

const PANEL: Rect = Rect::new(0.0, 0.0, OPEN_WIDTH, OPEN_HEIGHT);

struct Loop<'a> {
    fixture: Fixture,
    host: Host,
    target: Target<'a>,
}

impl<'a> Loop<'a> {
    fn open(offscreen: &'a Offscreen, fixture: Fixture) -> Self {
        let mut host = Host::new().unwrap();
        host.open(Some(PageId::Calendar));
        let size = Size::new(OPEN_WIDTH, OPEN_HEIGHT);
        let mut run = Self {
            fixture,
            host,
            target: offscreen.target(size, 1.0).unwrap(),
        };
        run.frame();
        run
    }

    /// Lends the calendars to `with`, for one input or one frame.
    fn lend<T>(fixture: &Fixture, with: impl FnOnce(&Context<'_>) -> T) -> T {
        let lent = fixture.calendars.lend();
        let cx = Context {
            env: Env {
                scale: 1.0,
                now: fixture.now.unix_seconds() as f64,
                pace: Pace::Reduced,
                palette: &DARK,
                caret_blink: None,
            },
            lang: Lang::Nl,
            regional: Default::default(),
            wall: wall(fixture.now),
            models: Models {
                calendar: lent.state(),
                planner: lent.planner(),
                ..Models::default()
            },
        };
        with(&cx)
    }

    /// One turn of the loop: what is ready is taken in, and a frame.
    fn frame(&mut self) {
        let wants = Self::lend(&self.fixture, |cx| self.host.wants(cx));
        self.fixture.wanted = wants.has(Want::Agenda);
        self.fixture.settle();
        let (host, fixture) = (&mut self.host, &self.fixture);
        let drawn = self
            .target
            .draw(|canvas| Self::lend(fixture, |cx| host.draw_open(canvas, cx, PANEL)));
        drawn.unwrap();
    }

    fn give(&mut self, input: Input) {
        let host = &mut self.host;
        let effects = Self::lend(&self.fixture, |cx| host.input(input, cx));
        for effect in effects {
            if let Effect::Calendar(effect) = effect {
                self.fixture.take(effect);
            }
        }
        self.frame();
    }

    fn click(&mut self, id: Id) {
        let frame = self.host.kit().frame();
        let at = frame.get(id).unwrap().rect.center();
        self.give(Input::Move(at));
        self.give(Input::Down {
            at,
            shift: false,
            ctrl: false,
        });
        self.give(Input::Up(at));
    }

    /// The names of the rows of the agenda.
    fn rows(&self) -> Vec<&str> {
        let frame = self.host.kit().frame();
        (0..)
            .map_while(|index| frame.get(handles::event_id(index)))
            .map(|row| frame.name(row))
            .collect()
    }
}

#[test]
fn a_line_becomes_an_event_that_is_deleted_and_put_back() {
    let offscreen = Offscreen::new().unwrap();
    let mut run = Loop::open(&offscreen, Fixture::new("calendars-page"));
    run.click(handles::FIELD);
    for typed in "vandaag 14u30 tandarts".chars() {
        run.give(Input::Text(Typing::Char(typed)));
    }
    assert!(run.rows().is_empty());
    run.give(Input::Key(Stroke::new(Key::Enter)));
    assert_eq!(run.rows().len(), 1);
    assert!(
        run.rows()[0].contains("tandarts"),
        "the row has another name"
    );

    run.click(handles::event_id(0));
    run.click(handles::DELETE);
    assert!(run.rows().is_empty());
    run.click(handles::UNDO);
    assert_eq!(run.rows().len(), 1);
}

#[test]
fn a_day_far_from_now_is_there_after_the_page_asked_for_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut fixture = Fixture::new("calendars-page-far");
    fixture.add("elke dag 18u30 zwemmen");
    let mut run = Loop::open(&offscreen, fixture);
    run.click(handles::UNFOLD);
    for _ in 0..30 {
        run.click(handles::LATER);
        assert_eq!(run.rows().len(), 1);
    }
}
