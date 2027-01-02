//! The gallery: the widgets that come with the app, to add or take away.

use super::card::icon_of;
use super::form::Form;
use super::{BACK, TIDY, WIDGETS};
use crate::geometry::Rect;
use crate::icons::{Icon, Style};
use crate::pages::context::Context;
use crate::pages::effect::{Effect, Reply};
use crate::pages::layout::{Row, stack};
use crate::pages::text;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::kit::{CONTROL, SPACE, SPACE_TIGHT};
use crate::theme::typography::{BODY, CAPTION};
use crate::theme::widgets::{
    CARD_CORNER, CARD_GAP, CARD_PADDING, CARD_PADDING_BLOCK, GALLERY_COLUMNS, GALLERY_ICON,
    GALLERY_NAME_LINES, GALLERY_NOTE_LINES, NAV,
};
use crate::ui::layout::equal_columns;
use crate::ui::{Button, Id, Label, Role, Tone, Ui};
use crate::widgets::board::Board;
use crate::widgets::shipped::{self, Shipped};

use super::{Values, WidgetsEffect};

/// The name of a shipped widget and a line about it.
pub(super) fn words(id: &str) -> (Text, Text) {
    match id {
        "weather" => (Text::WidgetsGalleryWeather, Text::WidgetsGalleryWeatherNote),
        "countdown" => (
            Text::WidgetsGalleryCountdown,
            Text::WidgetsGalleryCountdownNote,
        ),
        "checklist" => (
            Text::WidgetsGalleryChecklist,
            Text::WidgetsGalleryChecklistNote,
        ),
        "github-stars" => (Text::WidgetsGalleryStars, Text::WidgetsGalleryStarsNote),
        _ => (Text::WidgetsGalleryHealth, Text::WidgetsGalleryHealthNote),
    }
}

/// The button of a tile.
fn button_id(shipped: &Shipped) -> Id {
    WIDGETS.child("tile").child(shipped.id)
}

pub(super) fn draw(ui: &mut Ui<'_>, area: Rect, board: &Board, cx: &Context<'_>) -> Result<()> {
    let (tiles, column) = area.split_right(NAV, SPACE);
    let tiles = match &board.problem {
        Some(problem) => {
            let style = text::frame(ui, CAPTION);
            let (tiles, foot) = tiles.split_bottom(text::line(ui, style), SPACE_TIGHT);
            let label = Label::new(problem).style(style).tone(Tone::Negative);
            ui.label(foot, label.id(WIDGETS.child("problem")))?;
            tiles
        }
        None => tiles,
    };
    let place = |index| equal_columns(tiles, CARD_GAP, GALLERY_COLUMNS, index);
    // All tiles have an icon or none has: a row of five that differ reads
    // as a mistake.
    let mut marks = true;
    for (index, shipped) in shipped::ALL.iter().enumerate() {
        marks &= room_for_icon(ui, place(index), shipped, cx)?;
    }
    for (index, shipped) in shipped::ALL.iter().enumerate() {
        let added = board.has(shipped.id);
        tile(ui, place(index), shipped, (added, marks), cx)?;
    }
    let back = Button::new(Text::WidgetsBack.get(cx.lang)).quiet();
    let square = Rect::new(column.left(), column.top(), NAV, NAV);
    ui.icon_button(BACK, square, back, Icon::Close)?;
    if board.is_empty() {
        return Ok(());
    }
    let tidy = Button::new(Text::WidgetsRemoveAny.get(cx.lang)).quiet();
    let below = Rect::new(column.left(), column.bottom() - NAV, NAV, NAV);
    ui.icon_button(TIDY, below, tidy, Icon::Delete)
}

/// The part of a tile above its button, and the button.
fn parts(rect: Rect) -> (Rect, Rect) {
    let inner = Rect::new(
        rect.left() + CARD_PADDING,
        rect.top() + CARD_PADDING_BLOCK + SPACE_TIGHT,
        rect.width() - 2.0 * CARD_PADDING,
        rect.height() - 2.0 * CARD_PADDING_BLOCK - SPACE_TIGHT,
    );
    inner.split_bottom(CONTROL, SPACE_TIGHT)
}

