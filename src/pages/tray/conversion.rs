//! Converting: what the files are on the left, and on the right what
//! they can become, how far that is, and what was made.

use std::path::{Path, PathBuf};

use super::TRAY;
use super::model::{Conversion, Note, Stage, TrayEffect, TrayModel, View, name_of};
use super::tiles::{self, File, Grid, picture_of};
use crate::convert::plan::Target;
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::pages::context::Context;
use crate::pages::drops::Carried;
use crate::pages::effect::{Effect, Reply};
use crate::pages::text;
use crate::platform::thumbnails::Purpose;
use crate::render::Result;
use crate::shelf::kind::Kind;
use crate::strings::Text;
use crate::theme::kit::{CONTROL, ICON_BUTTON, PROGRESS_TRACK, SPACE};
use crate::theme::tray_page::{BAR_GAP, CHOICE, CONTROL_GAP, PICTURE_LEAST, PROBLEM_LINES};
use crate::theme::typography::{BODY, CAPTION, TITLE};
use crate::ui::{Button, Id, Label, Role, Scroll, Status, Tone, Ui};

const CONVERSION: Id = TRAY.child("conversion");
const CHOICES: Id = CONVERSION.child("choices");
const MADE: Id = CONVERSION.child("made");
const MADE_FILE: Id = MADE.child("file");
pub(super) const BAR: Id = CONVERSION.child("bar");
pub(super) const NOTE: Id = CONVERSION.child("note");
pub const BACK: Id = CONVERSION.child("back");
pub(super) const CANCEL: Id = CONVERSION.child("cancel");
pub const KEEP: Id = CONVERSION.child("keep");
pub(super) const FOLDER: Id = CONVERSION.child("folder");
pub(super) const DRAG_ALL: Id = CONVERSION.child("drag-all");

/// The button for `target`.
pub const fn choice_id(target: Target) -> Id {
    CHOICES.child(target.key())
}

/// The tile of the made file at `index`.
pub(super) const fn made_id(index: usize) -> Id {
    MADE_FILE.item(index as u64)
}

/// The left zone: the first of the files, and how many more there are.
pub(super) fn draw_inputs(
    ui: &mut Ui<'_>,
    zone: Rect,
    tray: &TrayModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let inputs = tray.conversion.inputs;
    let Some(first) = inputs.first() else {
        return Ok(());
    };
    let name = name_of(first);
    let (style, small) = (text::name(ui, BODY), text::name(ui, CAPTION));
    let line = text::line(ui, style);
    let more = match inputs.len() {
        1 => String::new(),
        count => {
            let words = Text::TrayAndMore.get(cx.lang);
            words.replace("{}", &(count - 1).to_string())
        }
    };
    let mut words = line;
    if !more.is_empty() {
        words += text::line(ui, small);
    }
    let words = words.min(zone.height() - PICTURE_LEAST - SPACE);
    let (picture, words) = zone.split_bottom(words, SPACE);
    let file = File {
        id: CONVERSION,
        path: first,
        name: &name,
        kind: Kind::of(&name, false),
        detail: "",
        selected: false,
        missing: false,
    };
    let id = CONVERSION.child("picture");
    picture_of(ui, id, picture, &file, Purpose::Tile, tray.pictures)?;
    let (upper, lower) = words.split_top(line, 0.0);
    let label = Label::new(&name).style(style).centered();
    ui.label(upper, label.id(CONVERSION.child("name")))?;
    if !more.is_empty() && lower.height() > 0.0 {
        let label = Label::new(&more).style(small).tone(Tone::Secondary);
        ui.label(lower, label.centered().id(CONVERSION.child("more")))?;
    }
    Ok(())
}

/// The right zone, by how far the conversion is.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    zone: Rect,
    tray: &TrayModel<'_>,
    scroll: &mut Scroll,
    cx: &Context<'_>,
) -> Result<()> {
    let (rest, foot) = zone.split_bottom(CONTROL, CONTROL_GAP);
    let left = match tray.conversion.stage {
        Stage::Looking => {
            let title = Text::ConvertLooking.get(cx.lang);
            ui.status(CONVERSION.child("looking"), rest, Status::loading(title))?;
            end_buttons(ui, foot, &[(BACK, Text::TrayBack)], cx)?
        }
        Stage::Choosing { targets, note } => {
            choosing(ui, rest, targets, cx)?;
            let left = end_buttons(ui, foot, &[(BACK, Text::TrayBack)], cx)?;
            if tray.problem.is_none() {
                draw_note(ui, left, note, cx)?;
            }
            left
        }
        Stage::Running { target, done } => {
            running(ui, rest, target, done, cx)?;
            end_buttons(ui, foot, &[(CANCEL, Text::ConvertCancel)], cx)?
        }
        Stage::Done { made } => {
            done_with(ui, rest, made, tray, scroll, cx)?;
            after(ui, foot, made.len(), cx)?
        }
    };
    match tray.problem {
        Some(problem) => sentence(ui, left, problem, Tone::Warning),
        None => Ok(()),
    }
}

