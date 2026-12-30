//! A list in a scroll area, text fields, progress, rolling numbers, a
//! tooltip, pictures, and the three states of a zone without content.

use std::cell::RefCell;

use super::pictures::{self, Pictures};
use super::{Sheet, show_acting, stage};
use crate::dev::scenes::Variant;
use crate::edit::{Editor, Mode};
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::motion::Pace;
use crate::render::text::TextAlign;
use crate::render::{Canvas, Result};
use crate::theme::gallery::{COLUMN, HEAD, LIST, NOTE, PAD, PICTURES, SETTLED, STATE, UNDER_WAY};
use crate::theme::kit::{
    CONTROL, HEADER, ICON_BUTTON, RING, RING_LARGE, RING_SMALL, ROW, ROW_TALL, SLIDER, SPACE_WIDE,
    SPACE_ZONE,
};
use crate::theme::typography::{CAPTION, DISPLAY, HEADLINE};
use crate::ui::layout::{Align, Track, column, equal_columns, place, row, stacked_row};
use crate::ui::{
    Button, Field, Id, Interaction, Key, Kit, Label, Pointing, Rolling, Row, SWITCH, Scroll,
    Status, Stroke, Tone, Ui,
};

const COLUMNS: usize = 3;

pub(super) const SIZE: Size = stage(
    COLUMNS as f32 * COLUMN + (COLUMNS - 1) as f32 * PAD,
    HEAD + HEADER + LIST + PAD + HEAD + PICTURES + PAD + STATE,
);

const LIST_ID: Id = Id::new("list");
const FIELDS: Id = Id::new("fields");
const HELP: Id = Id::new("help");

/// The rows of the list: title, second line, value. A row with a second
/// line is tall.
const EVENTS: [(&str, &str, &str); 6] = [
    ("Standup", "", "09:30"),
    ("Lunch met Sanne", "", "12:00"),
    ("Tandarts", "Controle", "14:15"),
    ("Sporten", "", "18:00"),
    ("Verjaardag Mila", "Hele dag", ""),
    ("Vergaderruimte", "Niet beschikbaar", "15:00"),
];
/// Rows that start with an icon and end in a switch, and whether it is
/// on.
const SETTINGS: [(&str, Icon, bool); 4] = [
    ("Meldingen", Icon::Bell, true),
    ("Weeknummers", Icon::Calendar, false),
    ("Geluid bij een afspraak", Icon::VolumeHigh, true),
    ("Niet storen", Icon::Moon, false),
];
const SETTINGS_HEADER: &str = "Instellingen";
const SELECTED: usize = 4;
const UNAVAILABLE: usize = 5;

/// The fields of one line: the name of each and what is in it.
const TITLES: [(&str, &str); 6] = [
    ("Zoeken", ""),
    ("Titel", "Boodschappen"),
    ("Titel", "Melk, brood"),
    ("Titel", "Melk, brood, kaas"),
    ("Titel", "Tokio "),
    ("Titel", "Alleen lezen"),
];
const SEARCH: usize = 0;
const SELECTING: usize = 3;
const COMPOSING: usize = 4;
const READ_ONLY: usize = 5;
/// What an input method is still composing in the field for it.
const COMPOSED: &str = "\u{306b}\u{307b}\u{3093}";
/// A note that wraps, and one with line breaks of its own.
const NOTE_TEXT: &str =
    "Bel de loodgieter over de kraan in de keuken en vraag wanneer hij kan komen.";
const LINES_TEXT: &str = "Melk\nBrood van de bakker\nKaas";
const NOTE_FIELD: u64 = TITLES.len() as u64;
const LINES_FIELD: u64 = NOTE_FIELD + 1;

/// What moves on this sheet, kept from the first frame to the second.
struct Moving {
    scroll: Scroll,
    count: Rolling,
    titles: [Editor; TITLES.len()],
    note: Editor,
    lines: Editor,
    pictures: Pictures,
}

impl Moving {
    fn new() -> Self {
        let mut titles = TITLES.map(|(_, text)| Editor::with_text(Mode::SingleLine, text));
        titles[COMPOSING].set_composition(COMPOSED, None);
        let mut lines = Editor::with_text(Mode::MultiLine, LINES_TEXT);
        lines.set_caret(0, false);
        let mut moving = Self {
            scroll: Scroll::default(),
            count: Rolling::new("1.279"),
            titles,
            note: Editor::with_text(Mode::MultiLine, NOTE_TEXT),
            lines,
            pictures: Pictures::new(),
        };
        // The list is on its way when the first frame is drawn, so its
        // bar shows.
        moving
            .scroll
            .set_extent(list_length(), LIST, -UNDER_WAY, Pace::Full);
        moving.scroll.wheel(0.25, -UNDER_WAY, Pace::Full);
        moving
    }

