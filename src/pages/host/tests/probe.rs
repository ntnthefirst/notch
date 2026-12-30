//! A page for the tests of the host: two buttons, a text field, a list
//! that takes the wheel until it is at its end, and a row to pull at.

use crate::edit::{Editor, Mode};
use crate::pages::home::Home;
use crate::pages::host::Factory;
use crate::pages::scenes::bench::Bench;
use crate::pages::{Context, Drag, Effect, Loose, Page, PageId, Place, Reply, Want, Wants};
use crate::render::Result;
use crate::theme::kit::{CONTROL, SPACE};
use crate::ui::{Action, Button, Field, Id, Ui, Value};

const PROBE: Id = Id::new("probe");
pub(super) const HOME_LINK: Id = PROBE.child("home");
pub(super) const CLOSE: Id = PROBE.child("close");
pub(super) const FIELD: Id = PROBE.child("field");

/// The row to pull at ends here, in the panel.
pub(super) const ROW_BOTTOM: f32 = 100.0;

/// How many turns of the wheel the list takes before it is at its end.
const TURNS: u32 = 8;

pub(super) const SHELF: &[(PageId, Factory)] = &[
    (PageId::Home, || Box::<Home>::default()),
    (PageId::Calendar, || Box::new(Probe::new(PageId::Calendar))),
    (PageId::Notes, || Box::new(Probe::new(PageId::Notes))),
];

/// As the notes page it has the text field, as any other the buttons.
struct Probe {
    id: PageId,
    text: Editor,
    turned: u32,
}

impl Probe {
    fn new(id: PageId) -> Self {
        Self {
            id,
            text: Editor::new(Mode::SingleLine),
            turned: 0,
        }
    }

    fn has_field(&self) -> bool {
        self.id == PageId::Notes
    }
}

/// How much text the field of the probe holds.
pub(super) fn typed(bench: &Bench<'_>) -> usize {
    match bench.element(FIELD).value {
        Value::Text { len, .. } => len,
        other => panic!("{other:?}"),
    }
}

impl Page for Probe {
    fn id(&self) -> PageId {
        self.id
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, _cx: &Context<'_>) -> Result<()> {
        let (row, _) = place.area().split_top(CONTROL, SPACE);
        if self.has_field() {
            return ui.text_field(FIELD, row, &Field::new("Notitie", &self.text));
        }
        let (first, second) = row.split_left(row.width() / 2.0, SPACE);
        ui.button(HOME_LINK, first, Button::new("Naar start"))?;
        ui.button(CLOSE, second, Button::new("Sluiten"))
    }

    fn act(&mut self, action: Action, _cx: &Context<'_>, reply: &mut Reply<'_>) {
        match action {
            Action::Activate(HOME_LINK) => reply.ask(Effect::GoTo(PageId::Home)),
            Action::Activate(CLOSE) => reply.ask(Effect::Close),
            Action::Point { id: FIELD, pointed } => {
                reply.point_text(FIELD, &mut self.text, pointed);
            }
            _ => {}
        }
    }

    fn loose(&mut self, input: Loose, _cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        match input {
            Loose::Key(stroke) if self.has_field() => reply.type_key(FIELD, &mut self.text, stroke),
            Loose::Text(typing) if self.has_field() => typing.enter(&mut self.text),
            Loose::Wheel(_) if self.turned < TURNS => {
                self.turned += 1;
                true
            }
            _ => false,
        }
    }

    /// Says what it was told as a volume.
    fn drag(&mut self, drag: Drag, _cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let told = match drag {
            Drag::Begin { from } => return from.y < ROW_BOTTOM,
            Drag::Move { by } => by,
            Drag::End { velocity } => velocity,
        };
        reply.ask(Effect::SetVolume(told));
        true
    }

    fn first_focus(&self) -> Option<Id> {
        self.has_field().then_some(FIELD)
    }

    fn wants(&self, _cx: &Context<'_>) -> Wants {
        Wants::NONE.with(Want::Agenda)
    }
}
