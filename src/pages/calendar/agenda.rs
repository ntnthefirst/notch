//! The agenda of the day that is looked at: a row for everything on it,
//! or a sentence when there is nothing.

use std::fmt;

use super::CALENDAR;
use super::words;
use crate::calendar::agenda::{Agenda, CalendarId, Entry, Item, Phase};
use crate::calendar::date::{Date, Timestamp};
use crate::calendar::event::Status as EventStatus;
use crate::calendar::join;
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::motion::Pace;
use crate::pages::{Context, text};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::calendar;
use crate::theme::calendar_page::{BAR, BAR_REST, EVENT_FADE, EVENT_PAD};
use crate::theme::days::DOT_PAST;
use crate::theme::kit::{CONTROL, ROW_PAD};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Button, Id, Label, Row, Scroll, Status, Tone, Ui};

const LIST: Id = CALENDAR.child("agenda");
const EVENT: Id = LIST.child("event");
const STATE: Id = LIST.child("state");
/// The lines the sentence of a state may wrap to.
const STATE_LINES: f32 = 2.0;
/// Opens the meeting that is about to start or going on.
pub(super) const JOIN: Id = LIST.child("join");

/// Which occurrence: its calendar, its event, and when it starts.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Which {
    pub(super) calendar: CalendarId,
    pub(super) uid: String,
    pub(super) start: Timestamp,
}

/// Left out: what an event from a file is called can hold anything.
impl fmt::Debug for Which {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Which(..)")
    }
}

impl Which {
    pub(super) fn of(entry: &Entry<'_>) -> Self {
        Self {
            calendar: entry.calendar,
            uid: entry.event.uid.clone(),
            start: entry.start,
        }
    }

    pub(super) fn find<'s, 'a>(&self, agenda: &'s Agenda<'a>) -> Option<&'s Entry<'a>> {
        agenda.entries().iter().find(|entry| {
            entry.start == self.start
                && entry.calendar == self.calendar
                && entry.event.uid == self.uid
        })
    }
}

/// The element of the row at `index`.
pub fn event_id(index: usize) -> Id {
    EVENT.item(index as u64)
}

/// What is on `day`, without what was called off.
pub(super) fn items<'s, 'a>(
    agenda: &'s Agenda<'a>,
    day: Date,
    now: Timestamp,
) -> Vec<Item<'s, 'a>> {
    let mut items = agenda.day(day, now);
    items.retain(|item| item.entry.event.status != EventStatus::Cancelled);
    items
}

/// Whether the agenda has worked out what is on `day`.
pub(super) fn covers(agenda: &Agenda<'_>, day: Date) -> bool {
    let index = day.days_since(agenda.first_day());
    usize::try_from(index).is_ok_and(|index| index < agenda.day_count())
}

/// The first of `items` that can be joined now: its button is the main
/// one of the page.
pub(super) fn joinable(items: &[Item<'_, '_>], now: Timestamp) -> Option<usize> {
    items.iter().position(|item| {
        let entry = item.entry;
        !entry.all_day
            && join::can_join(now, entry.start, entry.end)
            && join::find(entry.event).is_some()
    })
}

/// The list of a day, as it is scrolled.
#[derive(Debug)]
pub(super) struct List {
    scroll: Scroll,
    /// The day it was last drawn for.
    day: Option<Date>,
    /// The row that had the keyboard then.
    focused: Option<usize>,
}

impl Default for List {
    fn default() -> Self {
        Self {
            scroll: Scroll::default().fading(EVENT_FADE),
            day: None,
            focused: None,
        }
    }
}

impl List {
    pub(super) const fn scroll(&mut self) -> &mut Scroll {
        &mut self.scroll
    }

