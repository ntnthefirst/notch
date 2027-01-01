//! Decides which finds count and turns them into a draft.
//!
//! The first day, time, length, repeat and place on a line count. A second
//! one, and anything that does not fit what was already found, stays in the
//! title, so nothing is read into the line that the preview does not show.

use super::clock::{clock_time, written_half};
use super::found::{Amount, Candidate, ClockTime, DayPart, Found};
use super::length::within_bounds;
use super::tokens::Line;
use super::{Context, Part, PartKind, Reading, place};
use crate::calendar::date::{Date, DateTime, Span, Time};
use crate::calendar::event::{EventTime, Task, ZonedTime};
use crate::calendar::limits::ENTRY_DEFAULT_MINUTES;
use crate::calendar::rrule::{Frequency, Rule};
use crate::calendar::store::Draft;

const MINUTES_PER_HOUR: u32 = 60;
const DAYS_PER_WEEK: i64 = 7;
/// Marks that are left behind where something was taken out of the title.
const LEFT_BEHIND: [char; 6] = [',', ';', ':', '-', '\u{2013}', '\u{2014}'];
const BRACKETS: [char; 2] = ['(', ')'];

/// The finds that count.
struct Chosen<'a> {
    day: Option<&'a Candidate>,
    time: Option<&'a Candidate>,
    length: Option<&'a Candidate>,
    offset: Option<&'a Candidate>,
    repeat: Option<&'a Candidate>,
}

pub(super) fn reading(
    text: &str,
    line: &Line,
    found: &[Candidate],
    context: &Context,
    as_task: bool,
) -> Reading {
    let mut chosen = Chosen::pick(found);
    if as_task {
        // A to-do does not repeat or last: what says so stays in the title.
        (chosen.repeat, chosen.length) = (None, None);
    }
    let time = chosen.timing(context);
    let mut draft = Draft::new("", time);
    draft.rule = chosen.rule().cloned();
    if as_task {
        draft.task = Some(Task::Open);
        if let EventTime::Timed { start, end } = &mut draft.time {
            *end = start.clone();
        }
    }

    let mut taken = vec![false; line.len()];
    let mut parts = Vec::new();
    for (kind, candidate) in chosen.used() {
        if let Some(tokens) = taken.get_mut(candidate.tokens.clone()) {
            tokens.fill(true);
        }
        parts.push(Part {
            kind,
            range: line.bytes(candidate.tokens.clone()),
        });
    }
    if let Some(place) = place::find(line, &taken) {
        draft.location = text
            .get(line.bytes(place.name))
            .unwrap_or_default()
            .to_owned();
        parts.push(Part {
            kind: PartKind::Place,
            range: line.bytes(place.whole),
        });
    }
    parts.sort_by_key(|part| part.range.start);
    draft.summary = title(text, &parts);
    Reading { draft, parts }
}

impl<'a> Chosen<'a> {
    fn pick(found: &'a [Candidate]) -> Self {
        let first = |fits: fn(&Found) -> bool| found.iter().find(|one| fits(&one.found));
        let day = first(|found| matches!(found, Found::Day { .. }));
        let clock = first(|found| matches!(found, Found::Clock { .. }));
        let time = clock.or_else(|| first(|found| hour_of_day(found).is_some()));
        // "14u 2u": once there is a time, more hours are a length.
        let more_hours = found.iter().find(|one| {
            let unused = !time.is_some_and(|time| std::ptr::eq(time, *one));
            unused && time.is_some() && hours_length(&one.found).is_some()
        });
        let offset = first(|found| matches!(found, Found::Offset(_)));
        Self {
            day,
            time,
            length: first(|found| matches!(found, Found::Length(_))).or(more_hours),
            offset: offset.filter(|_| day.is_none() && time.is_none()),
            repeat: first(|found| matches!(found, Found::Repeat { .. })),
        }
    }

    /// The finds that made it into the draft, with what they are.
    fn used(&self) -> impl Iterator<Item = (PartKind, &'a Candidate)> {
        let offset_kind = match self.offset.map(|offset| &offset.found) {
            Some(Found::Offset(Amount::Days(_))) => PartKind::Date,
            _ => PartKind::Time,
        };
        [
            (PartKind::Date, self.day),
            (PartKind::Time, self.time),
            (PartKind::Length, self.length),
            (offset_kind, self.offset),
            (PartKind::Repeat, self.repeat),
        ]
        .into_iter()
        .filter_map(|(kind, candidate)| Some((kind, candidate?)))
    }