/// What can be done with everything that was made. Returns what is left of
/// the row.
fn after(ui: &mut Ui<'_>, row: Rect, made: usize, cx: &Context<'_>) -> Result<Rect> {
    let mut row = row;
    if made > 1 {
        let (rect, beside) = row.split_left(ICON_BUTTON, CONTROL_GAP);
        let drag = Button::new(Text::TrayDragAll.get(cx.lang));
        let drag = drag.detail(Text::TrayDragAllHint.get(cx.lang));
        ui.icon_button(DRAG_ALL, rect, drag, Icon::DragHandle)?;
        row = beside;
    }
    let buttons = [
        (FOLDER, Text::ConvertShowFolder),
        (KEEP, Text::ShelfKeep),
        (BACK, Text::TrayBack),
    ];
    end_buttons(ui, row, &buttons, cx)
}

/// Buttons at the end of the row along the bottom, in the order they are
/// read. Returns what is left of the row before them.
fn end_buttons(
    ui: &mut Ui<'_>,
    row: Rect,
    buttons: &[(Id, Text)],
    cx: &Context<'_>,
) -> Result<Rect> {
    let mut left = row;
    let mut places = Vec::with_capacity(buttons.len());
    for &(id, label) in buttons.iter().rev() {
        let label = label.get(cx.lang);
        let width = ui.button_width(label)?.min(left.width());
        let (rest, rect) = left.split_right(width, CONTROL_GAP);
        places.push((id, rect, label));
        left = rest;
    }
    for (id, rect, label) in places.into_iter().rev() {
        ui.button(id, rect, Button::new(label))?;
    }
    Ok(left)
}

/// The line that leads the zone, and what is under it.
fn heading(ui: &mut Ui<'_>, zone: Rect, words: &str) -> Result<Rect> {
    let style = text::name(ui, TITLE);
    let (line, rest) = zone.split_top(text::line(ui, style), SPACE);
    ui.label(
        line,
        Label::new(words).style(style).id(CONVERSION.child("title")),
    )?;
    Ok(rest)
}

/// The choices, the most likely one first and the only one in the accent.
fn choosing(ui: &mut Ui<'_>, zone: Rect, targets: &[Target], cx: &Context<'_>) -> Result<()> {
    let title = Text::ConvertTitle.get(cx.lang);
    let room = heading(ui, zone, title)?;
    ui.group(CHOICES, Role::Group, room, title, |ui| {
        let (mut left, mut top) = (room.left(), room.top());
        for (index, target) in targets.iter().enumerate() {
            let label = target.label().get(cx.lang);
            let width = ui.button_width(label)?.min(room.width());
            if left > room.left() && left + width > room.right() {
                (left, top) = (room.left(), top + CHOICE + CONTROL_GAP);
            }
            if top + CHOICE > room.bottom() {
                // The least likely ones make room when text is large.
                break;
            }
            let button = Button::new(label);
            let button = if index == 0 { button.primary() } else { button };
            let rect = Rect::new(left, top, width, CHOICE);
            ui.button(choice_id(*target), rect, button)?;
            left += width + CONTROL_GAP;
        }
        Ok(())
    })
}

/// The sentence beside the button at the bottom: why it failed, what is
/// lacking, or that the original stays.
fn draw_note(ui: &mut Ui<'_>, area: Rect, note: Option<Note>, cx: &Context<'_>) -> Result<()> {
    let (words, tone) = match note {
        Some(Note::Failed(text)) => (text, Tone::Negative),
        Some(Note::Lacking(text)) => (text, Tone::Secondary),
        None => (Text::ConvertKeepsOriginal, Tone::Tertiary),
    };
    sentence(ui, area, words.get(cx.lang), tone)
}

/// A short text beside the buttons at the bottom.
fn sentence(ui: &mut Ui<'_>, area: Rect, words: &str, tone: Tone) -> Result<()> {
    let style = text::name(ui, CAPTION);
    let line = text::line(ui, style);
    let most = ((area.height() + CONTROL_GAP) / line).floor().max(1.0) as u32;
    let most = most.min(PROBLEM_LINES);
    let lines = text::lines(ui, words, style, area.width(), most)?;
    let height = lines as f32 * line;
    // One line stands level with the button; more grow upwards from it.
    let bottom = if lines == 1 {
        area.center().y + height / 2.0
    } else {
        area.bottom()
    };
    let rect = Rect::new(area.left(), bottom - height, area.width(), height);
    let label = Label::new(words).style(style).tone(tone).lines(lines);
    ui.label(rect, label.id(NOTE))?;
    Ok(())
}

