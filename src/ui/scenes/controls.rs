//! The table of controls: one row per control, one column per state.

use super::{Sheet, show, stage};
use crate::dev::scenes::Variant;
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::render::{Canvas, Result};
use crate::theme::gallery::{CELL_HEIGHT, CELL_WIDTH, HEAD, NAME_WIDTH};
use crate::theme::kit::{CHIP, CONTROL, ICON_BUTTON, SLIDER, SPACE_ZONE};
use crate::theme::typography::CAPTION;
use crate::ui::layout::{Align, equal_columns, place, stacked_row};
use crate::ui::{Button, Id, Interaction, Kit, Label, Pointing, SWITCH, Slider, Symbol, Tone, Ui};

const STATES: [&str; 6] = [
    "Rust",
    "Aanwijzer",
    "Ingedrukt",
    "Focus",
    "Uitgeschakeld",
    "Gekozen",
];
const DISABLED: usize = 4;
const CHOSEN: usize = 5;

/// Draws one control in a cell: its id, the cell, and whether this is the
/// column of the disabled or of the chosen state.
type Cell = fn(&mut Ui<'_>, Id, Rect, bool, bool) -> Result<()>;

const ROWS: [(&str, Cell); 11] = [
    ("Knop", plain),
    ("Hoofdknop", primary),
    ("Stille knop", quiet),
    ("Wissen", danger),
    ("Pictogram", pin),
    ("Afspelen", play),
    ("Microfoon", mute),
    ("Chip", chip),
    ("Schakelaar", switch_off),
    ("Schakelaar aan", switch_on),
    ("Schuif", slider),
];

const SEGMENTS: [&str; 3] = ["Dag", "Week", "Maand"];
const SEGMENTED_WIDTH: f32 = 2.0 * CELL_WIDTH - SPACE_ZONE;

pub(super) const SIZE: Size = stage(
    NAME_WIDTH + STATES.len() as f32 * CELL_WIDTH,
    HEAD + (ROWS.len() + 1) as f32 * CELL_HEIGHT,
);

const TABLE: Id = Id::new("table");
const TABS: Id = Id::new("tabs");

fn cell_id(row: usize, column: usize) -> Id {
    TABLE.item(row as u64).item(column as u64)
}

pub(super) fn draw(canvas: &Canvas<'_>, variant: &Variant, sheet: &Sheet) -> Result<Kit> {
    show(canvas, variant, sheet, pose, page)
}

/// Puts every control of a column in the state the column is about.
fn pose(input: &mut Interaction) {
    let rest = Pointing::default();
    let hover = Pointing {
        hovered: true,
        ..rest
    };
    let pressed = Pointing {
        pressed: true,
        ..hover
    };
    let focus = Pointing {
        focused: true,
        ring: true,
        ..rest
    };
    for row in 0..ROWS.len() {
        input.pose(cell_id(row, 1), hover);
        input.pose(cell_id(row, 2), pressed);
        input.pose(cell_id(row, 3), focus);
    }
    input.pose(TABS.item(0).item(1), hover);
    input.pose(TABS.item(0).item(2), focus);
    input.pose(TABS.item(1).item(2), pressed);
}

fn page(ui: &mut Ui<'_>, area: Rect) -> Result<()> {
    let (head, body) = area.split_top(HEAD, 0.0);
    let (_, names) = head.split_left(NAME_WIDTH, 0.0);
    for (column, name) in STATES.iter().enumerate() {
        let cell = equal_columns(names, 0.0, STATES.len(), column);
        let label = Label::new(name).style(CAPTION).tone(Tone::Tertiary);
        ui.label(cell, label.centered())?;
    }
    for (row, (name, control)) in ROWS.iter().enumerate() {
        let line = stacked_row(body, CELL_HEIGHT, 0.0, row);
        let (caption, cells) = line.split_left(NAME_WIDTH, 0.0);
        ui.label(
            caption,
            Label::new(name).style(CAPTION).tone(Tone::Secondary),
        )?;
        for column in 0..STATES.len() {
            let cell = equal_columns(cells, 0.0, STATES.len(), column);
            let id = cell_id(row, column);
            control(ui, id, cell, column == DISABLED, column == CHOSEN)?;
        }
    }
    segmented(ui, stacked_row(body, CELL_HEIGHT, 0.0, ROWS.len()))
}

/// Three segmented controls: one at rest with a segment under the pointer
/// and one with the keyboard, one with a segment held down, one disabled.
fn segmented(ui: &mut Ui<'_>, line: Rect) -> Result<()> {
    let (caption, cells) = line.split_left(NAME_WIDTH, 0.0);
    ui.label(
        caption,
        Label::new("Segmenten").style(CAPTION).tone(Tone::Secondary),
    )?;
    for (index, (chosen, disabled)) in [(0, false), (1, false), (2, true)].into_iter().enumerate() {
        let cell = equal_columns(cells, 0.0, 3, index);
        let rect = place(
            Size::new(SEGMENTED_WIDTH, CONTROL),
            cell,
            Align::Center,
            Align::Center,
        );
        let id = TABS.item(index as u64);
        ui.segmented(id, rect, "Weergave", &SEGMENTS, chosen, disabled)?;
    }
    Ok(())
}

fn centered(cell: Rect, width: f32, height: f32) -> Rect {
    place(Size::new(width, height), cell, Align::Center, Align::Center)
}

fn button(ui: &mut Ui<'_>, id: Id, cell: Rect, button: Button<'_>) -> Result<()> {
    let width = ui.button_width(button.label)?;
    ui.button(id, centered(cell, width, CONTROL), button)
}

fn plain(ui: &mut Ui<'_>, id: Id, cell: Rect, disabled: bool, chosen: bool) -> Result<()> {
    let plain = Button::new("Opslaan").disabled(disabled);
    button(
        ui,
        id,
        cell,
        if chosen { plain.toggled(true) } else { plain },
    )
}

fn primary(ui: &mut Ui<'_>, id: Id, cell: Rect, disabled: bool, chosen: bool) -> Result<()> {
    if chosen {
        return Ok(());
    }
    button(
        ui,
        id,
        cell,
        Button::new("Klaar").primary().disabled(disabled),
    )
}

fn quiet(ui: &mut Ui<'_>, id: Id, cell: Rect, disabled: bool, chosen: bool) -> Result<()> {
    if chosen {
        return Ok(());
    }
    button(
        ui,
        id,
        cell,
        Button::new("Toon alles").quiet().disabled(disabled),
    )
}

fn danger(ui: &mut Ui<'_>, id: Id, cell: Rect, disabled: bool, chosen: bool) -> Result<()> {
    if chosen {
        return Ok(());
    }
    button(
        ui,
        id,
        cell,
        Button::new("Wissen").danger().disabled(disabled),
    )
}

/// A round button that stays in, around `symbol`.
fn round(
    ui: &mut Ui<'_>,
    id: Id,
    cell: Rect,
    button: Button<'_>,
    symbol: impl Into<Symbol>,
) -> Result<()> {
    let rect = centered(cell, ICON_BUTTON, ICON_BUTTON);
    ui.icon_button(id, rect, button, symbol)
}

fn pin(ui: &mut Ui<'_>, id: Id, cell: Rect, disabled: bool, chosen: bool) -> Result<()> {
    let button = Button::new("Vastzetten").disabled(disabled);
    round(ui, id, cell, button.toggled(chosen), Icon::Pin)
}

fn play(ui: &mut Ui<'_>, id: Id, cell: Rect, disabled: bool, chosen: bool) -> Result<()> {
    let button = Button::new("Afspelen").disabled(disabled);
    round(ui, id, cell, button.toggled(chosen), Symbol::PlayPause)
}

fn mute(ui: &mut Ui<'_>, id: Id, cell: Rect, disabled: bool, chosen: bool) -> Result<()> {
    let button = Button::new("Microfoon uit").disabled(disabled);
    let symbol = Symbol::Struck(Icon::MicrophoneOff);
    round(ui, id, cell, button.toggled(chosen), symbol)
}

fn chip(ui: &mut Ui<'_>, id: Id, cell: Rect, disabled: bool, chosen: bool) -> Result<()> {
    let width = ui.chip_width("Werk")?;
    ui.chip(id, centered(cell, width, CHIP), "Werk", chosen, disabled)
}

fn switch_off(ui: &mut Ui<'_>, id: Id, cell: Rect, disabled: bool, chosen: bool) -> Result<()> {
    let rect = centered(cell, SWITCH.width, SWITCH.height);
    ui.switch(id, rect, "Meldingen", chosen, disabled)
}

fn switch_on(ui: &mut Ui<'_>, id: Id, cell: Rect, disabled: bool, chosen: bool) -> Result<()> {
    if chosen {
        return Ok(());
    }
    let rect = centered(cell, SWITCH.width, SWITCH.height);
    ui.switch(id, rect, "Meldingen", true, disabled)
}

fn slider(ui: &mut Ui<'_>, id: Id, cell: Rect, disabled: bool, chosen: bool) -> Result<()> {
    if chosen {
        return Ok(());
    }
    let rect = centered(cell, CELL_WIDTH - SPACE_ZONE, SLIDER);
    ui.slider(id, rect, Slider::new("Volume", 0.6).disabled(disabled))
}
