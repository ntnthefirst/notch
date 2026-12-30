//! A page with one of everything, for the tests of this module and of the
//! COM side of it.

use super::{Key, Tree, View};
use crate::geometry::Rect;
use crate::reveal::Target;
use crate::strings::Lang;
use crate::ui::{Frame, Id, Role, Value};

pub const TITLE: Key = Key::of(Id::new("title"));
pub const TABS: Key = Key::of(Id::new("tabs"));
pub const NOTES: Key = Key::of(Id::new("notes"));
pub const CLIPS: Key = Key::of(Id::new("clips"));
pub const LIST: Key = Key::of(Id::new("list"));
pub const SAVE: Key = Key::of(Id::new("save"));
pub const PIN: Key = Key::of(Id::new("pin"));
pub const DELETE: Key = Key::of(Id::new("delete"));
pub const MUTE: Key = Key::of(Id::new("mute"));
pub const VOLUME: Key = Key::of(Id::new("volume"));
pub const LOADED: Key = Key::of(Id::new("loaded"));
pub const FIELD: Key = Key::of(Id::new("field"));

/// How many rows the list says it has.
pub const ROWS: usize = 12;
/// What the field holds.
pub const TYPED: &str = "Melk en brood";

pub const ORIGIN: (i32, i32) = (100, 50);
pub const SCALE: f32 = 1.5;
/// Where the panel lies in its window.
pub const PANEL: Rect = Rect::new(20.0, 0.0, 400.0, 300.0);

pub const fn row(index: u64) -> Key {
    Key::of(Id::new("list").item(index))
}

/// The text a field holds, as the page would hand it.
pub fn text(id: Id) -> Option<String> {
    (id == FIELD.id).then(|| TYPED.to_owned())
}

pub fn view(focus: Option<Id>) -> View<'static> {
    View {
        shown: Target::Open,
        lang: Lang::Nl,
        origin: ORIGIN,
        panel: PANEL,
        scale: SCALE,
        focus,
        text: &text,
    }
}

/// The tree of `frame` on an open panel without the keyboard.
pub fn open(frame: &Frame) -> Tree {
    Tree::build(frame, &view(None))
}

/// One frame of the page.
pub fn page() -> Frame {
    let mut frame = Frame::default();
    tabs_and_list(&mut frame);
    buttons(&mut frame);
    values(&mut frame);
    frame
}

fn tabs_and_list(frame: &mut Frame) {
    let title = Rect::new(30.0, 8.0, 100.0, 20.0);
    frame.add(TITLE.id, Role::Header, title).name("Vandaag");
    let tabs = Rect::new(30.0, 40.0, 200.0, 28.0);
    frame.add(TABS.id, Role::TabList, tabs).name("Weergave");
    frame.open(TABS.id);
    let (left, right) = (
        Rect::new(30.0, 40.0, 100.0, 28.0),
        Rect::new(130.0, 40.0, 100.0, 28.0),
    );
    frame
        .add(NOTES.id, Role::Tab, left)
        .name("Notities")
        .selected(true)
        .position(0, 2);
    frame
        .add(CLIPS.id, Role::Tab, right)
        .name("Klembord")
        .position(1, 2);
    frame.close();
    // Three rows are drawn; the third lies below the edge.
    let area = Rect::new(30.0, 80.0, 200.0, 80.0);
    frame.add(LIST.id, Role::ScrollArea, area).name("Afspraken");
    frame.open(LIST.id);
    frame.clip(area);
    for (index, title) in ["Tandarts", "Lunch", "Sporten"].iter().enumerate() {
        let rect = Rect::new(30.0, 80.0 + 40.0 * index as f32, 200.0, 40.0);
        frame
            .add(row(index as u64).id, Role::ListItem, rect)
            .name(title)
            .also(&["Vandaag", "14:15"])
            .selected(index == 1)
            .position(index, ROWS);
    }
    frame.unclip();
    frame.close();
}

fn buttons(frame: &mut Frame) {
    let at = |x: f32| Rect::new(x, 180.0, 60.0, 28.0);
    frame
        .add(SAVE.id, Role::Button, at(30.0))
        .name("Opslaan")
        .detail("Bewaart de notitie");
    // An icon alone, which stays in: its tooltip is all it is called.
    frame
        .add(PIN.id, Role::Button, at(100.0))
        .detail("Vastzetten")
        .value(Value::Toggle(false));
    frame
        .add(DELETE.id, Role::Button, at(170.0))
        .name("Verwijderen")
        .disabled(true);
    frame.add(Id::new("mark"), Role::Image, at(240.0));
    frame
        .add(Id::new("tip"), Role::Tooltip, at(30.0))
        .name("Bewaart de notitie");
}

fn values(frame: &mut Frame) {
    let at = |y: f32| Rect::new(250.0, y, 120.0, 28.0);
    frame
        .add(MUTE.id, Role::Switch, at(40.0))
        .name("Dempen")
        .value(Value::Toggle(true));
    frame
        .add(VOLUME.id, Role::Slider, at(80.0))
        .name("Volume")
        .value(Value::Range {
            now: 40.0,
            min: 0.0,
            max: 100.0,
            step: 5.0,
        });
    frame
        .add(LOADED.id, Role::Progress, at(120.0))
        .name("Geladen")
        .value(Value::Range {
            now: 0.25,
            min: 0.0,
            max: 1.0,
            step: 0.0,
        });
    frame
        .add(FIELD.id, Role::TextField, at(150.0))
        .name("Titel")
        .value(Value::Text {
            len: TYPED.len(),
            caret: 0,
            anchor: 0,
        });
}