    /// What happens between the two frames: the number changes, and the
    /// fields get keys through the kit, which knows from the first frame
    /// where their lines are.
    fn act(&mut self, kit: &mut Kit) {
        self.count.set("1.284", SETTLED - UNDER_WAY, Pace::Full);
        // The last word, selected as Ctrl+Shift+Left does.
        let word = Stroke::new(Key::Left).ctrl().shift();
        kit.type_key(
            FIELDS.item(SELECTING as u64),
            &mut self.titles[SELECTING],
            word,
        );
        // One line up in text that wraps.
        let up = Stroke::new(Key::Up);
        kit.type_key(FIELDS.item(NOTE_FIELD), &mut self.note, up);
        // The first two lines, selected with Shift and the arrow down.
        let down = Stroke::new(Key::Down).shift();
        for _ in 0..2 {
            kit.type_key(FIELDS.item(LINES_FIELD), &mut self.lines, down);
        }
    }
}

pub(super) fn draw(canvas: &Canvas<'_>, variant: &Variant, sheet: &Sheet) -> Result<Kit> {
    let moving = RefCell::new(Moving::new());
    show_acting(
        canvas,
        variant,
        sheet,
        pose,
        |kit| moving.borrow_mut().act(kit),
        |ui, area| page(ui, area, &mut moving.borrow_mut()),
    )
}

fn pose(input: &mut Interaction) {
    let rest = Pointing::default();
    let hover = Pointing {
        hovered: true,
        ..rest
    };
    let focus = Pointing {
        focused: true,
        ring: true,
        ..rest
    };
    input.pose(LIST_ID.item(1), hover);
    input.pose(
        LIST_ID.item(2),
        Pointing {
            pressed: true,
            ..hover
        },
    );
    input.pose(LIST_ID.item(3), focus);
    for field in [
        2,
        SELECTING as u64,
        COMPOSING as u64,
        NOTE_FIELD,
        LINES_FIELD,
    ] {
        input.pose(FIELDS.item(field), focus);
    }
    // The real keyboard focus, so the tooltip of this button shows.
    input.set_focus(Some(HELP), true);
}

fn page(ui: &mut Ui<'_>, area: Rect, moving: &mut Moving) -> Result<()> {
    let [top, strip, states] = column(
        area,
        PAD,
        [
            Track::Flex(1.0),
            Track::Fixed(HEAD + PICTURES),
            Track::Fixed(STATE),
        ],
    );
    let columns: [Rect; COLUMNS] = row(top, PAD, [Track::Flex(1.0); COLUMNS]);
    let names = ["Lijst", "Tekstvelden", "Voortgang en getallen"];
    let mut bodies = [Rect::EMPTY; COLUMNS];
    for (index, name) in names.into_iter().enumerate() {
        let (head, body) = columns[index].split_top(HEAD, 0.0);
        ui.label(head, Label::new(name).style(CAPTION).tone(Tone::Tertiary))?;
        bodies[index] = body;
    }
    list(ui, bodies[0], &mut moving.scroll)?;
    fields(ui, bodies[1], moving)?;
    progress(ui, bodies[2], &moving.count)?;
    let (head, body) = strip.split_top(HEAD, 0.0);
    ui.label(
        head,
        Label::new("Beelden").style(CAPTION).tone(Tone::Tertiary),
    )?;
    pictures::draw(ui, body, &moving.pictures)?;
    zone_states(ui, states)
}

fn row_height(index: usize) -> f32 {
    if EVENTS[index].1.is_empty() {
        ROW
    } else {
        ROW_TALL
    }
}

fn list_length() -> f32 {
    (0..EVENTS.len()).map(row_height).sum::<f32>() + HEADER + SETTINGS.len() as f32 * ROW
}

fn list(ui: &mut Ui<'_>, area: Rect, scroll: &mut Scroll) -> Result<()> {
    let (header, view) = area.split_top(HEADER, 0.0);
    ui.section_header(header, "Vandaag")?;
    ui.scroll_area(
        LIST_ID,
        view,
        "Vandaag",
        scroll,
        list_length(),
        |ui, content| {
            let mut top = content.top();
            for (index, (title, subtitle, value)) in EVENTS.into_iter().enumerate() {
                let rect = Rect::new(content.left(), top, content.width(), row_height(index));
                top += rect.height();
                let mut event = Row::new(title)
                    .subtitle(subtitle)
                    .value(value)
                    .selected(index == SELECTED)
                    .disabled(index == UNAVAILABLE);
                if !subtitle.is_empty() {
                    // There is more to read behind a row with two lines.
                    event = event.accessory(Icon::ChevronRight);
                }
                ui.row(LIST_ID.item(index as u64), rect, event)?;
            }
            let header = Rect::new(content.left(), top, content.width(), HEADER);
            ui.section_header(header, SETTINGS_HEADER)?;
            top += HEADER;
            for (index, (name, icon, on)) in SETTINGS.into_iter().enumerate() {
                let rect = Rect::new(content.left(), top, content.width(), ROW);
                top += ROW;
                let id = LIST_ID.child("settings").item(index as u64);
                let setting = Row::new(name).icon(icon).trailing(SWITCH.width);
                let slots = ui.row(id, rect, setting)?;
                ui.switch(id.child("switch"), slots.trailing, name, on, false)?;
            }
            Ok(())
        },
    )
}

