//! What marks a row of the agenda: the bar of an event, the box of a to-do
//! and the line through what is done.

use super::agenda::tick_id;
use crate::calendar::agenda::{CalendarId, Item, Phase};
use crate::geometry::{Rect, Size};
use crate::pages::{Context, text};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::accessibility::TARGET_MIN;
use crate::theme::calendar;
use crate::theme::calendar_page::{BAR, BAR_REST, EVENT_PAD, STRIKE};
use crate::theme::kit::ROW_GAP;
use crate::theme::typography::BODY;
use crate::ui::{RowSlots, TickBox, Ui};

/// The round box of a to-do. Only the user's own can be ticked.
pub(super) fn draw_tick(
    ui: &mut Ui<'_>,
    place: Rect,
    cx: &Context<'_>,
    index: usize,
    item: &Item<'_, '_>,
    done: bool,
) -> Result<()> {
    let name = if done {
        Text::TaskUntick
    } else {
        Text::TaskTick
    };
    // Easier to hit than it looks.
    let target = place.centered(Size::new(TARGET_MIN, TARGET_MIN));
    let tick = TickBox {
        name: name.get(cx.lang),
        done,
        colour: calendar::colour_on(ui.palette(), item.entry.colour),
        fixed: item.entry.calendar != CalendarId::Own,
    };
    ui.tick_box(tick_id(index), target, tick)
}

/// A line through the title of what is done.
pub(super) fn strike(ui: &mut Ui<'_>, row: Rect, slots: RowSlots, title: &str) -> Result<()> {
    let left = slots.leading.right() + ROW_GAP;
    let room = (slots.trailing.left() - left).max(0.0);
    let width = text::width(ui, title, BODY)?.min(room);
    let middle = row.top() + EVENT_PAD + text::line(ui, BODY) / 2.0;
    let line = Rect::new(left, middle, width, STRIKE);
    let color = ui.palette().text_secondary;
    ui.painter().fill_rect(ui.snap_rect(line), color);
    Ok(())
}

/// The bar of an event. While the event goes on it fills from the top.
pub(super) fn draw_bar(ui: &Ui<'_>, place: Rect, item: &Item<'_, '_>) {
    let color = calendar::colour_on(ui.palette(), item.entry.colour);
    let bar = Rect::new(
        place.left() + (place.width() - BAR) / 2.0,
        place.top() + EVENT_PAD,
        BAR,
        place.height() - 2.0 * EVENT_PAD,
    );
    let bar = ui.snap_rect(bar);
    let progress = match item.phase {
        Phase::Current { progress } if !item.fills_day() => progress,
        _ => {
            ui.painter().fill_rounded(bar, BAR / 2.0, color);
            return;
        }
    };
    ui.painter()
        .fill_rounded(bar, BAR / 2.0, color.faded(BAR_REST));
    let done = (bar.height() * progress.clamp(0.0, 1.0)).max(BAR);
    let done = Rect::new(bar.left(), bar.top(), bar.width(), done);
    ui.painter().fill_rounded(done, BAR / 2.0, color);
}
