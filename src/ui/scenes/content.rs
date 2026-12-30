//! A list in a scroll area, text fields, progress, rolling numbers, a
//! tooltip, and the three states of a zone without content.

use super::{Sheet, show, stage};
use crate::dev::scenes::Variant;
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::motion::Pace;
use crate::render::text::TextAlign;
use crate::render::{Canvas, Result};
use crate::theme::gallery::{COLUMN, HEAD, LIST, NOTE, PAD, SETTLED, STATE, UNDER_WAY};
use crate::theme::kit::{
    CONTROL, HEADER, ICON_BUTTON, RING, RING_LARGE, RING_SMALL, ROW, ROW_TALL, SLIDER, SPACE_WIDE,
    SPACE_ZONE,
};
use crate::theme::typography::{CAPTION, DISPLAY, HEADLINE};
use crate::ui::layout::{Align, Track, column, equal_columns, place, row, stacked_row};
use crate::ui::{
    Button, Field, Id, Interaction, Label, Pointing, Rolling, Row, SWITCH, Scroll, Status, Tone, Ui,
};

const COLUMNS: usize = 3;

pub(super) const SIZE: Size = stage(
    COLUMNS as f32 * COLUMN + (COLUMNS - 1) as f32 * PAD,
    HEAD + HEADER + LIST + PAD + STATE,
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

/// What moves on this sheet, kept from the first frame to the second.
struct Moving {
    scroll: Scroll,
    count: Rolling,
}

pub(super) fn draw(canvas: &Canvas<'_>, variant: &Variant, sheet: &Sheet) -> Result<()> {
    let mut moving = Moving {
        scroll: Scroll::default(),
        count: Rolling::new("1.279"),
    };
    // The list is on its way when the first frame is drawn, so its bar
    // shows; the number changes just before the second one.
    moving
        .scroll
        .set_extent(list_length(), LIST, -UNDER_WAY, Pace::Full);
    moving.scroll.wheel(0.25, -UNDER_WAY, Pace::Full);
    let mut first = true;
    show(canvas, variant, sheet, pose, |ui, area| {
        if !std::mem::take(&mut first) {
            moving.count.set("1.284", SETTLED - UNDER_WAY, Pace::Full);
        }
        page(ui, area, &mut moving)
    })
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
    for field in [2, 3, 4, 6] {
        input.pose(FIELDS.item(field), focus);
    }
    // The real keyboard focus, so the tooltip of this button shows.
    input.set_focus(Some(HELP), true);
}

fn page(ui: &mut Ui<'_>, area: Rect, moving: &mut Moving) -> Result<()> {
    let [top, states] = column(area, PAD, [Track::Flex(1.0), Track::Fixed(STATE)]);
    let columns: [Rect; COLUMNS] = row(top, PAD, [Track::Flex(1.0); COLUMNS]);
    let names = ["Lijst", "Tekstvelden", "Voortgang en getallen"];
    let mut bodies = [Rect::EMPTY; COLUMNS];
    for (index, name) in names.into_iter().enumerate() {
        let (head, body) = columns[index].split_top(HEAD, 0.0);
        ui.label(head, Label::new(name).style(CAPTION).tone(Tone::Tertiary))?;
        bodies[index] = body;
    }
    list(ui, bodies[0], &mut moving.scroll)?;
    fields(ui, bodies[1])?;
    progress(ui, bodies[2], &moving.count)?;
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

fn fields(ui: &mut Ui<'_>, area: Rect) -> Result<()> {
    let fields = [
        Field::new("Zoeken", "").placeholder("Zoek in notities"),
        Field::new("Titel", "Boodschappen"),
        Field::new("Titel", "Melk, brood"),
        Field::new("Titel", "Melk, brood, kaas").selected(6, 11),
        Field::new("Titel", "Tokio \u{306b}\u{307b}\u{3093}").composing(6..15),
        Field::new("Titel", "Alleen lezen").disabled(true),
    ];
    for (index, field) in fields.iter().enumerate() {
        let rect = stacked_row(area, CONTROL, SPACE_WIDE, index);
        ui.text_field(FIELDS.item(index as u64), rect, field)?;
    }
    let note = "Bel de loodgieter over de kraan in de keuken en vraag wanneer hij kan komen.";
    let rect = stacked_row(area, CONTROL, SPACE_WIDE, fields.len());
    let rect = Rect::new(rect.left(), rect.top(), rect.width(), NOTE);
    let field = Field::new("Notitie", note).caret(18).multiline();
    ui.text_field(FIELDS.item(fields.len() as u64), rect, &field)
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
