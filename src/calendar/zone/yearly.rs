//! Zones described one year at a time: a standard offset and at most one
//! stretch of daylight time. This is the shape in which Windows hands out
//! its time zone data.

use super::UtcOffset;
use crate::calendar::date::{DateTime, Timestamp};

/// The stretch of a year in which clocks run on daylight time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DaylightPeriod {
    pub offset: UtcOffset,
    /// When it begins, as shown by a clock still on standard time.
    pub begins: DateTime,
    /// When it ends, as shown by a clock still on daylight time.
    pub ends: DateTime,
}

/// The offsets of a zone during one year of its own calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct YearOffsets {
    pub standard: UtcOffset,
    pub daylight: Option<DaylightPeriod>,
}

impl YearOffsets {
    /// The offset at an instant that falls in this year.
    pub fn offset_at(&self, at: Timestamp) -> UtcOffset {
        let Some(daylight) = self.daylight else {
            return self.standard;
        };
        let begins = self.standard.instant(daylight.begins);
        let ends = daylight.offset.instant(daylight.ends);
        let in_daylight = if begins <= ends {
            begins <= at && at < ends
        } else {
            // South of the equator summer spans New Year: the year opens in
            // daylight time, leaves it, and enters it again.
            at < ends || begins <= at
        };
        if in_daylight {
            daylight.offset
        } else {
            self.standard
        }
    }
}

/// The offset at an instant for a zone that is looked up per year.
/// `year_offsets` gives the data for one year of the zone's own calendar,
/// or `None` when it has none.
pub fn offset_by_year(
    at: Timestamp,
    mut year_offsets: impl FnMut(i32) -> Option<YearOffsets>,
) -> Option<UtcOffset> {
    let utc_year = at.utc().date().year();
    let offset = year_offsets(utc_year)?.offset_at(at);
    // Around New Year the zone's own calendar can be a year ahead of or
    // behind UTC, and its rules may differ between the two years.
    let local_year = offset.local(at).date().year();
    if local_year == utc_year {
        return Some(offset);
    }
    Some(year_offsets(local_year).map_or(offset, |year| year.offset_at(at)))
}
