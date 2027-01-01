//! Zones described by rules, the way an iCalendar `VTIMEZONE` does it: a
//! list of observances, each saying "from this moment on, and then every
//! year on such a day, the offset changes from A to B".

use super::{UtcOffset, Zones};
use crate::calendar::date::{Date, DateTime, Timestamp, Weekday};

/// A rule can name a day some years lack, such as 29 February. This many
/// years back always holds a year that has it.
const YEARS_TO_SEARCH: i32 = 8;

/// Which day of a month a yearly change falls on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayRule {
    /// A day counted from the start of the month, or from its end when
    /// negative: -1 is the last day.
    MonthDay(i8),
    /// The nth given weekday: 1 is the first, -1 the last.
    Nth(i8, Weekday),
    /// The first given weekday on or after a day of the month.
    OnOrAfter(u8, Weekday),
}

impl DayRule {
    /// The day this rule picks in a month, or `None` when that month has no
    /// such day.
    pub fn in_month(self, year: i32, month: u8) -> Option<Date> {
        let first = Date::new(year, month, 1)?;
        match self {
            Self::MonthDay(day) if day > 0 => first.with_day(day.unsigned_abs()),
            Self::MonthDay(day) => {
                let from_end = first.days_in_month().checked_sub(day.unsigned_abs())?;
                first.with_day(from_end.checked_add(1)?)
            }
            Self::Nth(nth, weekday) => Date::nth_weekday_of_month(year, month, weekday, nth),
            Self::OnOrAfter(day, weekday) => {
                let start = first.with_day(day)?;
                let wait = weekday.days_since(start.weekday());
                // A rule like "Sunday on or after the 30th" may run past the
                // end of the month, where it names no day.
                first.with_day(day.checked_add(wait)?)
            }
        }
    }
}

/// How an observance comes back after its first onset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Repeat {
    /// It never does.
    Once,
    /// Every year on a day of one month, at the time of day of the first
    /// onset. After `until` it stops.
    Yearly {
        month: u8,
        day: DayRule,
        until: Option<Timestamp>,
    },
    /// At these further clock readings, read like the first onset.
    Dates(Vec<DateTime>),
}

/// One rule of a zone: from each onset on, clocks run on `to`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observance {
    /// The first onset, as shown by a clock still running on `from`.
    pub first: DateTime,
    pub from: UtcOffset,
    pub to: UtcOffset,
    pub repeat: Repeat,
}

impl Observance {
    /// The latest onset at or before an instant, if there is one.
    fn latest_onset(&self, at: Timestamp) -> Option<Timestamp> {
        // Onsets are written as readings of a clock on `from`, so the
        // comparison is done on that clock.
        let clock = self.from.local(at);
        if clock < self.first {
            return None;
        }
        let onset = match &self.repeat {
            Repeat::Once => self.first,
            Repeat::Dates(dates) => dates
                .iter()
                .copied()
                .filter(|date| *date <= clock)
                .fold(self.first, DateTime::max),
            Repeat::Yearly { month, day, until } => {
                let limit = until.map_or(clock, |until| clock.min(self.from.local(until)));
                self.latest_yearly(*month, *day, limit)
            }
        };
        Some(self.from.instant(onset))
    }

    /// The latest yearly onset at or before `limit`; the first onset when
    /// the rule has not come round again by then.
    fn latest_yearly(&self, month: u8, day: DayRule, limit: DateTime) -> DateTime {
        let year = limit.date().year();
        (0..=YEARS_TO_SEARCH)
            .filter_map(|back| day.in_month(year - back, month))
            .map(|date| date.at(self.first.time()))
            .find(|onset| *onset <= limit)
            .map_or(self.first, |onset| onset.max(self.first))
    }
}

/// A zone made of observances.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleZone {
    observances: Vec<Observance>,
    /// The offset before the first onset of all.
    initial: UtcOffset,
}

impl RuleZone {
    /// A zone with these observances, or `None` when there are none.
    pub fn new(observances: Vec<Observance>) -> Option<Self> {
        let earliest = observances
            .iter()
            .min_by_key(|observance| observance.from.instant(observance.first))?;
        let initial = earliest.from;
        Some(Self {
            observances,
            initial,
        })
    }

    pub fn offset_at(&self, at: Timestamp) -> UtcOffset {
        self.observances
            .iter()
            .filter_map(|observance| Some((observance.latest_onset(at)?, observance.to)))
            .max_by_key(|(onset, _)| *onset)
            .map_or(self.initial, |(_, offset)| offset)
    }
}

/// Rule zones under their names, such as the `VTIMEZONE`s of one feed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NamedZones {
    zones: Vec<(String, RuleZone)>,
}

impl NamedZones {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a zone. A zone already known under this name is replaced.
    pub fn insert(&mut self, id: String, zone: RuleZone) {
        match self.zones.iter_mut().find(|(known, _)| *known == id) {
            Some(entry) => entry.1 = zone,
            None => self.zones.push((id, zone)),
        }
    }

    /// Adds every zone of `other`.
    pub fn extend(&mut self, other: Self) {
        for (id, zone) in other.zones {
            self.insert(id, zone);
        }
    }

    pub fn get(&self, id: &str) -> Option<&RuleZone> {
        self.zones
            .iter()
            .find_map(|(known, zone)| (known == id).then_some(zone))
    }

    pub fn len(&self) -> usize {
        self.zones.len()
    }

    pub fn is_empty(&self) -> bool {
        self.zones.is_empty()
    }
}

impl Zones for NamedZones {
    fn offset_at(&self, zone: &str, at: Timestamp) -> Option<UtcOffset> {
        Some(self.get(zone)?.offset_at(at))
    }
}
