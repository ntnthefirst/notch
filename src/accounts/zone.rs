//! Spells out a time zone for a server: the `VTIMEZONE` that has to come
//! with an event whose times name a zone.

use crate::calendar::date::{Date, Span, Timestamp, Weekday};
use crate::calendar::write::add_line;
use crate::calendar::zone::{UtcOffset, Zones};

const HOUR: i64 = 3_600;

/// A moment at which the clocks of a zone change.
struct Change {
    at: Timestamp,
    from: UtcOffset,
    to: UtcOffset,
}

/// The definition of the zone `name` as it is around `year`. `None` for a
/// zone that is not known, or whose clocks do not go forward once and back
/// once a year: no yearly rule tells when they do.
pub(super) fn define(zones: &dyn Zones, name: &str, year: i32) -> Option<String> {
    let name = name.trim();
    let quoted = name.contains([':', ';', ',', '"']) || name.chars().any(char::is_control);
    if name.is_empty() || quoted {
        return None;
    }
    // From the year before, so the definition covers the whole year.
    let changes = changes(zones, name, year - 1)?;
    let mut text = String::new();
    add_line(&mut text, "BEGIN:VTIMEZONE");
    add_line(&mut text, &format!("TZID:{name}"));
    match changes.as_slice() {
        [] => {
            let day = Date::new(year, 1, 1)?;
            let offset = zones.offset_at(name, Timestamp::from_utc(day.midnight()))?;
            let steady = [offset, offset];
            part(&mut text, "STANDARD", "19700101T000000", steady, None);
        }
        [_, _] => {
            for change in &changes {
                let kind = if change.to > change.from {
                    "DAYLIGHT"
                } else {
                    "STANDARD"
                };
                // The clock still shows the old time when it changes.
                let local = change.from.local(change.at);
                let (day, time) = (local.date(), local.time());
                let start = format!(
                    "{:04}{:02}{:02}T{:02}{:02}{:02}",
                    day.year(),
                    day.month(),
                    day.day(),
                    time.hour(),
                    time.minute(),
                    time.second()
                );
                part(&mut text, kind, &start, [change.from, change.to], Some(day));
            }
        }
        _ => return None,
    }
    add_line(&mut text, "END:VTIMEZONE");
    Some(text)
}

/// One of the two times of a zone: from when, and from which offset to
/// which. `yearly` is a day whose place in its month the change keeps.
fn part(text: &mut String, kind: &str, start: &str, offsets: [UtcOffset; 2], yearly: Option<Date>) {
    add_line(text, &format!("BEGIN:{kind}"));
    add_line(text, &format!("DTSTART:{start}"));
    add_line(text, &format!("TZOFFSETFROM:{}", offset(offsets[0])));
    add_line(text, &format!("TZOFFSETTO:{}", offset(offsets[1])));
    if let Some(day) = yearly {
        let which = if day.day() + 7 > day.days_in_month() {
            -1
        } else {
            i16::from((day.day() - 1) / 7 + 1)
        };
        add_line(
            text,
            &format!(
                "RRULE:FREQ=YEARLY;BYMONTH={};BYDAY={which}{}",
                day.month(),
                weekday(day.weekday())
            ),
        );
    }
    add_line(text, &format!("END:{kind}"));
}

/// Every change of the clocks in `year`, to the second.
fn changes(zones: &dyn Zones, name: &str, year: i32) -> Option<Vec<Change>> {
    let first = Timestamp::from_utc(Date::new(year, 1, 1)?.midnight());
    let end = Timestamp::from_utc(Date::new(year + 1, 1, 1)?.midnight());
    let mut found = Vec::new();
    let mut before = first;
    let mut from = zones.offset_at(name, before)?;
    while before < end {
        let after = before.plus(Span::days(1));
        let to = zones.offset_at(name, after)?;
        if to != from {
            let (mut low, mut high) = (before, after);
            while high.since(low).as_seconds() > 1 {
                let middle = low.plus(Span::seconds(high.since(low).as_seconds() / 2));
                if zones.offset_at(name, middle)? == from {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            found.push(Change { at: high, from, to });
            from = to;
        }
        before = after;
    }
    Some(found)
}

fn offset(offset: UtcOffset) -> String {
    let seconds = i64::from(offset.as_seconds());
    let sign = if seconds < 0 { '-' } else { '+' };
    let seconds = seconds.abs();
    let (hours, minutes) = (seconds / HOUR, seconds % HOUR / 60);
    match seconds % 60 {
        0 => format!("{sign}{hours:02}{minutes:02}"),
        rest => format!("{sign}{hours:02}{minutes:02}{rest:02}"),
    }
}

const fn weekday(day: Weekday) -> &'static str {
    ["MO", "TU", "WE", "TH", "FR", "SA", "SU"][day.days_from_monday() as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::ical;
    use crate::calendar::testing::{BRUSSELS, NEW_YORK, utc, zones};

    /// A zone without summer time, half an hour off.
    struct Steady;

    impl Zones for Steady {
        fn offset_at(&self, zone: &str, _: Timestamp) -> Option<UtcOffset> {
            (zone == "Asia/Kolkata").then(|| UtcOffset::from_seconds(19_800).unwrap())
        }
    }

    #[test]
    fn a_zone_reads_back_as_the_same_zone() {
        for name in [BRUSSELS, NEW_YORK] {
            let text = define(&zones(), name, 2026).unwrap();
            let feed = format!("BEGIN:VCALENDAR\r\n{text}END:VCALENDAR\r\n");
            let read = ical::parse(feed.as_bytes()).unwrap().zones;
            let mut at = utc(2025, 12, 31, 0, 30);
            while at < utc(2028, 1, 1, 0, 0) {
                assert_eq!(read.offset_at(name, at), zones().offset_at(name, at));
                at = at.plus(Span::hours(7));
            }
        }
        let text = define(&zones(), BRUSSELS, 2026).unwrap();
        assert!(text.contains("DTSTART:20250330T020000"), "{text}");
        assert!(text.contains("RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU"));
        assert!(text.contains("TZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200"));
        let text = define(&zones(), NEW_YORK, 2026).unwrap();
        assert!(text.contains("BYMONTH=3;BYDAY=2SU"), "{text}");
        assert!(text.contains("BYMONTH=11;BYDAY=1SU"), "{text}");
    }

    #[test]
    fn a_zone_without_summer_time_has_one_part() {
        let text = define(&Steady, "Asia/Kolkata", 2026).unwrap();
        assert!(text.contains("TZOFFSETTO:+0530"));
        assert!(!text.contains("DAYLIGHT") && !text.contains("RRULE"));
    }

    #[test]
    fn a_zone_that_is_not_known_has_no_definition() {
        for name in ["Mars/Olympus", "", "A:B"] {
            assert!(define(&zones(), name, 2026).is_none(), "{name}");
        }
    }
}
