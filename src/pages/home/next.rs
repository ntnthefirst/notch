//! What is next in the calendar, under the week strip of the home page:
//! the two events nearest to now, or the one sentence that says why
//! there are none.

use super::super::context::{CalendarState, Context};
use super::super::format;
use super::super::layout::{Row, stack};
use super::super::smart::Showing;
use super::super::text;
use super::HOME;
use crate::calendar::agenda::{Agenda, Entry};
use crate::calendar::date::{Date, Timestamp};
use crate::calendar::event::Status as EventStatus;
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::pages::regional::Regional;
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::calendar;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};
use crate::theme::home::{BAR, BAR_GAP, EVENT_GAP, EVENTS, NOTE_GAP, NOTE_LINES, NOTE_MARK};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Id, Label, Role, Tone, Ui};

pub(super) const EVENT: Id = HOME.child("event");
const NOTE: Id = HOME.child("calendar-note");

/// The events to show at `now`: those with a time that have not ended,
/// in the order they start, and after them what fills today as a whole.
/// The one the tile is about, `told`, is left out while there are others.
pub(super) fn upcoming<'a>(
    agenda: &'a Agenda<'a>,
    now: Timestamp,
    told: Option<&Entry<'_>>,
) -> Vec<&'a Entry<'a>> {
    let live = |entry: &&Entry<'_>| {
        entry.event.status != EventStatus::Cancelled && entry.event.task.is_none()
    };
    let timed = agenda
        .entries()
        .iter()
        .filter(live)
        .filter(|entry| !entry.all_day && entry.end > now);
    let whole_days = agenda
        .entries()
        .iter()
        .filter(live)
        .filter(|entry| entry.all_day && entry.start <= now && entry.end > now);
    let mut events: Vec<_> = timed.chain(whole_days).take(EVENTS + 1).collect();
    let is_told = |entry: &Entry<'_>| {
        told.is_some_and(|told| entry.start == told.start && entry.event.uid == told.event.uid)
    };
    if events.len() > 1 {
        events.retain(|entry| !is_told(entry));
    }
    events.truncate(EVENTS);
    events
}

/// The line under the title of an event: when it is, and where. The
/// first event that is still to start today says how long until then.
pub(super) fn when(
    lang: Lang,
    regional: Regional,
    entry: &Entry<'_>,
    now: Timestamp,
    today: Date,
    first: bool,
) -> String {
    let starts = entry.local_start;
    let mut line = if entry.all_day {
        Text::TimeAllDay.get(lang).to_owned()
    } else if entry.start <= now {
        let until = format::clock(regional, entry.local_end.time());
        let (now_word, until_word) = (Text::TimeNow.get(lang), Text::TimeUntil.get(lang));
        format!("{now_word} \u{b7} {until_word} {until}")
    } else if starts.date() != today {
        format::start(lang, regional, starts, today)
    } else {
        let span = format::time_span(regional, starts.time(), entry.local_end.time());
        if first {
            let wait = format::starts_in(lang, entry.start.since(now).as_seconds());
            format!("{wait} \u{b7} {span}")
        } else {
            span
        }
    };
    let place = entry.event.location.trim();
    if !place.is_empty() {
        line.push_str(" \u{b7} ");
        line.push_str(place);
    }
    line
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    rest: Rect,
    cx: &Context<'_>,
    beside: Option<&Showing<'_>>,
) -> Result<()> {
    let lang = cx.lang;
    match cx.models.calendar {
        CalendarState::None => {
            let note = Note {
                mark: Some((Icon::Calendar, Tone::Tertiary)),
                title: Text::CalendarNone.get(lang),
                detail: Text::CalendarNoneHint.get(lang),
            };
            note.draw(ui, rest)
        }
        CalendarState::Loading => {
            let title = Text::CalendarLoading.get(lang);
            let (mark, words) = note_parts(ui, rest);
            ui.progress_ring(NOTE.child("busy"), mark, title, None)?;
            let label = Label::new(title).tone(Tone::Secondary).id(NOTE);
            ui.label(first_line(ui, words), label)?;
            Ok(())
        }
        CalendarState::Ready { agenda, failure } => {
            let sentence = failure.map(|failure| failure.sentence(lang));
            let told = match beside {
                Some(Showing::Meeting(meeting)) => Some(meeting.entry),
                _ => None,
            };
            let events = upcoming(agenda, cx.wall.instant(), told);
            ready(ui, rest, cx, &events, sentence)
        }
    }
}

