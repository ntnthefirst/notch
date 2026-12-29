//! Simple repeats: `dagelijks`, `every weekday`, `elke maandag`,
//! `every monday and wednesday`, `elke 2 weken`, `every other friday`,
//! `maandelijks`, `yearly`.

use super::found::{DayPart, Found};
use super::tokens::Line;
use super::words;
use crate::calendar::date::Weekday;
use crate::calendar::limits::MAX_ENTRY_INTERVAL;
use crate::calendar::rrule::{Frequency, Rule, WeekdayNum};

/// Marks between the days of `elke maandag, woensdag & vrijdag`.
const BETWEEN_DAYS: [char; 3] = [',', '&', '+'];
const WORKDAYS: [Weekday; 5] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
];

/// A repeat at a position.
pub(super) fn at(line: &Line, at: usize) -> Option<(Found, usize)> {
    let word = line.word(at)?;
    if let Some(frequency) = words::adverb(word) {
        return Some((found(Rule::new(frequency), None), at + 1));
    }
    if words::WORKDAYS.contains(&word) {
        return Some((found(on_days(&WORKDAYS, 1), None), at + 1));
    }
    if !words::EVERY.contains(&word) {
        return None;
    }
    every(line, at + 1)
}

fn found(rule: Rule, part: Option<DayPart>) -> Found {
    Found::Repeat { rule, part }
}

fn on_days(days: &[Weekday], interval: u32) -> Rule {
    let mut rule = Rule::new(Frequency::Weekly);
    rule.interval = interval;
    for day in days {
        let day = WeekdayNum::every(*day);
        if !rule.by_day.contains(&day) {
            rule.by_day.push(day);
        }
    }
    rule
}

/// What follows `elke` or `every`: a period, maybe counted, or one or
/// more days of the week.
fn every(line: &Line, at: usize) -> Option<(Found, usize)> {
    let (interval, at) = if line.is_word(at, words::OTHER) {
        (2, at + 1)
    } else if let Some(count) = line.number(at) {
        (count, at + 1)
    } else {
        (1, at)
    };
    if !(1..=MAX_ENTRY_INTERVAL).contains(&interval) {
        return None;
    }
    let word = line.word(at)?;
    if let Some(frequency) = words::period(word) {
        let mut rule = Rule::new(frequency);
        rule.interval = interval;
        return Some((found(rule, None), at + 1));
    }
    if words::WORKDAY.contains(&word) {
        return (interval == 1).then(|| (found(on_days(&WORKDAYS, 1), None), at + 1));
    }
    let (first, mut part) = words::weekday_and_part(word)?;
    let mut days = vec![first];
    let mut next = at + 1;
    while days.len() < Weekday::ALL.len()
        && (line.is_word(next, words::AND) || line.is_mark(next, &BETWEEN_DAYS))
        && let Some(more) = line.word(next + 1).and_then(words::weekday)
    {
        days.push(more);
        next += 2;
    }
    // "every friday evening"
    if part.is_none()
        && let Some(spoken) = line.word(next).and_then(words::part)
    {
        part = Some(spoken);
        next += 1;
    }
    Some((found(on_days(&days, interval), part), next))
}
