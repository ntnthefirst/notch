//! The list of what was copied: one row for every item, with the number
//! key that pastes it while nothing is searched for.

use super::model::ClipModel;
use super::words;
use super::{CLIPBOARD, LIST, VIEW};
use crate::clipboard::classify::colour;
use crate::clipboard::item::{Content, Image as CopiedImage, Item, ItemId, Kind};
use crate::clipboard::search::Results;
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::pages::context::Context;
use crate::platform::thumbnails::Found;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::Color;
use crate::theme::clipboard::DIRECT_PASTE_SLOTS;
use crate::theme::clipboard_page::{
    ROW_CHARS, THUMB_EDGE, THUMB_HEIGHT, THUMB_RADIUS, THUMB_WIDTH,
};
use crate::theme::kit::{ICON, ROW};
use crate::theme::typography::BODY;
use crate::ui::{Id, Image, Picture, Role, Row, Scroll, Ui};

/// The row of the item `id`.
pub const fn row_id(id: ItemId) -> Id {
    CLIPBOARD.child("item").item(id.number())
}

/// The height of a row, which grows with the text in it.
pub(super) fn row_height(ui: &Ui<'_>) -> f32 {
    ROW.max(crate::pages::text::line(ui, BODY) + (ROW - crate::theme::typography::BODY.line))
}

/// What the list is drawn from.
pub(super) struct Listed<'a, 'm> {
    pub results: &'a Results<'m>,
    pub current: Option<ItemId>,
    /// While nothing is searched for, the number keys paste.
    pub numbered: bool,
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    zone: Rect,
    listed: &Listed<'_, '_>,
    scroll: &mut Scroll,
    clip: &ClipModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let name = Text::ClipList.get(cx.lang);
    let height = row_height(ui);
    let count = listed.results.len();
    let length = count as f32 * height;
    ui.scroll_area(VIEW, zone, name, scroll, length, |ui, content| {
        ui.group(LIST, Role::List, content, name, |ui| {
            for (index, hit) in listed.results.hits().iter().enumerate() {
                let top = content.top() + index as f32 * height;
                let rect = Rect::new(content.left(), top, content.width(), height);
                let near = top + height > zone.top() - height && top < zone.bottom() + height;
                let current = listed.current == Some(hit.item.id());
                if !near && !current {
                    continue;
                }
                let number = (listed.numbered && index < DIRECT_PASTE_SLOTS)
                    .then(|| (index + 1).to_string());
                let row = Placed {
                    rect,
                    number: number.unwrap_or_default(),
                    current,
                    position: (index, count),
                };
                draw_row(ui, hit.item, row, clip, cx)?;
            }
            Ok(())
        })
    })
}

struct Placed {
    rect: Rect,
    number: String,
    current: bool,
    position: (usize, usize),
}

fn draw_row(
    ui: &mut Ui<'_>,
    item: &Item,
    placed: Placed,
    clip: &ClipModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let title = words::title(item, cx.lang, ROW_CHARS);
    let mut row = Row::new(&title)
        .value(&placed.number)
        .selected(placed.current)
        .leading(THUMB_WIDTH)
        .position(placed.position.0, placed.position.1);
    if item.is_pinned() {
        row = row.accessory(Icon::Pin);
    }
    // What has a picture of its own is drawn in the free place; the icon
    // of anything else the row draws itself, in the ink of its state.
    let lead = lead_of(item);
    if let Lead::Icon(icon) = lead {
        row = row.icon(icon);
    }
    let id = row_id(item.id());
    let slot = ui.row(id, placed.rect, row)?.leading;
    draw_lead(ui, id.child("lead"), slot, lead, clip, cx)
}

/// What stands before the words of an item.
#[derive(Clone, Copy)]
pub(in crate::pages) enum Lead<'a> {
    Icon(Icon),
    /// The colour a copied colour code stands for.
    Shade(Color),
    Picture(&'a CopiedImage),
}

pub(in crate::pages) fn lead_of(item: &Item) -> Lead<'_> {
    match (item.content(), shade_of(item)) {
        (Content::Image(image), _) => Lead::Picture(image),
        (_, Some(shade)) => Lead::Shade(shade),
        _ => Lead::Icon(icon_of(item.kind())),
    }
}

/// Draws a lead that is not an icon in the middle of `slot`.
pub(in crate::pages) fn draw_lead(
    ui: &mut Ui<'_>,
    id: Id,
    slot: Rect,
    lead: Lead<'_>,
    clip: &ClipModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    match lead {
        Lead::Icon(_) => Ok(()),
        Lead::Picture(image) => {
            let place = slot.centered(Size::new(THUMB_WIDTH, THUMB_HEIGHT));
            let longest = (THUMB_EDGE * cx.env.scale).ceil() as u32;
            let found = clip.pictures.find(image, longest);
            let picture = match &found {
                Found::Ready(pixels) => Picture::Ready(pixels),
                Found::Waiting => Picture::Loading,
                Found::Failed => Picture::Missing,
            };
            let name = Text::ClipPicture.get(cx.lang);
            let image = Image::new(name, picture)
                .radius(THUMB_RADIUS)
                .fallback(Icon::Image);
            ui.image(id, place, image)
        }
        Lead::Shade(shade) => {
            let mark = slot.centered(Size::new(ICON, ICON));
            let line = ui.hairline();
            let painter = ui.painter();
            painter.fill_rounded(mark.grown(line), THUMB_RADIUS, ui.palette().rim);
            painter.fill_rounded(mark, THUMB_RADIUS, shade);
            Ok(())
        }
    }
}

/// The colour a copied colour code stands for.
pub(super) fn shade_of(item: &Item) -> Option<Color> {
    let text = item.text().filter(|_| item.kind() == Kind::Colour)?;
    let found = colour::parse(text)?;
    Some(Color::rgb(found.red, found.green, found.blue).alpha(f32::from(found.alpha) / 255.0))
}

const fn icon_of(kind: Kind) -> Icon {
    match kind {
        Kind::Text => Icon::Text,
        Kind::Link => Icon::Link,
        Kind::Code => Icon::Code,
        Kind::Colour => Icon::Color,
        Kind::Calculation => Icon::Add,
        Kind::DateTime => Icon::Calendar,
        Kind::Address => Icon::Location,
        Kind::Image => Icon::Image,
        Kind::Files => Icon::File,
    }
}
