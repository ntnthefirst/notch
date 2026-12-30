//! Drags onto the panel and out of it.

use std::path::PathBuf;

use super::*;
use crate::pages::drops::{Carried, Hover};
use crate::pages::host::Factory;
use crate::pages::{Drag, How, Loose, Page, Place, Reply};
use crate::render::Result;
use crate::shelf::payload::{Feedback, Offer, Payload};
use crate::shelf::targets::Action as Dropped;
use crate::ui::{Action, Button, Ui, Value};

const THING: Id = Id::new("thing");

/// As the tray it takes files, as the notes it takes text. What it holds
/// can be dragged out, and a click on it says how it was made.
struct Catcher {
    id: PageId,
    over: bool,
}

const CATCHERS: &[(PageId, Factory)] = &[
    (PageId::Calendar, || {
        Box::new(Catcher::new(PageId::Calendar))
    }),
    (PageId::Tray, || Box::new(Catcher::new(PageId::Tray))),
    (PageId::Notes, || Box::new(Catcher::new(PageId::Notes))),
];

impl Catcher {
    const fn new(id: PageId) -> Self {
        Self { id, over: false }
    }

    fn file() -> Vec<PathBuf> {
        vec![PathBuf::from(r"C:\sample.txt")]
    }
}

impl Page for Catcher {
    fn id(&self) -> PageId {
        self.id
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, _cx: &Context<'_>) -> Result<()> {
        ui.button(THING, place.area(), Button::new("Ding").toggled(self.over))
    }

    fn act(&mut self, action: Action, _cx: &Context<'_>, reply: &mut Reply<'_>) {
        let how = reply.how();
        if action == Action::Activate(THING) && how != How::default() {
            reply.ask(Effect::CopyText(format!("{how:?}").into()));
        }
    }

    fn loose(&mut self, _input: Loose, _cx: &Context<'_>, _reply: &mut Reply<'_>) -> bool {
        false
    }

    fn hovered(&mut self, hover: Hover<'_>, _cx: &Context<'_>) -> Feedback {
        let answer = match (self.id, hover) {
            (
                PageId::Tray,
                Hover::Over {
                    offer: Offer::Files(_),
                    ..
                },
            ) => Feedback::Link,
            (
                PageId::Notes,
                Hover::Over {
                    offer: Offer::Text, ..
                },
            ) => Feedback::Copy,
            _ => Feedback::None,
        };
        self.over = answer != Feedback::None;
        answer
    }

    fn dropped(
        &mut self,
        payload: Payload,
        _at: Point,
        _cx: &Context<'_>,
        reply: &mut Reply<'_>,
    ) -> Feedback {
        match payload {
            Payload::Files(files) => reply.ask(Effect::Take(Dropped::Keep(files))),
            Payload::Text(text) => reply.ask(Effect::Take(Dropped::Note(text))),
        }
        Feedback::Link
    }

    /// All of it can be pulled at but the calendar, and says so as a
    /// volume.
    fn drag(&mut self, drag: Drag, _cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        if let Drag::Move { by } = drag {
            reply.ask(Effect::SetVolume(by));
        }
        self.id != PageId::Calendar
    }

    fn lifted(&mut self, id: Id, _cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        if id != THING || self.id != PageId::Tray {
            return false;
        }
        reply.ask(Effect::Carry(Carried {
            files: Self::file(),
            picture: None,
        }));
        true
    }
}

fn catching(offscreen: &Offscreen, page: PageId) -> Bench<'_> {
    let host = Host::with_pages(CATCHERS).unwrap();
    let mut bench = Bench::with_host(offscreen, World::quiet(Lang::Nl), host, 1.0);
    bench.host.open(Some(page));
    bench.settle();
    bench
}

fn left(bench: &mut Bench<'_>) {
    let host = &mut bench.host;
    bench.world.lend(1.0, |cx| host.drag_left(cx));
    bench.draw();
}

#[test]
fn a_drag_goes_to_the_page_that_takes_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = catching(&offscreen, PageId::Calendar);
    let at = PANEL.center();
    let files = Offer::Files(Catcher::file());
    assert_eq!(bench.host.page_for(&files), Some(PageId::Tray));
    assert_eq!(bench.hover(&files, at), Feedback::Link);
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Tray));
    assert_eq!(bench.element(THING).value, Value::Toggle(true));
    // The tray has no use for text.
    assert_eq!(bench.hover(&Offer::Text, at), Feedback::Copy);
    assert_eq!(bench.host.current(), Some(PageId::Notes));
    bench.settle();
    assert_eq!(bench.element(THING).value, Value::Toggle(true));
    left(&mut bench);
    assert_eq!(bench.element(THING).value, Value::Toggle(false));
}

