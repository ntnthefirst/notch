//! The kept files on the home page: the last ones, with their pictures.
//! A click opens a file, and it can be dragged out like on the tray.

use super::super::context::Context;
use super::super::drops::Carried;
use super::super::effect::{Effect, Reply};
use super::super::format;
use super::super::layout::{Row, stack, stacked_height};
use super::super::text;
use super::super::tray::{File, TrayEffect, TrayModel, picture_of, with_picture};
use super::card::{self, Mark, rows_in, widget_id};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::platform::thumbnails::Purpose;
use crate::render::Result;
use crate::settings::home::Widget;
use crate::shelf::model::{Item, ItemId};
use crate::strings::Text;
use crate::theme::home::{LEAD_GAP, LEAD_TALL, LIST_HEADER, TALL_GAP, TALL_ROW, TILE_MARK};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Id, Label, Status, Tone, Ui, Value};

const TRAY: Id = widget_id(Widget::Tray);

/// The row of the kept file `id`.
pub(super) const fn file_id(id: ItemId) -> Id {
    TRAY.child("file").item(id.number())
}

pub(super) fn draw(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    let lang = cx.lang;
    let Some(tray) = cx.models.tray.filter(|tray| !tray.shelf.is_empty()) else {
        let title = Text::TrayEmpty.get(lang);
        let status = Status::empty(title, "").icon(Icon::Tray, Tone::Tertiary);
        return ui.status(TRAY.child("empty"), zone, status);
    };
    let items = tray.shelf.items();
    let (head, rest) = zone.split_top(card::label_height(ui), LIST_HEADER - TILE_MARK);
    let mark = Mark::Icon(Icon::Tray, Style::Outline, Tone::Tertiary);
    let count = format::file_count(lang, items.len());
    card::label(ui, Widget::Tray, head, mark, &count)?;
    let lines = text::line(ui, text::name(ui, BODY)) + text::line(ui, text::name(ui, CAPTION));
    let height = TALL_ROW.max(lines.min(rest.height()));
    let fit = rows_in(rest.height(), height, TALL_GAP);
    // The last one that was kept is the one to do something with.
    for (index, item) in items.iter().rev().take(fit).enumerate() {
        let top = rest.top() + index as f32 * (height + TALL_GAP);
        let rect = Rect::new(rest.left(), top, rest.width(), height);
        draw_file(ui, rect, item, &tray, cx)?;
    }
    Ok(())
}

fn draw_file(
    ui: &mut Ui<'_>,
    rect: Rect,
    item: &Item,
    tray: &TrayModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let lang = cx.lang;
    let id = file_id(item.id);
    card::row(ui, id, rect, &item.name, Value::None);
    let size = item.size.map(|size| format::file_size(lang, size));
    let (detail, tone) = if item.missing {
        (Text::ShelfMissing.get(lang), Tone::Warning)
    } else {
        (size.as_deref().unwrap_or_default(), Tone::Secondary)
    };
    let file = File {
        id,
        path: &item.path,
        name: &item.name,
        kind: item.kind,
        detail,
        selected: false,
        missing: item.missing,
    };
    let (slot, words) = rect.split_left(LEAD_TALL, LEAD_GAP);
    let place = ui.snap_rect(slot.centered(Size::new(LEAD_TALL, LEAD_TALL)));
    picture_of(
        ui,
        id.child("picture"),
        place,
        &file,
        Purpose::Tile,
        tray.pictures,
    )?;
    let (name, small) = (text::name(ui, BODY), text::name(ui, CAPTION));
    let second = if detail.is_empty() {
        Row::NONE
    } else {
        Row::new(text::line(ui, small), 0.0, 1)
    };
    let rows = [Row::new(text::line(ui, name), 0.0, 0), second];
    let height = stacked_height(&stack(words, rows));
    let block = ui.snap_rect(words.centered(Size::new(words.width(), height)));
    let [first, second] = stack(block, rows);
    if let Some(rect) = first {
        ui.label(
            rect,
            Label::new(&item.name).style(name).id(id.child("name")),
        )?;
    }
    if let Some(rect) = second {
        let label = Label::new(detail).style(small).tone(tone);
        ui.label(rect, label.id(id.child("detail")))?;
    }
    Ok(())
}

fn found<'a>(id: Id, cx: &Context<'a>) -> Option<(TrayModel<'a>, &'a Item)> {
    let tray = cx.models.tray?;
    let mut items = tray.shelf.items().iter();
    let item = items.find(|item| file_id(item.id) == id)?;
    Some((tray, item))
}

/// A file was clicked. Returns whether `id` is one.
pub(super) fn act(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    let Some((_, item)) = found(id, cx) else {
        return false;
    };
    reply.ask(Effect::Tray(TrayEffect::Open(item.path.clone())));
    true
}

/// A file is pulled away with the button down. Returns whether it goes
/// along.
pub(super) fn lifted(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    let Some((tray, item)) = found(id, cx).filter(|(_, item)| !item.missing) else {
        return false;
    };
    let one = Carried {
        files: vec![item.path.clone()],
        picture: None,
    };
    let carried = with_picture(one, tray.pictures, cx.env.scale);
    reply.ask(Effect::Carry(carried));
    true
}