/// The lines the name and the note of a tile take.
fn lines_of(ui: &Ui<'_>, width: f32, id: &str, cx: &Context<'_>) -> Result<(u32, u32)> {
    let (name, note) = words(id);
    let named = text::name(ui, BODY.strong());
    let small = text::frame(ui, CAPTION);
    Ok((
        text::lines(ui, name.get(cx.lang), named, width, GALLERY_NAME_LINES)?,
        text::lines(ui, note.get(cx.lang), small, width, GALLERY_NOTE_LINES)?,
    ))
}

fn room_for_icon(ui: &Ui<'_>, rect: Rect, shipped: &Shipped, cx: &Context<'_>) -> Result<bool> {
    let (above, _) = parts(rect);
    let (name, note) = lines_of(ui, above.width(), shipped.id, cx)?;
    let name = name as f32 * text::line(ui, text::name(ui, BODY.strong()));
    let note = note as f32 * text::line(ui, text::frame(ui, CAPTION));
    Ok(GALLERY_ICON + SPACE + name + SPACE_TIGHT + note <= above.height())
}

fn tile(
    ui: &mut Ui<'_>,
    rect: Rect,
    shipped: &Shipped,
    (added, marked): (bool, bool),
    cx: &Context<'_>,
) -> Result<()> {
    let rect = ui.snap_rect(rect);
    let palette = ui.palette();
    ui.painter()
        .fill_rounded(rect, CARD_CORNER, palette.surface);
    let line = ui.hairline();
    ui.painter()
        .stroke_rounded(rect.grown(-line / 2.0), CARD_CORNER, line, palette.rim);
    let (name, note) = words(shipped.id);
    let (name, note) = (name.get(cx.lang), note.get(cx.lang));
    let (above, button) = parts(rect);
    let id = button_id(shipped);
    ui.group(id.child("group"), Role::Group, rect, name, |ui| {
        let named = text::name(ui, BODY.strong());
        let small = text::frame(ui, CAPTION);
        let (name_lines, note_lines) = lines_of(ui, above.width(), shipped.id, cx)?;
        let icon = if marked { GALLERY_ICON } else { 0.0 };
        let [mark, title, about] = stack(
            above,
            [
                Row::new(icon, 0.0, 2),
                Row::new(name_lines as f32 * text::line(ui, named), SPACE, 0),
                Row::new(note_lines as f32 * text::line(ui, small), SPACE_TIGHT, 1),
            ],
        );
        if let Some(mark) = mark.filter(|_| marked) {
            let square = Rect::new(mark.left(), mark.top(), GALLERY_ICON, GALLERY_ICON);
            ui.icon(square, icon_of(shipped.id), Style::Outline, Tone::Secondary)?;
        }
        if let Some(title) = title {
            let label = Label::new(name).style(named).lines(name_lines);
            ui.label(title, label.id(id.child("name")))?;
        }
        if let Some(about) = about {
            let label = Label::new(note).style(small).tone(Tone::Secondary);
            ui.label(about, label.lines(note_lines).id(id.child("note")))?;
        }
        let (label, detail) = if added {
            (Text::WidgetsRemoveThis, name)
        } else {
            (Text::WidgetsAddThis, name)
        };
        let full = format!("{}: {detail}", label.get(cx.lang));
        let mut plain = Button::new(label.get(cx.lang)).detail(&full);
        if added {
            plain = plain.quiet();
        }
        ui.button(id, button, plain)
    })
}

/// A button of a tile was used. Gives the form to fill in for a widget
/// that takes parameters; the others are asked for at once.
pub(super) fn act(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> Option<Form> {
    let shipped = shipped::ALL.iter().find(|s| button_id(s) == id)?;
    let board = cx.models.widgets?;
    if board.has(shipped.id) {
        reply.ask(Effect::Widgets(WidgetsEffect::Remove(shipped.id)));
        return None;
    }
    if shipped.params().is_empty() {
        reply.ask(Effect::Widgets(WidgetsEffect::Add {
            shipped: shipped.id,
            values: Values(Vec::new()),
        }));
        return None;
    }
    Some(Form::new(shipped))
}