#[test]
fn a_drag_that_brings_the_panel_out_opens_it_on_that_page() {
    let offscreen = Offscreen::new().unwrap();
    let host = Host::with_pages(CATCHERS).unwrap();
    let mut bench = Bench::with_host(&offscreen, World::quiet(Lang::Nl), host, 1.0);
    bench.draw_small();
    let files = Offer::Files(Catcher::file());
    let host = &mut bench.host;
    let answer = bench
        .world
        .lend(1.0, |cx| host.drag_over(&files, NOTCH.center(), cx));
    assert_eq!(answer, Feedback::Link);
    assert_eq!(bench.host.current(), Some(PageId::Tray));
    bench.host.set_pages(&only(&[PageId::Calendar]));
    assert_eq!(bench.host.page_for(&files), None);
    assert_eq!(bench.hover(&files, PANEL.center()), Feedback::None);
}

#[test]
fn a_drop_is_an_effect_and_ends_the_drag() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = catching(&offscreen, PageId::Tray);
    let files = Catcher::file();
    let at = PANEL.center();
    bench.hover(&Offer::Files(files.clone()), at);
    let (answer, effects) = bench.drop(Payload::Files(files.clone()), at);
    assert_eq!(answer, Feedback::Link);
    assert_eq!(effects, [Effect::Take(Dropped::Keep(files))]);
    assert_eq!(bench.element(THING).value, Value::Toggle(false));
}

#[test]
fn a_press_that_travels_carries_and_is_no_click() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = catching(&offscreen, PageId::Tray);
    let carried = Carried {
        files: Catcher::file(),
        picture: None,
    };
    let effects = bench.pull(THING, 30.0, 0.0);
    assert_eq!(effects, [Effect::Carry(carried)]);
    assert_eq!(bench.host.kit().interaction().pressed(), None);
    // A hand that trembles still clicks.
    assert!(matches!(
        bench.pull(THING, 1.0, 1.0)[..],
        [Effect::CopyText(_)]
    ));
    // A page that lets nothing out has a press as before: on the way it
    // may leave the button, and come back.
    let mut bench = catching(&offscreen, PageId::Calendar);
    assert_eq!(bench.pull(THING, 30.0, 0.0).len(), 1);
}

#[test]
fn what_is_taken_along_is_not_pulled_at_as_well() {
    let offscreen = Offscreen::new().unwrap();
    let steps = |bench: &mut Bench<'_>| {
        let from = bench.element(THING).rect.center();
        bench.act(Input::Move(from));
        let mut effects = bench.act(Input::Down {
            at: from,
            shift: false,
            ctrl: false,
        });
        for x in [3.0, 6.0, 9.0, 20.0, 40.0] {
            let at = Point::new(from.x + x, from.y);
            effects.extend(bench.act(Input::Move(at)));
            effects.extend(bench.act(Input::Move(at)));
        }
        effects.extend(bench.act(Input::Up(Point::new(from.x + 40.0, from.y))));
        effects
    };
    let mut bench = catching(&offscreen, PageId::Tray);
    assert!(matches!(steps(&mut bench)[..], [Effect::Carry(_)]));
    // What cannot be taken along leaves the press to the page.
    let mut bench = catching(&offscreen, PageId::Notes);
    let pulled = steps(&mut bench);
    assert!(pulled.len() > 1);
    let is_pull = |effect: &Effect| matches!(effect, Effect::SetVolume(_));
    assert!(pulled.iter().all(is_pull), "{pulled:?}");
}

#[test]
fn a_page_hears_how_an_element_was_used() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = catching(&offscreen, PageId::Calendar);
    let at = PANEL.center();
    let said = |effects: Vec<Effect>| match &effects[..] {
        [Effect::CopyText(text)] => text.as_str().to_owned(),
        other => panic!("{other:?}"),
    };
    let how = |key, clicks, shift, ctrl| {
        let how = How {
            key,
            clicks,
            shift,
            ctrl,
        };
        format!("{how:?}")
    };
    let held = How {
        ctrl: true,
        ..How::default()
    };
    assert_eq!(said(bench.click_with(at, held)), how(None, 1, false, true));
    assert_eq!(said(bench.click_at(at)), how(None, 2, false, false));
    let space = Stroke::new(Key::Space).shift();
    let expected = how(Some(Key::Space), 0, true, false);
    assert_eq!(said(bench.press(space)), expected);
    let expected = how(Some(Key::Enter), 0, false, false);
    assert_eq!(said(bench.key(Key::Enter)), expected);
}
