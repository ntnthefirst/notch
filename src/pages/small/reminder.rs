//! A reminder on the small notch: how long it still takes, what it is
//! about, and two buttons, to be told again in a while or to be done
//! with it. A click beside those opens the calendar.

use super::super::calendar::{CalendarEffect, Reminder};
use super::super::context::Context;
use super::super::effect::Effect;
use super::super::format;
use super::super::text;
use super::NOTCH;
use super::draw::{FIGURE, WORDS, mark, slot, style, words};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::clock::{DAY_MS, MINUTE_MS, SECOND_MS};
use crate::theme::small::{BUTTON, BUTTON_GAP, BUTTON_PAD, GAP, PAD};
use crate::ui::layout::Insets;
use crate::ui::{Button, Id, Label, Tone, Ui};

pub(in super::super) const SNOOZE: Id = NOTCH.child("snooze");
pub(in super::super) const SEEN: Id = NOTCH.child("seen");

/// What a button of the reminder asks the app for.
pub(super) fn pressed(id: Id, cx: &Context<'_>) -> Option<Effect> {
    let about = cx.models.reminder?.id.clone();
    let asked = if id == SNOOZE {
        CalendarEffect::Snooze(about)
    } else if id == SEEN {
        CalendarEffect::Seen(about)
    } else {
        return None;
    };
    Some(Effect::Calendar(asked))
}

/// Draws the reminder in `body`, the whole small notch.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    body: Rect,
    cx: &Context<'_>,
    reminder: Reminder<'_>,
) -> Result<()> {
    let square = Size::new(BUTTON, BUTTON);
    let inner = body.inset(Insets {
        left: PAD,
        right: BUTTON_PAD,
        top: 0.0,
        bottom: 0.0,
    });
    let (rest, seen) = inner.split_right(BUTTON, BUTTON_GAP);
    let (rest, snooze) = rest.split_right(BUTTON, GAP);
    let rest = lead(ui, rest, cx, reminder)?;
    words(ui, rest, WORDS, reminder.title, Tone::Primary, false)?;
    let later = Button::new(Text::ReminderSnooze.get(cx.lang));
    ui.icon_button(SNOOZE, snooze.centered(square), later, Icon::Timer)?;
    let done = Button::new(Text::ReminderSeen.get(cx.lang));
    ui.icon_button(SEEN, seen.centered(square), done, Icon::Check)
}

/// How long it still takes, or a bell when that says little: for a whole
/// day, and for what is more than a day away. Returns the room after it.
fn lead(ui: &mut Ui<'_>, rest: Rect, cx: &Context<'_>, reminder: Reminder<'_>) -> Result<Rect> {
    let seconds = reminder.start.since(cx.wall.instant()).as_seconds();
    let left_ms = u64::try_from(seconds)
        .unwrap_or(0)
        .saturating_mul(SECOND_MS)
        .saturating_sub(cx.wall.unix_ms % SECOND_MS);
    if reminder.all_day || left_ms >= DAY_MS {
        let (square, rest) = slot(rest);
        mark(ui, square, Icon::Bell, Style::Filled, Tone::Accent)?;
        return Ok(rest);
    }
    let figure = if left_ms > 0 {
        // Rounded up, so it changes when the time left crosses a whole
        // minute.
        let wait = (left_ms - 1) % MINUTE_MS + 1;
        ui.wake_at(cx.env.now + wait as f64 / SECOND_MS as f64);
        format::remaining_minutes(cx.lang, left_ms)
    } else {
        Text::TimeNow.get(cx.lang).to_owned()
    };
    let style = style(ui).strong().tabular();
    let width = text::width(ui, &figure, style)?.min(rest.width());
    let (rect, rest) = rest.split_left(width, GAP);
    let label = Label::new(&figure).style(style).tone(Tone::Accent);
    ui.label(rect, label.id(FIGURE))?;
    Ok(rest)
}