fn running(ui: &mut Ui<'_>, zone: Rect, target: Target, done: f32, cx: &Context<'_>) -> Result<()> {
    let title = Text::ConvertBusy.get(cx.lang);
    let rest = heading(ui, zone, title)?;
    let (bar, under) = rest.split_top(PROGRESS_TRACK + 2.0 * BAR_GAP, 0.0);
    ui.progress_bar(BAR, bar, title, Some(done))?;
    let style = text::name(ui, CAPTION).tabular();
    let figure = format!("{}%", (done.clamp(0.0, 1.0) * 100.0).floor() as u32);
    let (line, _) = under.split_top(text::line(ui, style), 0.0);
    let width = text::width(ui, &figure, style)?;
    let (what, how_far) = line.split_right(width, SPACE);
    let label = Label::new(target.label().get(cx.lang)).style(style);
    let label = label.tone(Tone::Secondary);
    ui.label(what, label.id(CONVERSION.child("what")))?;
    let label = Label::new(&figure).style(style).tone(Tone::Secondary);
    ui.label(how_far, label.id(CONVERSION.child("figure")))?;
    Ok(())
}

/// The files that were made, as tiles that can be dragged straight out.
fn done_with(
    ui: &mut Ui<'_>,
    zone: Rect,
    made: &[PathBuf],
    tray: &TrayModel<'_>,
    scroll: &mut Scroll,
    cx: &Context<'_>,
) -> Result<()> {
    let title = Text::ConvertDone.get(cx.lang);
    let grid = Grid::new(ui, zone, made.len());
    ui.scroll_area(
        MADE.child("view"),
        zone,
        title,
        scroll,
        grid.length(made.len()),
        |ui, content| {
            ui.group(MADE, Role::Grid, content, title, |ui| {
                for (index, path) in made.iter().enumerate() {
                    let rect = grid.place(content, index);
                    if !grid.is_near(zone, rect) {
                        continue;
                    }
                    let name = name_of(path);
                    // Every file a conversion makes is of a kind the tray
                    // knows, so anything else is the folder around them.
                    let kind = match Kind::of(&name, false) {
                        Kind::Other => Kind::Folder,
                        kind => kind,
                    };
                    let file = File {
                        id: made_id(index),
                        path,
                        name: &name,
                        kind,
                        detail: "",
                        selected: false,
                        missing: false,
                    };
                    tiles::draw(ui, rect, &grid, &file, tray.pictures, cx)?;
                }
                Ok(())
            })
        },
    )
}

/// The user used the element `id` of this view.
pub(super) fn act(id: Id, conversion: &Conversion<'_>, reply: &mut Reply<'_>) {
    let effect = match conversion.stage {
        _ if id == BACK => Some(TrayEffect::Show(View::Shelf)),
        _ if id == CANCEL => Some(TrayEffect::Cancel),
        Stage::Choosing { targets, .. } => {
            let chosen = targets.iter().find(|target| choice_id(**target) == id);
            chosen.map(|target| TrayEffect::Convert(*target))
        }
        Stage::Done { .. } if id == KEEP => Some(TrayEffect::KeepMade),
        Stage::Done { made } if id == FOLDER => {
            let folder = made.first().and_then(|file| file.parent());
            folder.map(|folder| TrayEffect::Open(folder.to_owned()))
        }
        Stage::Done { made } => {
            // One click is the start of a drag as often as not; the
            // second one, or a key, opens the file.
            let how = reply.how();
            let opens = how.key.is_some() || how.clicks == 2;
            let file = made_at(made, id).filter(|_| opens);
            file.map(|file| TrayEffect::Open(file.to_owned()))
        }
        Stage::Looking | Stage::Running { .. } => None,
    };
    reply.asks(effect.map(Effect::Tray));
}

fn made_at(made: &[PathBuf], id: Id) -> Option<&Path> {
    let index = (0..made.len()).find(|index| made_id(*index) == id)?;
    made.get(index).map(|path| path.as_path())
}

/// The made files that go along when the user drags the element `id`.
pub(super) fn dragged(id: Id, conversion: &Conversion<'_>) -> Option<Carried> {
    let Stage::Done { made } = conversion.stage else {
        return None;
    };
    let files = if id == DRAG_ALL {
        made.to_vec()
    } else {
        vec![made_at(made, id)?.to_owned()]
    };
    Some(Carried {
        files,
        picture: None,
    })
}