fn fields(ui: &mut Ui<'_>, area: Rect, moving: &Moving) -> Result<()> {
    // Wide apart: several fields have the focus here, which never happens
    // in a page, and their rings should not touch.
    for (index, ((name, _), editor)) in TITLES.iter().zip(&moving.titles).enumerate() {
        let rect = stacked_row(area, CONTROL, SPACE_WIDE, index);
        let mut field = Field::new(name, editor).disabled(index == READ_ONLY);
        if index == SEARCH {
            field = field.placeholder("Zoek in notities");
        }
        ui.text_field(FIELDS.item(index as u64), rect, &field)?;
    }
    let below = stacked_row(area, CONTROL, SPACE_WIDE, TITLES.len());
    let rect = Rect::new(below.left(), below.top(), below.width(), NOTE);
    let field = Field::new("Notitie", &moving.note);
    ui.text_field(FIELDS.item(NOTE_FIELD), rect, &field)?;
    let rect = rect.moved(0.0, NOTE + SPACE_WIDE);
    let field = Field::new("Lijst", &moving.lines);
    ui.text_field(FIELDS.item(LINES_FIELD), rect, &field)
}

fn progress(ui: &mut Ui<'_>, area: Rect, count: &Rolling) -> Result<()> {
    let id = Id::new("progress");
    let [bar, busy, rings, numbers, _, help] = column(
        area,
        SPACE_ZONE,
        [
            Track::Fixed(SLIDER),
            Track::Fixed(SLIDER),
            Track::Fixed(RING_LARGE),
            Track::Fixed(DISPLAY.line),
            // Room for the tooltip of the button below.
            Track::Fixed(CAPTION.line),
            Track::Fixed(ICON_BUTTON),
        ],
    );
    ui.progress_bar(id.item(0), bar, "Omzetten", Some(0.4))?;
    ui.progress_bar(id.item(1), busy, "Zoeken", None)?;
    let sizes = [RING_SMALL, RING, RING_LARGE, RING];
    let done = [Some(0.25), Some(0.6), Some(0.85), None];
    for (index, (size, done)) in sizes.into_iter().zip(done).enumerate() {
        let cell = equal_columns(rings, 0.0, sizes.len(), index);
        let rect = place(Size::new(size, size), cell, Align::Center, Align::Center);
        ui.progress_ring(id.child("ring").item(index as u64), rect, "Omzetten", done)?;
    }
    let [clock, counter] = row(numbers, SPACE_ZONE, [Track::Flex(1.0); 2]);
    let time = Rolling::new("12:48");
    let start = TextAlign::Start;
    ui.number(
        id.child("clock"),
        clock,
        &time,
        DISPLAY,
        Tone::Primary,
        start,
    )?;
    let end = TextAlign::End;
    ui.number(
        id.child("count"),
        counter,
        count,
        HEADLINE,
        Tone::Secondary,
        end,
    )?;
    let button = place(
        Size::new(ICON_BUTTON, ICON_BUTTON),
        help,
        Align::Center,
        Align::End,
    );
    let add = Button::new("Toevoegen").detail("Nieuwe notitie");
    ui.icon_button(HELP, button, add, Icon::Add)
}

fn zone_states(ui: &mut Ui<'_>, area: Rect) -> Result<()> {
    let [empty, loading, failed]: [Rect; COLUMNS] = row(area, PAD, [Track::Flex(1.0); COLUMNS]);
    let id = Id::new("state");
    let nothing = Status::empty("Nog geen notities", "Wat je opschrijft, staat hier.")
        .icon(Icon::Note, Tone::Tertiary);
    ui.status(id.item(0), empty, nothing)?;
    ui.status(id.item(1), loading, Status::loading("Agenda laden"))?;
    let wrong = Status::failed(
        "Agenda niet bereikbaar",
        "Controleer je verbinding en probeer het opnieuw.",
    )
    .icon(Icon::Error, Tone::Negative)
    .action(id.child("retry"), "Opnieuw");
    ui.status(id.item(2), failed, wrong)
}
