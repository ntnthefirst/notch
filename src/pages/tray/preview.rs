//! One file, shown as large as the panel allows: what Space gives.

use super::TRAY;
use super::files::detail_of;
use super::model::TrayModel;
use super::tiles::{File, picture_of};
use crate::geometry::Rect;
use crate::pages::context::Context;
use crate::pages::text;
use crate::platform::thumbnails::Purpose;
use crate::render::Result;
use crate::shelf::model::Item;
use crate::strings::Text;
use crate::theme::kit::{CONTROL, RADIUS_ROW};
use crate::theme::tray_page::{CONTROL_GAP, NAME_LINES};
use crate::theme::typography::{CAPTION, TITLE};
use crate::ui::{Button, Id, Label, Role, Tone, Ui};

const SHOWN: Id = TRAY.child("preview");
/// The picture is one large button: a click or Space puts it away.
pub(super) const CLOSE: Id = SHOWN.child("close");
pub(super) const OPEN: Id = SHOWN.child("open");
pub(super) const BACK: Id = SHOWN.child("back");

pub(super) fn draw(
    ui: &mut Ui<'_>,
    [zone, words]: [Rect; 2],
    item: &Item,
    tray: &TrayModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let zone = ui.snap_rect(zone);
    ui.record(CLOSE, Role::Button, zone)
        .name(Text::TrayPreviewClose.get(cx.lang));
    let levels = ui.levels(CLOSE, false);
    ui.focus_ring(zone, RADIUS_ROW, levels.focus, true);
    let detail = detail_of(item, cx);
    let file = File {
        id: CLOSE,
        path: &item.path,
        name: &item.name,
        kind: item.kind,
        detail: &detail,
        selected: false,
        missing: item.missing,
    };
    let id = SHOWN.child("picture");
    // Under the button in the list of elements: it is the button.
    picture_of(ui, id, zone, &file, Purpose::Preview, tray.pictures)?;
    draw_words(ui, words, item, &detail, cx)
}

fn draw_words(
    ui: &mut Ui<'_>,
    zone: Rect,
    item: &Item,
    detail: &str,
    cx: &Context<'_>,
) -> Result<()> {
    let (rest, back) = zone.split_bottom(CONTROL, CONTROL_GAP);
    let (words, open) = rest.split_bottom(CONTROL, CONTROL_GAP);
    let (style, small) = (text::name(ui, TITLE), text::name(ui, CAPTION));
    let (line, under) = (text::line(ui, style), text::line(ui, small));
    let most = ((words.height() - under) / line).floor().max(1.0) as u32;
    let most = most.min(NAME_LINES);
    let lines = text::lines(ui, &item.name, style, words.width(), most)?;
    let (name, rest) = words.split_top(lines as f32 * line, 0.0);
    let label = Label::new(&item.name).style(style).lines(lines);
    ui.label(name, label.id(SHOWN.child("name")))?;
    let (size, tone) = if item.missing {
        (Text::ShelfMissing.get(cx.lang), Tone::Warning)
    } else {
        (detail, Tone::Secondary)
    };
    if rest.height() >= under {
        let rect = Rect::new(rest.left(), rest.top(), rest.width(), under);
        let label = Label::new(size).style(small).tone(tone);
        ui.label(rect, label.id(SHOWN.child("size")))?;
    }
    let button = Button::new(Text::DownloadOpen.get(cx.lang)).disabled(item.missing);
    ui.button(OPEN, open, button)?;
    ui.button(BACK, back, Button::new(Text::TrayBack.get(cx.lang)))
}
