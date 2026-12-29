//! Builds a rule zone from the lines of a `VTIMEZONE`.
//!
//! A definition that cannot be followed completely is dropped as a whole:
//! half a zone would put events an hour off for part of the year, while a
//! missing one still has the zones of the system to fall back on.

use super::line::ContentLine;
use super::{recur, value};
use crate::calendar::date::DateTime;
use crate::calendar::event::When;
use crate::calendar::limits::{MAX_OBSERVANCES, MAX_RECURRENCE_DATES};
use crate::calendar::rrule::{End, Frequency, Rule, Until};
use crate::calendar::zone::{DayRule, Observance, Repeat, RuleZone, UtcOffset};

const DAYS_PER_WEEK: usize = 7;

#[derive(Default)]
pub(super) struct ZoneBuilder {
    id: Option<String>,
    observances: Vec<Observance>,
    broken: bool,
}

impl ZoneBuilder {
    pub(super) fn property(&mut self, line: &ContentLine) {
        if line.is("TZID") {
            self.id = Some(value::zone_name(line.value)).filter(|id| !id.is_empty());
        }
    }

    /// Takes in a finished `STANDARD` or `DAYLIGHT` part.
    pub(super) fn observance(&mut self, part: ObservanceBuilder) {
        match part.finish() {
            Some(observance) if self.observances.len() < MAX_OBSERVANCES => {
                self.observances.push(observance);
            }
            _ => self.broken = true,
        }
    }

    /// The zone and its name, or `None` when the definition is unusable.
    pub(super) fn finish(self) -> Option<(String, RuleZone)> {
        if self.broken {
            return None;
        }
        Some((self.id?, RuleZone::new(self.observances)?))
    }
}

#[derive(Default)]
pub(super) struct ObservanceBuilder {
    start: Option<DateTime>,
    from: Option<UtcOffset>,
    to: Option<UtcOffset>,
    rule: Option<Rule>,
    dates: Vec<DateTime>,
    broken: bool,
}

impl ObservanceBuilder {
    pub(super) fn property(&mut self, line: &ContentLine) {
        match line.name.to_ascii_uppercase().as_str() {
            "DTSTART" => self.start = reading(line.value),
            "TZOFFSETFROM" => self.from = value::utc_offset(line.value),
            "TZOFFSETTO" => self.to = value::utc_offset(line.value),
            "RRULE" => {
                self.rule = recur::rule(line.value);
                self.broken |= self.rule.is_none();
            }
            "RDATE" => {
                let room = MAX_RECURRENCE_DATES.saturating_sub(self.dates.len());
                self.dates
                    .extend(line.value.split(',').filter_map(reading).take(room));
            }
            _ => {}
        }
    }

    fn finish(self) -> Option<Observance> {
        if self.broken {
            return None;
        }
        let first = self.start?;
        let from = self.from?;
        let repeat = match &self.rule {
            Some(rule) => yearly(rule, first, from)?,
            None if self.dates.is_empty() => Repeat::Once,
            None => Repeat::Dates(self.dates),
        };
        Some(Observance {
            first,
            from,
            to: self.to?,
            repeat,
        })
    }
}

/// A reading of the zone's own clock, which is how every time in a zone
/// definition is written.
fn reading(raw: &str) -> Option<DateTime> {
    match value::when(raw, None)? {
        When::Day(day) => Some(day.midnight()),
        When::Time(time) => Some(time.local),
    }
}

/// Turns the rule of an observance into a yearly repeat. Zone definitions
/// only ever say "every year, in this month, on such a day"; anything else
/// is not followed.
fn yearly(rule: &Rule, first: DateTime, from: UtcOffset) -> Option<Repeat> {
    let simple =
        rule.frequency == Frequency::Yearly && rule.interval == 1 && rule.by_set_pos.is_empty();
    let month = match rule.by_month.as_slice() {
        [] => first.date().month(),
        [month] => *month,
        _ => return None,
    };
    let until = match rule.end {
        End::Never => None,
        End::Until(Until::Utc(instant)) => Some(instant),
        End::Until(Until::Local(reading)) => Some(from.instant(reading)),
        End::Until(Until::Day(day)) => Some(from.instant(day.add_days(1).midnight())),
        End::Count(_) => return None,
    };
    simple.then_some(Repeat::Yearly {
        month,
        day: day_rule(rule, first)?,
        until,
    })
}

fn day_rule(rule: &Rule, first: DateTime) -> Option<DayRule> {
    match (rule.by_day.as_slice(), rule.by_month_day.as_slice()) {
        ([], []) => i8::try_from(first.date().day()).ok().map(DayRule::MonthDay),
        ([], [day]) => Some(DayRule::MonthDay(*day)),
        ([by], []) if by.nth != 0 => Some(DayRule::Nth(by.nth, by.weekday)),
        // Seven month days in a row with a weekday, as in "8,9,...,14" and
        // Sunday, is how older programs write "the second Sunday".
        ([by], days) if by.nth == 0 && days.len() == DAYS_PER_WEEK => {
            let earliest = *days.iter().min()?;
            let in_a_row = (earliest..=earliest.checked_add(6)?).all(|day| days.contains(&day));
            let earliest = u8::try_from(earliest).ok()?;
            in_a_row.then_some(DayRule::OnOrAfter(earliest, by.weekday))
        }
        _ => None,
    }
}
