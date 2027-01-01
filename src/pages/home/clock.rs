//! The time on the home page, as large as its place allows, with the
//! date. Where there is room the week stands under it or beside it, and
//! when it has the whole page to itself a few quiet things to start with.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::focus::FocusEffect;
use super::super::format;
use super::super::layout::{Row, hairline_between, stack, stacked_height};
use super::super::page::PageId;
use super::super::text;
use super::card::widget_id;
use super::{focus, notes, week};
use crate::geometry::{Rect, Size};
use crate::render::Result;
use crate::settings::home::Widget;
use crate::strings::Text;
use crate::theme::TextStyle;
use crate::theme::clock::MINUTE_MS;
use crate::theme::home::{
    ACTIONS_GAP, BETWEEN, CLOCK_DATE_GAP, CLOCK_GAP, CLOCK_SHARE, CLOCK_SIZES, CLOCK_WEEK_FROM,
    CLOCK_WIDE_FROM,
};
use crate::theme::kit::{CONTROL, SPACE};
use crate::theme::typography::{BODY, DISPLAY, TITLE};
use crate::ui::{Button, Id, Label, Tone, Ui};

const CLOCK: Id = widget_id(Widget::Clock);
pub(super) const TIME: Id = CLOCK.child("time");
const WEEKDAY: Id = CLOCK.child("weekday");
const DATE: Id = CLOCK.child("date");
pub(super) const NEW_NOTE: Id = CLOCK.child("note");
pub(super) const NEW_FOCUS: Id = CLOCK.child("focus");
pub(super) const NEW_EVENT: Id = CLOCK.child("event");

/// Draws the clock in `zone`. `with_week` is whether the week may stand
/// with it: not when the calendar beside it has it already.
pub(super) fn draw(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>, with_week: bool) -> Result<()> {
    ui.wake_at(cx.next_tick(MINUTE_MS));
    if !with_week || zone.width() < CLOCK_WEEK_FROM {
        return time(ui, zone, cx, false);
    }
    if zone.width() < CLOCK_WIDE_FROM {
        let (top, strip) = zone.split_bottom(week::strip_height(ui), CLOCK_DATE_GAP);
        // Large text leaves no room for both; the time is what it is for.
        if top.height() < text::line(ui, time_style(ui, 1.0)) {
            return time(ui, zone, cx, false);
        }
        time(ui, top, cx, true)?;
        return week::strip(ui, strip, cx);
    }
    let share = ui.snap(zone.width() * CLOCK_SHARE);
    let (left, right) = zone.split_left(share, BETWEEN);
    time(ui, left, cx, false)?;
    hairline_between(ui, left, right);
    beside(ui, right, cx)
}

fn time_style(ui: &Ui<'_>, size: f32) -> TextStyle {
    text::frame(ui, DISPLAY).resized(size).tabular()
}

/// The time with the weekday and the date under it, together in the
/// middle of the height of `zone`. In `brief` those two are one line of
/// small print, for a place that has the week as well.
fn time(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>, brief: bool) -> Result<()> {
    let now = cx.wall.local;
    let figure = format::clock(cx.regional, now.time());
    let (strong, small) = (text::name(ui, TITLE), text::name(ui, BODY));
    let weekday = format::weekday_long(cx.lang, now.date().weekday());
    let mut date = format::day_month(cx.lang, cx.regional, now.date());
    let mut second = Row::new(text::line(ui, strong), CLOCK_GAP, 1);
    let mut third = Row::new(text::line(ui, small), 0.0, 2);
    if brief {
        date = format!("{weekday} {date}");
        third.gap = CLOCK_GAP;
        second = Row::NONE;
    }
    let under = second.height + third.height + CLOCK_GAP;
    let room = (zone.height() - under).max(0.0);
    let sizes = CLOCK_SIZES.map(|size| time_style(ui, size));
    let fits = |style: &TextStyle| text::line(ui, *style) <= room;
    let first = sizes.iter().position(fits).unwrap_or(sizes.len() - 1);
    let tall = [0, 1, 2].map(|at: usize| sizes[at.max(first)]);
    let style = text::fitting(ui, &figure, tall, zone.width())?;
    let rows = [Row::new(text::line(ui, style), 0.0, 0), second, third];
    let height = stacked_height(&stack(zone, rows));
    let block = ui.snap_rect(zone.centered(Size::new(zone.width(), height)));
    let [first, second, third] = stack(block, rows);
    if let Some(rect) = first {
        ui.label(rect, Label::new(&figure).style(style).id(TIME))?;
    }
    if let Some(rect) = second {
        ui.label(rect, Label::new(weekday).style(strong).id(WEEKDAY))?;
    }
    if let Some(rect) = third {
        let label = Label::new(&date).style(small).tone(Tone::Secondary);
        ui.label(rect, label.id(DATE))?;
    }
    Ok(())
}

/// The week, and under it what there is to start with.
fn beside(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    let rows = [
        Row::new(week::strip_height(ui), 0.0, 1),
        Row::new(CONTROL, ACTIONS_GAP, 0),
    ];
    let height = stacked_height(&stack(zone, rows));
    let block = ui.snap_rect(zone.centered(Size::new(zone.width(), height)));
    let [strip, actions] = stack(block, rows);
    if let Some(rect) = strip {
        week::strip(ui, rect, cx)?;
    }
    actions.map_or(Ok(()), |rect| draw_actions(ui, rect, cx))
}

/// The actions of a page that is on, as many as fit side by side.
fn draw_actions(ui: &mut Ui<'_>, row: Rect, cx: &Context<'_>) -> Result<()> {
    let lang = cx.lang;
    let minutes = (focus::length_ms(cx) / MINUTE_MS).to_string();
    let session = Text::HomeNewFocus.get(lang).replace("{}", &minutes);
    let actions = [
        (NEW_NOTE, PageId::Notes, Text::NotesNew.get(lang)),
        (NEW_FOCUS, PageId::Focus, session.as_str()),
        (NEW_EVENT, PageId::Calendar, Text::HomeNewEvent.get(lang)),
    ];
    let mut left = row.left();
    for (id, page, label) in actions {
        if !cx.models.home.leads_to(page) {
            continue;
        }
        let width = ui.button_width(label)?;
        if left + width > row.right() {
            break;
        }
        let place = Rect::new(left, row.top(), width, row.height());
        ui.button(id, ui.snap_rect(place), Button::new(label))?;
        left += width + SPACE;
    }
    Ok(())
}

/// One of the actions was used. Returns whether `id` is one of them.
pub(super) fn act(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    if id == NEW_NOTE {
        notes::new_note(reply);
    } else if id == NEW_FOCUS {
        let start = FocusEffect::Start(focus::length_ms(cx));
        reply.ask(Effect::Focus(start));
    } else if id == NEW_EVENT {
        reply.ask(Effect::GoTo(PageId::Calendar));
    } else {
        return false;
    }
    true
}
