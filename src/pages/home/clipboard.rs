//! What was copied last, on the home page. A click pastes, as it does on
//! the clipboard page.

use super::super::PageId;
use super::super::clipboard::{ClipEffect, ClipModel, Lead, draw_lead, lead_of, title, wish};
use super::super::context::Context;
use super::super::effect::Reply;
use super::super::text;
use super::card::{self, rows_in, widget_id};
use crate::clipboard::item::{Item, ItemId};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::settings::home::Widget;
use crate::strings::Text;
use crate::theme::home::{LEAD, LEAD_GAP, LINE_ROW, ROW_CHARS};
use crate::theme::kit::ICON;
use crate::theme::typography::BODY;
use crate::ui::{Id, Label, Status, Tone, Ui, Value};

const CLIPBOARD: Id = widget_id(Widget::Clipboard);

/// The row of the item `id`.
pub(super) const fn item_id(id: ItemId) -> Id {
    CLIPBOARD.child("item").item(id.number())
}

pub(super) fn draw(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    let lang = cx.lang;
    let Some(clip) = cx.models.clipboard.filter(|clip| !clip.history.is_empty()) else {
        let paused = cx.models.clipboard.is_some_and(|clip| clip.paused);
        let words = if !cx.models.home.leads_to(PageId::Clipboard) {
            Text::ClipOffEmpty
        } else if paused {
            Text::ClipPausedEmpty
        } else {
            Text::ClipEmpty
        };
        let status = Status::empty(words.get(lang), "").icon(Icon::Clipboard, Tone::Tertiary);
        return ui.status(CLIPBOARD.child("empty"), zone, status);
    };
    let rest = card::header(ui, Widget::Clipboard, zone, lang)?;
    let height = LINE_ROW.max(text::line(ui, text::name(ui, BODY)));
    let fit = rows_in(rest.height(), height, 0.0);
    for (index, item) in clip.history.items().iter().take(fit).enumerate() {
        let top = rest.top() + index as f32 * height;
        let rect = Rect::new(rest.left(), top, rest.width(), height);
        draw_item(ui, rect, item, &clip, cx)?;
    }
    Ok(())
}

fn draw_item(
    ui: &mut Ui<'_>,
    rect: Rect,
    item: &Item,
    clip: &ClipModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let id = item_id(item.id());
    let words = title(item, cx.lang, ROW_CHARS);
    card::row(ui, id, rect, &words, Value::None);
    let (slot, rest) = rect.split_left(LEAD, LEAD_GAP);
    let lead = lead_of(item);
    if let Lead::Icon(icon) = lead {
        let square = slot.centered(Size::new(ICON, ICON));
        ui.icon(square, icon, Style::Outline, Tone::Secondary)?;
    }
    draw_lead(ui, id.child("lead"), slot, lead, clip, cx)?;
    let label = Label::new(&words).style(text::name(ui, BODY));
    ui.label(rest, label.id(id.child("words")))?;
    Ok(())
}

/// A row was clicked. Returns whether `id` is one.
pub(super) fn act(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    let items = cx.models.clipboard.map(|clip| clip.history.items());
    let found = items
        .unwrap_or_default()
        .iter()
        .find(|item| item_id(item.id()) == id);
    let Some(item) = found else {
        return false;
    };
    let plain = reply.shift();
    let id = item.id();
    reply.ask(wish(ClipEffect::Paste { id, plain }));
    true
}
