//! A page of the kit with something of every kind, drawn in memory. It
//! does with a request what the window of the app will do.

use notch::accessibility::{Request, Tree, View};
use notch::dev::offscreen::Offscreen;
use notch::edit::{Editor, Mode};
use notch::geometry::{Rect, Size};
use notch::icons::Icon;
use notch::motion::Pace;
use notch::reveal::Target;
use notch::strings::Lang;
use notch::theme::kit::ROW;
use notch::ui::layout::stacked_row;
use notch::ui::{Action, Button, Env, Field, Id, Kit, Row, Scroll, Slider, Ui};

pub const SIZE: Size = Size::new(420.0, 300.0);
pub const SCALE: f32 = 1.5;
/// How many rows the list has; three of them fit.
pub const ROWS: usize = 12;

pub const VIEW: Id = Id::new("view");
pub const SAVE: Id = Id::new("save");
pub const REMOVE: Id = Id::new("remove");
pub const MUTE: Id = Id::new("mute");
pub const VOLUME: Id = Id::new("volume");
pub const TITLE: Id = Id::new("title");
pub const LIST: Id = Id::new("list");

pub struct Page {
    pub shown: Target,
    offscreen: Offscreen,
    kit: Kit,
    state: State,
}

/// What a page keeps: nothing in it is about screen readers.
struct State {
    view: usize,
    muted: bool,
    volume: f32,
    title: Editor,
    scroll: Scroll,
    picked: Option<usize>,
    can_remove: bool,
}

impl Page {
    pub fn new() -> Self {
        Self {
            shown: Target::Hidden,
            offscreen: Offscreen::new().unwrap(),
            kit: Kit::new().unwrap(),
            state: State {
                view: 0,
                muted: false,
                volume: 40.0,
                title: Editor::with_text(Mode::SingleLine, "Melk"),
                scroll: Scroll::default(),
                picked: None,
                can_remove: true,
            },
        }
    }

    pub fn draw(&mut self) {
        let (kit, state) = (&mut self.kit, &mut self.state);
        let env = Env {
            pace: Pace::Reduced,
            ..Env::dark(SCALE, 0.0)
        };
        let target = self.offscreen.target(SIZE, SCALE).unwrap();
        target
            .draw(|canvas| kit.paint(canvas, &env, |ui| state.draw(ui)))
            .unwrap();
    }

    /// The tree of the last frame, for a window at this pixel.
    pub fn tree(&self, origin: (i32, i32)) -> Tree {
        let title = |id: Id| (id == TITLE).then(|| self.state.title.text().to_owned());
        let view = View {
            shown: self.shown,
            lang: Lang::Nl,
            origin,
            panel: Rect::new(0.0, 0.0, SIZE.width, SIZE.height),
            scale: SCALE,
            focus: self.kit.interaction().focused(),
            text: &title,
        };
        Tree::build(self.kit.frame(), &view)
    }

    /// Carries out what was asked, and returns what there is to say about
    /// it.
    pub fn carry_out(&mut self, request: Request) -> Option<&'static str> {
        match request {
            Request::Act(action) => return self.state.act(action),
            Request::Focus(id) => self.kit.interaction_mut().set_focus(Some(id), true),
            Request::Type { id, text } => {
                assert_eq!(id, TITLE);
                // As if it was typed, so it can be undone.
                self.state.title.select_all();
                self.state.title.insert(&text);
            }
            Request::Reveal(id) => self.reveal(id),
        }
        None
    }

    fn reveal(&mut self, id: Id) {
        let frame = self.kit.frame();
        let (row, list) = (frame.get(id).unwrap(), frame.get(LIST).unwrap());
        let scroll = &mut self.state.scroll;
        let top = row.rect.top() - list.rect.top() + scroll.offset(0.0);
        scroll.reveal(top, top + row.rect.height(), 0.0, Pace::Reduced);
    }
}

impl State {
    /// What the page does with an action, whoever asked for it.
    fn act(&mut self, action: Action) -> Option<&'static str> {
        match action {
            Action::Activate(SAVE) => return Some("Opgeslagen"),
            Action::Activate(REMOVE) => self.can_remove = false,
            Action::Activate(MUTE) => self.muted = !self.muted,
            Action::Activate(id) => {
                if let Some(view) = (0..2).find(|&view| VIEW.item(view as u64) == id) {
                    self.view = view;
                }
                if let Some(row) = (0..ROWS).find(|&row| LIST.item(row as u64) == id) {
                    self.picked = Some(row);
                }
            }
            Action::Adjust { id, value, .. } => {
                assert_eq!(id, VOLUME);
                self.volume = value;
            }
            other => panic!("a screen reader does not ask for {other:?}"),
        }
        None
    }

    fn draw(&mut self, ui: &mut Ui<'_>) -> notch::render::Result<()> {
        let left = |row| {
            let column = Rect::new(16.0, 16.0, 180.0, 260.0);
            stacked_row(column, 32.0, 12.0, row)
        };
        ui.segmented(
            VIEW,
            left(0),
            "Weergave",
            &["Dag", "Week"],
            self.view,
            false,
        )?;
        ui.button(SAVE, left(1), Button::new("Opslaan"))?;
        ui.switch(MUTE, left(2), "Dempen", self.muted, false)?;
        let volume = Slider::new("Volume", self.volume).range(0.0, 100.0);
        ui.slider(VOLUME, left(3), volume.step(5.0))?;
        ui.text_field(TITLE, left(4), &Field::new("Titel", &self.title))?;
        if self.can_remove {
            let place = Rect::new(16.0, 240.0, 32.0, 32.0);
            ui.icon_button(REMOVE, place, Button::new("Verwijderen"), Icon::Delete)?;
        }
        let area = Rect::new(220.0, 16.0, 180.0, 3.0 * ROW);
        let (picked, length) = (self.picked, ROWS as f32 * ROW);
        ui.scroll_area(
            LIST,
            area,
            "Afspraken",
            &mut self.scroll,
            length,
            |ui, all| {
                for index in 0..ROWS {
                    let name = format!("Afspraak {}", index + 1);
                    let row = Row::new(&name).value("14:15");
                    let row = row.position(index, ROWS).selected(picked == Some(index));
                    let rect = stacked_row(all, ROW, 0.0, index);
                    ui.row(LIST.item(index as u64), rect, row)?;
                }
                Ok(())
            },
        )
    }
}