fn ready(
    ui: &mut Ui<'_>,
    rest: Rect,
    cx: &Context<'_>,
    events: &[&Entry<'_>],
    failure: Option<&str>,
) -> Result<()> {
    let now = cx.wall.instant();
    let today = cx.wall.local.date();
    let warning = failure.map(|sentence| Note {
        mark: Some((Icon::Warning, Tone::Warning)),
        title: "",
        detail: sentence,
    });
    if events.is_empty() {
        let nothing = Note {
            mark: Some((Icon::CalendarCheck, Tone::Tertiary)),
            title: Text::CalendarNothingThisWeek.get(cx.lang),
            detail: "",
        };
        return warning.unwrap_or(nothing).draw(ui, rest);
    }
    let event = text::line(ui, BODY) + text::line(ui, CAPTION);
    let note = warning.as_ref().map_or(Row::NONE, |note| {
        Row::new(note.height(ui, rest.width()), EVENT_GAP, 1)
    });
    // The first event always shows. A warning goes before a second
    // event: that the calendar is old matters more than what is later.
    let second = if events.len() > 1 {
        Row::new(event, EVENT_GAP, 2)
    } else {
        Row::NONE
    };
    let [first, second, note] = stack(rest, [Row::new(event, 0.0, 0), second, note]);
    for (index, rect) in [first, second].into_iter().enumerate() {
        if let (Some(rect), Some(entry)) = (rect, events.get(index)) {
            let line = when(cx.lang, cx.regional, entry, now, today, index == 0);
            draw_event(ui, rect, index, entry, &line)?;
        }
    }
    if let (Some(rect), Some(warning)) = (note, warning) {
        warning.draw(ui, rect)?;
    }
    if events.iter().any(|entry| !entry.all_day) {
        // Countdown and "now" are told to the minute.
        ui.wake_at(cx.next_tick(MINUTE_MS));
        let first = events[0];
        let wait = first.start.since(now).as_seconds();
        if wait > 0 {
            // The event starts between two minutes of the clock.
            let into = (cx.wall.unix_ms % SECOND_MS) as f64 / SECOND_MS as f64;
            ui.wake_at(cx.env.now + wait as f64 - into);
        }
    }
    Ok(())
}

/// One event: a slim bar in the colour of its calendar, its title, and
/// under it when and where.
fn draw_event(
    ui: &mut Ui<'_>,
    rect: Rect,
    index: usize,
    entry: &Entry<'_>,
    when: &str,
) -> Result<()> {
    let id = EVENT.item(index as u64);
    let title = entry.event.summary.as_str();
    ui.group(id, Role::Group, rect, title, |ui| {
        let bar = ui.snap_rect(Rect::new(rect.left(), rect.top(), BAR, rect.height()));
        ui.painter().fill_rounded(
            bar,
            BAR / 2.0,
            calendar::colour_on(ui.palette(), entry.colour),
        );
        let (_, words) = rect.split_left(BAR, BAR_GAP);
        let (top, bottom) = words.split_top(text::line(ui, BODY), 0.0);
        let label = Label::new(title).style(BODY.strong()).id(id.child("title"));
        ui.label(top, label)?;
        let label = Label::new(when)
            .style(CAPTION.tabular())
            .tone(Tone::Secondary)
            .id(id.child("when"));
        ui.label(bottom, label)?;
        Ok(())
    })
}

/// The square for the mark of a note at the start of `rect`, level with
/// its first line, and the room for its words.
fn note_parts(ui: &Ui<'_>, rect: Rect) -> (Rect, Rect) {
    let (mark, words) = rect.split_left(NOTE_MARK, NOTE_GAP);
    let line = Rect::new(mark.left(), mark.top(), NOTE_MARK, text::line(ui, BODY));
    (line.centered(Size::new(NOTE_MARK, NOTE_MARK)), words)
}

fn first_line(ui: &Ui<'_>, words: Rect) -> Rect {
    let height = text::line(ui, BODY).min(words.height());
    Rect::new(words.left(), words.top(), words.width(), height)
}

/// A sentence in the place of the events: an icon, a few words, and a
/// second sentence in small print.
struct Note<'t> {
    mark: Option<(Icon, Tone)>,
    title: &'t str,
    detail: &'t str,
}

impl Note<'_> {
    fn width_of_words(width: f32) -> f32 {
        (width - NOTE_MARK - NOTE_GAP).max(0.0)
    }

    fn detail_lines(&self, ui: &Ui<'_>, width: f32) -> Result<u32> {
        if self.detail.is_empty() {
            return Ok(0);
        }
        text::lines(
            ui,
            self.detail,
            CAPTION,
            Self::width_of_words(width),
            NOTE_LINES,
        )
    }

    /// How high the note is in a place of `width`. Never less than one
    /// line of body text: the mark stands on that.
    fn height(&self, ui: &Ui<'_>, width: f32) -> f32 {
        let title = if self.title.is_empty() {
            0.0
        } else {
            text::line(ui, BODY)
        };
        let lines = self.detail_lines(ui, width).unwrap_or(1);
        (title + lines as f32 * text::line(ui, CAPTION)).max(text::line(ui, BODY))
    }

    fn draw(&self, ui: &mut Ui<'_>, rect: Rect) -> Result<()> {
        let (mark, words) = note_parts(ui, rect);
        if let Some((icon, tone)) = self.mark {
            ui.icon(mark, icon, Style::Outline, tone)?;
        }
        let mut top = words.top();
        if !self.title.is_empty() {
            let label = Label::new(self.title).tone(Tone::Secondary).id(NOTE);
            ui.label(first_line(ui, words), label)?;
            top += text::line(ui, BODY);
        }
        let line = text::line(ui, CAPTION);
        let room = ((words.bottom() - top) / line).floor().max(0.0) as u32;
        let lines = self.detail_lines(ui, rect.width())?.min(room);
        if lines == 0 {
            return Ok(());
        }
        // Alone, small print stands in the middle of the line the mark
        // is on.
        let nudge = if self.title.is_empty() && lines == 1 {
            ((text::line(ui, BODY) - line) / 2.0).round()
        } else {
            0.0
        };
        let rect = Rect::new(
            words.left(),
            top + nudge,
            words.width(),
            lines as f32 * line,
        );
        let tone = if self.title.is_empty() {
            Tone::Secondary
        } else {
            Tone::Tertiary
        };
        let label = Label::new(self.detail)
            .style(CAPTION)
            .tone(tone)
            .lines(lines)
            .id(NOTE.child("detail"));
        ui.label(rect, label)?;
        Ok(())
    }
}
