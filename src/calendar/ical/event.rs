//! Builds an event, and the reminders inside it, from the lines of a
//! `VEVENT`.

use super::line::ContentLine;
use super::{recur, value};
use crate::calendar::date::{Date, Span};
use crate::calendar::event::{Event, EventTime, Recurrence, Reminder, Status, When, ZonedTime};
use crate::calendar::limits::{
    MAX_DESCRIPTION_CHARS, MAX_ID_CHARS, MAX_RECURRENCE_DATES, MAX_REMINDERS, MAX_TITLE_CHARS,
};
use crate::calendar::rrule::Rule;

const SECONDS_PER_DAY: i64 = 86_400;

/// What an event said about repeating.
#[derive(Default)]
enum Repeat {
    #[default]
    No,
    Rule(Rule),
    /// A rule the engine cannot follow.
    NotUnderstood,
}

#[derive(Default)]
pub(super) struct EventBuilder {
    uid: String,
    summary: String,
    location: String,
    description: String,
    url: String,
    start: Option<When>,
    end: Option<When>,
    duration: Option<Span>,
    repeat: Repeat,
    extra: Vec<When>,
    excluded: Vec<When>,
    recurrence_id: Option<When>,
    status: Status,
    transparent: bool,
    sequence: u32,
    reminders: Vec<Reminder>,
}

/// An event as built, and whether its repeat rule had to be left out.
pub(super) struct Built {
    pub event: Event,
    pub rule_left_out: bool,
}

impl EventBuilder {
    /// Takes in one property line. Lines it has no use for are ignored.
    pub(super) fn property(&mut self, line: &ContentLine) {
        let zone = line.parameter("TZID");
        match line.name.to_ascii_uppercase().as_str() {
            "UID" => self.uid = value::text(line.value, MAX_ID_CHARS),
            "SUMMARY" => self.summary = value::text(line.value, MAX_TITLE_CHARS),
            "LOCATION" => self.location = value::text(line.value, MAX_TITLE_CHARS),
            "DESCRIPTION" => self.description = value::text(line.value, MAX_DESCRIPTION_CHARS),
            "URL" => self.url = value::text(line.value, MAX_ID_CHARS),
            "DTSTART" => self.start = value::when(line.value, zone),
            "DTEND" => self.end = value::when(line.value, zone),
            "DURATION" => self.duration = value::duration(line.value),
            "RECURRENCE-ID" => self.recurrence_id = value::when(line.value, zone),
            "RRULE" => {
                self.repeat = recur::rule(line.value).map_or(Repeat::NotUnderstood, Repeat::Rule);
            }
            "RDATE" => add_dates(&mut self.extra, line.value, zone),
            "EXDATE" => add_dates(&mut self.excluded, line.value, zone),
            "STATUS" => self.status = status(line.value),
            "TRANSP" => self.transparent = line.value.trim().eq_ignore_ascii_case("TRANSPARENT"),
            "SEQUENCE" => self.sequence = line.value.trim().parse().unwrap_or(0),
            _ => {}
        }
    }

    pub(super) fn reminder(&mut self, reminder: Reminder) {
        if self.reminders.len() < MAX_REMINDERS {
            self.reminders.push(reminder);
        }
    }

    /// The finished event, or `None` when it has no usable start.
    pub(super) fn finish(self) -> Option<Built> {
        let time = match self.start? {
            When::Day(start) => all_day(start, self.end, self.duration),
            When::Time(start) => timed(start, self.end, self.duration),
        };
        let (rule, rule_left_out) = match self.repeat {
            Repeat::No => (None, false),
            Repeat::Rule(rule) => (Some(rule), false),
            Repeat::NotUnderstood => (None, true),
        };
        let event = Event {
            uid: self.uid,
            summary: self.summary,
            location: self.location,
            description: self.description,
            url: self.url,
            time,
            recurrence: Recurrence {
                rule,
                extra: self.extra,
                excluded: self.excluded,
            },
            recurrence_id: self.recurrence_id,
            status: self.status,
            transparent: self.transparent,
            sequence: self.sequence,
            reminders: self.reminders,
        };
        Some(Built {
            event,
            rule_left_out,
        })
    }
}

/// Whole days. Without a usable end the event lasts one day.
fn all_day(start: Date, end: Option<When>, duration: Option<Span>) -> EventTime {
    let end = match end {
        Some(When::Day(end)) => Some(end),
        Some(When::Time(end)) => Some(end.local.date()),
        None => duration.map(|length| start.add_days(length.as_seconds() / SECONDS_PER_DAY)),
    };
    let next_day = start.add_days(1);
    EventTime::AllDay {
        start,
        end: end.filter(|end| *end > start).unwrap_or(next_day),
    }
}

/// A timed event. Without a usable end it ends when it starts.
fn timed(start: ZonedTime, end: Option<When>, duration: Option<Span>) -> EventTime {
    let end = match end {
        Some(When::Time(end)) => Some(end),
        Some(When::Day(day)) => Some(ZonedTime {
            local: day.midnight(),
            zone: start.zone.clone(),
        }),
        None => duration.map(|length| ZonedTime {
            local: start.local.plus(length),
            zone: start.zone.clone(),
        }),
    };
    // An end before the start on the same clock is a mistake in the feed.
    // Across two zones only the zone data can tell, later on.
    let backwards = |end: &ZonedTime| end.zone == start.zone && end.local < start.local;
    let end = end
        .filter(|end| !backwards(end))
        .unwrap_or_else(|| start.clone());
    EventTime::Timed { start, end }
}

/// Adds the dates of an `RDATE` or `EXDATE` line: a comma-separated list. A
/// period, written `start/end`, counts as its start.
fn add_dates(dates: &mut Vec<When>, raw: &str, zone: Option<&str>) {
    let room = MAX_RECURRENCE_DATES.saturating_sub(dates.len());
    dates.extend(
        raw.split(',')
            .filter_map(|item| value::when(item.split('/').next()?, zone))
            .take(room),
    );
}

fn status(raw: &str) -> Status {
    match raw.trim().to_ascii_uppercase().as_str() {
        "CANCELLED" => Status::Cancelled,
        "TENTATIVE" => Status::Tentative,
        _ => Status::Confirmed,
    }
}

/// Collects the lines of a `VALARM`.
#[derive(Default)]
pub(super) struct AlarmBuilder {
    trigger: Option<Reminder>,
    /// Alarms that send mail or do nothing are not reminders for the user.
    silent: bool,
}

impl AlarmBuilder {
    pub(super) fn property(&mut self, line: &ContentLine) {
        if line.is("TRIGGER") {
            self.trigger = trigger(line);
        } else if line.is("ACTION") {
            let action = line.value.trim();
            self.silent = ["NONE", "EMAIL", "PROCEDURE"]
                .iter()
                .any(|silent| action.eq_ignore_ascii_case(silent));
        }
    }

    pub(super) fn finish(self) -> Option<Reminder> {
        self.trigger.filter(|_| !self.silent)
    }
}

fn trigger(line: &ContentLine) -> Option<Reminder> {
    if let Some(offset) = value::duration(line.value) {
        let from_end = line
            .parameter("RELATED")
            .is_some_and(|related| related.eq_ignore_ascii_case("END"));
        return Some(Reminder::Relative { offset, from_end });
    }
    value::instant(line.value).map(Reminder::At)
}
