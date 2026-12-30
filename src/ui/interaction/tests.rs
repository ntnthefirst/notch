//! The rules of pointer and keyboard, on a frame made by hand.

mod keyboard;
mod pointer;

use super::*;
use crate::geometry::Rect;
use crate::ui::Value;

const SAVE: Id = Id::new("save");
const DELETE: Id = Id::new("delete");
const LOCKED: Id = Id::new("locked");
const VOLUME: Id = Id::new("volume");
const TABS: Id = Id::new("tabs");
const LIST: Id = Id::new("list");
const FIELD: Id = Id::new("field");
const HELP: Id = Id::new("help");

/// How many tabs and rows the frame has.
const MEMBERS: u64 = 3;

fn tab(index: u64) -> Id {
    TABS.item(index)
}

fn row(index: u64) -> Id {
    LIST.item(index)
}

/// A small page:
///
/// ```text
///   0        70       140            200
///   [save]   [delete] [locked]       [row 0]
///   [---- volume ----]               [row 1]
///   [tab0][tab1][tab2]               [row 2]
///   [---- field -----]  (help)
/// ```
fn page(volume: f32, tab_selected: u64) -> Frame {
    let mut frame = Frame::default();
    frame.add(SAVE, Role::Button, Rect::new(0.0, 0.0, 60.0, 28.0));
    frame.add(DELETE, Role::Button, Rect::new(70.0, 0.0, 60.0, 28.0));
    frame
        .add(LOCKED, Role::Button, Rect::new(140.0, 0.0, 40.0, 28.0))
        .disabled(true);
    // The knob is 16 wide, so its centre travels from 8 to 108.
    frame
        .add(VOLUME, Role::Slider, Rect::new(0.0, 40.0, 116.0, 20.0))
        .value(Value::Range {
            now: volume,
            min: 0.0,
            max: 100.0,
            step: 0.0,
        });
    frame.add(TABS, Role::TabList, Rect::new(0.0, 70.0, 120.0, 28.0));
    frame.open(TABS);
    for index in 0..MEMBERS {
        frame
            .add(
                tab(index),
                Role::Tab,
                Rect::new(index as f32 * 40.0, 70.0, 40.0, 28.0),
            )
            .selected(index == tab_selected);
    }
    frame.close();
    frame.add(LIST, Role::List, Rect::new(200.0, 0.0, 100.0, 90.0));
    frame.open(LIST);
    for index in 0..MEMBERS {
        frame.add(
            row(index),
            Role::ListItem,
            Rect::new(200.0, index as f32 * 30.0, 100.0, 30.0),
        );
    }
    frame.close();
    frame.add(FIELD, Role::TextField, Rect::new(0.0, 110.0, 130.0, 28.0));
    frame
        .add(HELP, Role::Button, Rect::new(140.0, 110.0, 28.0, 28.0))
        .name("Help")
        .detail("Uitleg over deze pagina");
    frame
}

fn at(id: Id, frame: &Frame) -> Point {
    frame.get(id).unwrap().rect.center()
}

/// An interaction with the page it works on, and a clock.
struct Rig {
    input: Interaction,
    frame: Frame,
    now: f64,
}

impl Rig {
    fn new() -> Self {
        Self {
            input: Interaction::default(),
            frame: page(50.0, 0),
            now: 0.0,
        }
    }

    fn send(&mut self, event: Event) -> Action {
        self.input.handle(&self.frame, event, self.now)
    }

    fn key(&mut self, key: Key) -> Action {
        self.send(Event::KeyDown(key))
    }

    fn move_to(&mut self, id: Id) -> Action {
        self.send(Event::Move(at(id, &self.frame)))
    }

    fn press(&mut self, id: Id) -> Action {
        self.send(Event::Down(at(id, &self.frame)))
    }

    fn release(&mut self, id: Id) -> Action {
        self.send(Event::Up(at(id, &self.frame)))
    }

    fn click(&mut self, id: Id) -> Action {
        self.press(id);
        self.release(id)
    }

    fn focus(&self) -> Option<Id> {
        self.input.focused()
    }
}