    /// Draws the agenda of `day` in `rect`.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui<'_>,
        rect: Rect,
        cx: &Context<'_>,
        day: Date,
        items: &[Item<'_, '_>],
    ) -> Result<()> {
        if items.is_empty() {
            self.day = None;
            return nothing(ui, rect, cx, day);
        }
        let height = 2.0 * EVENT_PAD + text::line(ui, BODY) + text::line(ui, CAPTION);
        let length = items.len() as f32 * height;
        let now = cx.env.now;
        if self.day != Some(day) {
            *self = Self {
                day: Some(day),
                ..Self::default()
            };
            // What is over and what lasts all day stand above the edge:
            // the list starts at what is going on or comes next.
            let is_ahead = |item: &Item<'_, '_>| item.phase != Phase::Past && !item.fills_day();
            if let Some(first) = items.iter().position(is_ahead) {
                let view = rect.height();
                self.scroll.set_extent(length, view, now, Pace::Reduced);
                let top = first as f32 * height;
                self.scroll.reveal(top, top + view, now, Pace::Reduced);
            }
        }
        let join = joinable(items, cx.wall.instant());
        self.follow_keyboard(ui, items.len(), join, height);
        // The plate under the pointer stands out at the left, so the bars
        // line up with everything above and below them.
        let rect = Rect::new(
            rect.left() - ROW_PAD,
            rect.top(),
            rect.width() + ROW_PAD,
            rect.height(),
        );
        let name = words::day(cx.lang, day, cx.wall.local.date());
        ui.scroll_area(
            LIST,
            rect,
            &name,
            &mut self.scroll,
            length,
            |ui, content| {
                for (index, item) in items.iter().enumerate() {
                    let top = content.top() + index as f32 * height;
                    let row = Rect::new(content.left(), top, content.width(), height);
                    draw_event(ui, row, cx, index, item, join == Some(index))?;
                }
                Ok(())
            },
        )
    }

    /// Scrolls to the row the keyboard comes to.
    fn follow_keyboard(&mut self, ui: &Ui<'_>, rows: usize, join: Option<usize>, height: f32) {
        let has_keyboard = |id: Id| ui.pointing(id).ring;
        let on_join = || join.filter(|_| has_keyboard(JOIN));
        let row = (0..rows).find(|index| has_keyboard(event_id(*index)));
        let focused = row.or_else(on_join);
        if focused != self.focused
            && let Some(index) = focused
        {
            let (top, env) = (index as f32 * height, ui.env());
            self.scroll.reveal(top, top + height, env.now, env.pace);
        }
        self.focused = focused;
    }
}

/// One event: a slim bar in the colour of its calendar, its title, when
/// and where, and at the end how long until it starts or the way in.
fn draw_event(
    ui: &mut Ui<'_>,
    rect: Rect,
    cx: &Context<'_>,
    index: usize,
    item: &Item<'_, '_>,
    is_open: bool,
) -> Result<()> {
    let lang = cx.lang;
    let event = item.entry.event;
    let title = match event.summary.trim() {
        "" => Text::EventUntitled.get(lang),
        title => title,
    };
    let under = words::facts(&[&words::hours(lang, item), &event.location]);
    let countdown = words::countdown(lang, item, cx.wall.instant());
    let join = Text::MeetingJoin.get(lang);
    let end = if is_open {
        ui.button_width(join)?
    } else if countdown.is_empty() {
        0.0
    } else {
        text::width(ui, &countdown, CAPTION.tabular())?
    };
    let past = item.phase == Phase::Past;
    let left = if past { DOT_PAST } else { 1.0 };
    let painter = ui.painter();
    let slots = painter.translucent(rect, left, || {
        let row = Row::new(title).subtitle(&under).leading(BAR).trailing(end);
        let slots = ui.row(event_id(index), rect, row)?;
        draw_bar(ui, slots.leading, item);
        Ok(slots)
    })?;
    if is_open {
        let service = join::find(event).map_or("", |link| link.service().label(lang));
        let place = slots.trailing;
        let top = place.top() + (place.height() - CONTROL) / 2.0;
        let button = Rect::new(place.left(), top, place.width(), CONTROL);
        let label = Button::new(join).primary().detail(service);
        return ui.button(JOIN, button, label);
    }
    if !countdown.is_empty() {
        let line = text::line(ui, CAPTION);
        let place = slots.trailing;
        let top = place.top() + (place.height() - line) / 2.0;
        let label = Label::new(&countdown)
            .style(CAPTION.tabular())
            .tone(Tone::Secondary)
            .trailing()
            .id(event_id(index).child("countdown"));
        ui.label(Rect::new(place.left(), top, place.width(), line), label)?;
    }
    Ok(())
}

/// The bar of an event. While the event goes on it fills from the top.
fn draw_bar(ui: &Ui<'_>, place: Rect, item: &Item<'_, '_>) {
    let color = calendar::colour(item.entry.colour);
    let bar = Rect::new(
        place.left(),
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

/// A day with nothing on it.
fn nothing(ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>, day: Date) -> Result<()> {
    let sentence = if day == cx.wall.local.date() {
        Text::CalendarNothingToday
    } else {
        Text::CalendarNothingThatDay
    };
    let status = Status::empty(sentence.get(cx.lang), "").icon(Icon::CalendarCheck, Tone::Tertiary);
    state(ui, rect, status)
}

/// A state in the middle of the zone. Under the largest text a sentence
/// that wraps would be higher than the zone: there it is one line.
fn state(ui: &mut Ui<'_>, rect: Rect, status: Status<'_>) -> Result<()> {
    let line = text::line(ui, BODY);
    if rect.height() >= STATE_LINES * line {
        return ui.status(STATE, rect, status);
    }
    let place = rect.centered(Size::new(rect.width(), line));
    let label = Label::new(status.title).style(BODY.strong()).centered();
    ui.label(place, label.id(STATE)).map(|_| ())
}

/// The days are still being worked out, or fetched.
pub(super) fn loading(ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>) -> Result<()> {
    state(
        ui,
        rect,
        Status::loading(Text::CalendarLoading.get(cx.lang)),
    )
}