    fn rule(&self) -> Option<&'a Rule> {
        match &self.repeat?.found {
            Found::Repeat { rule, .. } => Some(rule),
            _ => None,
        }
    }

    /// The part of the day the line names, with the day or with the repeat.
    fn part(&self) -> Option<DayPart> {
        [self.day, self.repeat]
            .into_iter()
            .flatten()
            .find_map(|candidate| match &candidate.found {
                Found::Day { part, .. } | Found::Repeat { part, .. } => *part,
                _ => None,
            })
    }

    /// The length the line gives. More hours after a time are a length
    /// only when they cannot be the end of a span instead: the `2u` of
    /// `14u 2u`, not the `16u` of `14u 16u`.
    fn length(&mut self, start: Option<Time>) -> Option<Amount> {
        match &self.length?.found {
            Found::Length(amount) => Some(*amount),
            hours => {
                let as_time = hour_of_day(hours).and_then(|clock| clock.settle(None));
                if as_time.zip(start).is_some_and(|(end, start)| end > start) {
                    self.length = None;
                }
                self.length.and_then(|_| hours_length(hours))
            }
        }
    }

    /// The day and the time the line gives for the start, and the end of
    /// a span.
    fn start(&self, context: &Context) -> Start {
        let part = self.part();
        let (clock, end) = match self.time.map(|time| &time.found) {
            Some(Found::Clock { start, end }) => (Some(*start), *end),
            Some(found) => (hour_of_day(found), None),
            None => (None, None),
        };
        let mut start = Start {
            day: match self.day.map(|day| &day.found) {
                Some(Found::Day { day, .. }) => Some(*day),
                _ => None,
            },
            time: clock.and_then(|clock| clock.settle(part)),
            end,
        };
        match self.offset.map(|offset| &offset.found) {
            Some(Found::Offset(Amount::Days(days))) => {
                start.day = Some(context.now.date().add_days(i64::from(*days)));
            }
            Some(Found::Offset(amount)) => {
                let then = whole_minute(context.now).plus(amount.span());
                (start.day, start.time) = (Some(then.date()), Some(then.time()));
            }
            _ => {}
        }
        start
    }

    /// When the event takes place. A length that cannot apply, such as
    /// minutes for an event without a time, is dropped from the finds.
    fn timing(&mut self, context: &Context) -> EventTime {
        let Start { day, time, end } = self.start(context);
        let day = day.unwrap_or_else(|| first_day(context, time, self.rule()));
        let length = self.length(time);
        let Some(time) = time else {
            let days = match length {
                Some(Amount::Days(days)) => i64::from(days),
                _ => {
                    self.length = None;
                    1
                }
            };
            return EventTime::AllDay {
                start: day,
                end: day.add_days(days),
            };
        };
        let start = day.at(time);
        let end = match (end, length) {
            (Some(end), _) => {
                self.length = None;
                end_after(start, end)
            }
            (None, Some(length)) => start.plus(length.span()),
            (None, None) => start.plus(Span::minutes(ENTRY_DEFAULT_MINUTES)),
        };
        let zoned = |local: DateTime| ZonedTime {
            local,
            zone: context.zone.clone(),
        };
        EventTime::Timed {
            start: zoned(start),
            end: zoned(end),
        }
    }
}

/// Where the line puts the start of the event.
struct Start {
    day: Option<Date>,
    time: Option<Time>,
    end: Option<ClockTime>,
}

/// `2u` or `14u30` as a time of day, when a clock can show it.
fn hour_of_day(found: &Found) -> Option<ClockTime> {
    match found {
        Found::Hours { hours, minutes } => clock_time(*hours, *minutes, written_half(*hours)),
        _ => None,
    }
}

/// `2u` or `1u30` as a length.
fn hours_length(found: &Found) -> Option<Amount> {
    match found {
        Found::Hours { hours, minutes } => {
            let total = hours.checked_mul(MINUTES_PER_HOUR)?.checked_add(*minutes)?;
            Some(Amount::Minutes(total)).filter(|amount| within_bounds(*amount))
        }
        _ => None,
    }
}

fn whole_minute(now: DateTime) -> DateTime {
    let time = Time::new(now.time().hour(), now.time().minute(), 0);
    now.date().at(time.unwrap_or(Time::MIDNIGHT))
}

/// The day of an event the line gives no day for: today, or the first day
/// after it on which the event can still start.
fn first_day(context: &Context, start: Option<Time>, rule: Option<&Rule>) -> Date {
    let today = context.now.date();
    let passed = i64::from(start.is_some_and(|start| start <= context.now.time()));
    match rule {
        Some(rule) if !rule.by_day.is_empty() => (passed..passed + DAYS_PER_WEEK)
            .map(|ahead| today.add_days(ahead))
            .find(|day| rule.by_day.iter().any(|by| by.weekday == day.weekday()))
            .unwrap_or(today),
        // A month or a year from now is no place to start: the first
        // time is today, even when its hour has gone by.
        Some(rule) if rule.frequency != Frequency::Daily => today,
        _ => today.add_days(passed),
    }
}

/// The end of a span: the first reading of what was written that comes
/// after the start, and otherwise that time on the next day.
fn end_after(start: DateTime, end: ClockTime) -> DateTime {
    let mut readings = end.readings();
    let Some(earliest) = readings.next() else {
        return start;
    };
    let later = std::iter::once(earliest)
        .chain(readings)
        .find(|time| *time > start.time());
    match later {
        Some(time) => start.date().at(time),
        None => start.date().add_days(1).at(earliest),
    }
}

/// What is left of the line once everything understood is taken out.
fn title(text: &str, parts: &[Part]) -> String {
    let mut rest = String::new();
    let mut at = 0;
    for part in parts {
        rest.push_str(text.get(at..part.range.start).unwrap_or_default());
        rest.push(' ');
        at = part.range.end;
    }
    rest.push_str(text.get(at..).unwrap_or_default());
    let is_mark = |mark: char| LEFT_BEHIND.contains(&mark) || BRACKETS.contains(&mark);
    let words: Vec<&str> = rest
        .split_whitespace()
        .filter(|word| !word.chars().all(is_mark))
        .collect();
    words.join(" ").trim_matches(LEFT_BEHIND).trim().to_owned()
}
