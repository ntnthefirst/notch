//! What the widgets of the home page share: the surface that leads to
//! their page, the line that says what they are about, and the rows of
//! those that list something.

use super::super::context::Context;
use super::super::page::{PageId, title};
use super::super::text;
use super::HOME;
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::settings::home::Widget;
use crate::strings::{Lang, Text};
use crate::theme::TextStyle;
use crate::theme::home::{
    CARD_OUT, CARD_OUT_VERTICAL, CARD_RADIUS, LIST_HEADER, ROW_RADIUS, TILE_ICON_GAP, TILE_MARK,
};
use crate::theme::typography::CAPTION;
use crate::ui::{Id, Label, Role, Tone, Ui, Value};

/// The element that holds everything of `widget`.
pub(super) const fn widget_id(widget: Widget) -> Id {
    HOME.child(widget.code())
}

/// The surface of `widget` that leads to its page.
pub(super) const fn link_id(widget: Widget) -> Id {
    widget_id(widget).child("open")
}

/// What `widget` is called in the settings and by a screen reader.
pub const fn name(widget: Widget) -> Text {
    match widget {
        Widget::Music => Text::HomeMusic,
        Widget::Calendar => title(PageId::Calendar),
        Widget::Now => Text::HomeNow,
        Widget::Clock => Text::HomeClock,
        Widget::Focus => title(PageId::Focus),
        Widget::Notes => title(PageId::Notes),
        Widget::Clipboard => title(PageId::Clipboard),
        Widget::Tray => title(PageId::Tray),
        Widget::Battery => Text::HomeBattery,
    }
}

/// The icon of `widget`, for its header and for the settings.
pub const fn icon(widget: Widget) -> Icon {
    match widget {
        Widget::Music => Icon::Music,
        Widget::Calendar => Icon::Calendar,
        Widget::Now => Icon::Bell,
        Widget::Clock => Icon::Clock,
        Widget::Focus => Icon::Focus,
        Widget::Notes => Icon::Note,
        Widget::Clipboard => Icon::Clipboard,
        Widget::Tray => Icon::Tray,
        Widget::Battery => Icon::BatteryFull,
    }
}

/// Lays the surface that leads to `page` under what `widget` shows in
/// `rect`. It is only to be seen under the pointer. Controls are drawn on
/// it and take their own clicks. There is none when nothing leads there.
pub(super) fn link(
    ui: &mut Ui<'_>,
    widget: Widget,
    rect: Rect,
    page: Option<PageId>,
    cx: &Context<'_>,
) {
    let Some(page) = page.filter(|page| cx.models.home.leads_to(*page)) else {
        return;
    };
    let id = link_id(widget);
    let words = Text::HomeOpen.get(cx.lang);
    let name = words.replace("{}", title(page).get(cx.lang));
    ui.record(id, Role::ListItem, rect).name(&name);
    let around = Rect::new(
        rect.left() - CARD_OUT,
        rect.top() - CARD_OUT_VERTICAL,
        rect.width() + 2.0 * CARD_OUT,
        rect.height() + 2.0 * CARD_OUT_VERTICAL,
    );
    light(ui, id, around, CARD_RADIUS);
}

/// A row of a list on `widget`, as wide as its surface, for the page to
/// draw in. `value` is whether it is ticked, when a click does that.
pub(super) fn row(ui: &mut Ui<'_>, id: Id, rect: Rect, name: &str, value: Value) {
    ui.record(id, Role::ListItem, rect).name(name).value(value);
    let around = Rect::new(
        rect.left() - CARD_OUT,
        rect.top(),
        rect.width() + 2.0 * CARD_OUT,
        rect.height(),
    );
    light(ui, id, around, ROW_RADIUS);
}

/// The light of `id` under the pointer, when held down, and with the
/// keyboard on it.
fn light(ui: &mut Ui<'_>, id: Id, around: Rect, radius: f32) {
    let around = ui.snap_rect(around);
    let levels = ui.levels(id, false);
    let palette = ui.palette();
    let painter = ui.painter();
    if palette.ink_active.is_some() {
        // A contrast theme fills with a colour its own text cannot be
        // read on. A line around it says the same.
        let level = levels.hover.max(levels.press);
        if level > 0.0 {
            let width = ui.hairline();
            let inside = around.grown(-width / 2.0);
            painter.stroke_rounded(inside, radius, width, palette.focus.faded(level));
        }
    } else {
        let clear = palette.fill_hover.alpha(0.0);
        let fill = clear
            .mix(palette.fill_hover, levels.hover)
            .mix(palette.fill_pressed, levels.press);
        if fill.a > 0.0 {
            painter.fill_rounded(around, radius, fill);
        }
    }
    ui.focus_ring(around, radius, levels.focus, true);
}

/// What stands before the line that says what a widget is about.
#[derive(Clone, Copy)]
pub(super) enum Mark {
    Icon(Icon, Style, Tone),
    /// A ring that is closed this far.
    Ring(f32),
}

pub(super) fn label_style(ui: &Ui<'_>) -> TextStyle {
    text::frame(ui, CAPTION)
}

/// How high the line that says what a widget is about is.
pub(super) fn label_height(ui: &Ui<'_>) -> f32 {
    text::line(ui, label_style(ui)).max(TILE_MARK)
}

/// The line that says what a widget is about: a small mark and a word.
pub(super) fn label(
    ui: &mut Ui<'_>,
    widget: Widget,
    rect: Rect,
    mark: Mark,
    words: &str,
) -> Result<()> {
    let id = widget_id(widget);
    let (place, rest) = rect.split_left(TILE_MARK, TILE_ICON_GAP);
    let square = place.centered(Size::new(TILE_MARK, TILE_MARK));
    match mark {
        Mark::Icon(icon, style, tone) => ui.icon(square, icon, style, tone)?,
        Mark::Ring(done) => ui.progress_ring(id.child("ring"), square, words, Some(done))?,
    }
    let label = Label::new(words)
        .style(label_style(ui))
        .tone(Tone::Secondary)
        .id(id.child("label"));
    ui.label(rest, label)?;
    Ok(())
}

/// The header of a list from the top of `zone`, and the room under it.
pub(super) fn header(ui: &mut Ui<'_>, widget: Widget, zone: Rect, lang: Lang) -> Result<Rect> {
    let height = label_height(ui);
    let gap = LIST_HEADER - TILE_MARK;
    let (head, rest) = zone.split_top(height, gap);
    let mark = Mark::Icon(icon(widget), Style::Outline, Tone::Tertiary);
    label(ui, widget, head, mark, name(widget).get(lang))?;
    Ok(rest)
}

/// How many rows of `height` with `gap` between them fit in `room`.
pub(super) fn rows_in(room: f32, height: f32, gap: f32) -> usize {
    (((room + gap) / (height + gap)) + 0.01).floor().max(0.0) as usize
}
