//! When events take place: single events, rules with exceptions, replaced
//! and cancelled occurrences, whole days, and the bounds on the work.

use super::occurrences::occurrences_within;
use super::*;
use crate::calendar::clock::Clock;
use crate::calendar::limits::{MAX_AGENDA_DAYS, MAX_CALENDAR_OCCURRENCES, MAX_OCCURRENCES};
use crate::calendar::testing::{BRUSSELS, NEW_YORK, date, event, events, shown, zones};

const STANDUP: &str = "UID:w\n\
    DTSTART;TZID=Europe/Brussels:20240304T090000\n\
    DTEND;TZID=Europe/Brussels:20240304T093000\n\
    SUMMARY:Stand-up";

/// What a viewer in Brussels sees of some events on the given days.
fn seen(lines: &str, days: std::ops::Range<Date>) -> Vec<String> {
    let zones = zones();
    let clock = Clock::new(&zones, BRUSSELS);
    shown(&occurrences(&events(lines), &clock, days), &clock)
}

fn one(lines: &str) -> String {
    format!("BEGIN:VEVENT\n{lines}\nEND:VEVENT")
}

#[test]
fn a_single_event_shows_on_the_days_it_touches() {
    let lines = one(STANDUP);
    assert_eq!(
        seen(&lines, date(2024, 3, 4)..date(2024, 3, 5)),
        ["2024-03-04 09:00 +30"]
    );
    assert_eq!(seen(&lines, date(2024, 3, 1)..date(2024, 4, 1)).len(), 1);
    assert!(seen(&lines, date(2024, 3, 3)..date(2024, 3, 4)).is_empty());
    assert!(seen(&lines, date(2024, 3, 5)..date(2024, 3, 6)).is_empty());
    assert!(seen(&lines, date(2024, 3, 5)..date(2024, 3, 5)).is_empty());
    assert!(seen(&lines, date(2024, 3, 6)..date(2024, 3, 1)).is_empty());
}

#[test]
fn an_event_over_midnight_shows_on_both_days() {
    let night = one("DTSTART;TZID=Europe/Brussels:20240304T220000\n\
                     DTEND;TZID=Europe/Brussels:20240305T020000");
    assert_eq!(seen(&night, date(2024, 3, 4)..date(2024, 3, 5)).len(), 1);
    assert_eq!(
        seen(&night, date(2024, 3, 5)..date(2024, 3, 6)),
        ["2024-03-04 22:00 +240"]
    );
    assert!(seen(&night, date(2024, 3, 6)..date(2024, 3, 7)).is_empty());
    // Ending at midnight is not being there the next day.
    let evening = one("DTSTART;TZID=Europe/Brussels:20240304T220000\n\
                       DTEND;TZID=Europe/Brussels:20240305T000000");
    assert!(seen(&evening, date(2024, 3, 5)..date(2024, 3, 6)).is_empty());
    // A moment at midnight belongs to the day that starts.
    let moment = one("DTSTART;TZID=Europe/Brussels:20240305T000000");
    assert!(seen(&moment, date(2024, 3, 4)..date(2024, 3, 5)).is_empty());
    assert_eq!(
        seen(&moment, date(2024, 3, 5)..date(2024, 3, 6)),
        ["2024-03-05 00:00 +0"]
    );
}

#[test]
fn excluded_dates_take_occurrences_out() {
    let lines = one(&format!(
        "{STANDUP}\nRRULE:FREQ=WEEKLY\n\
         EXDATE;TZID=Europe/Brussels:20240311T090000\n\
         EXDATE:20240318T080000Z\n\
         EXDATE;VALUE=DATE:20240325\n\
         EXDATE:20240401T090000Z\n\
         EXDATE;TZID=America/New_York:20240408T030000"
    ));
    // The one given as 09:00 UTC on 1 April is at another time and takes
    // nothing out; 03:00 in New York on 8 April is 09:00 in Brussels.
    assert_eq!(
        seen(&lines, date(2024, 3, 1)..date(2024, 4, 20)),
        [
            "2024-03-04 09:00 +30",
            "2024-04-01 09:00 +30",
            "2024-04-15 09:00 +30"
        ]
    );
}

#[test]
fn extra_dates_add_occurrences() {
    let lines = one(&format!(
        "{STANDUP}\nRRULE:FREQ=WEEKLY\n\
         RDATE;TZID=Europe/Brussels:20240306T140000,20240311T090000\n\
         RDATE:20240307T080000Z\n\
         RDATE;VALUE=DATE:20240308"
    ));
    assert_eq!(
        seen(&lines, date(2024, 3, 4)..date(2024, 3, 12)),
        [
            "2024-03-04 09:00 +30",
            "2024-03-06 14:00 +30",
            "2024-03-07 09:00 +30",
            "2024-03-08 09:00 +30",
            "2024-03-11 09:00 +30",
        ]
    );
    // Extra dates alone repeat an event too, next to its own start.
    let listed = one(&format!(
        "{STANDUP}\nRDATE;TZID=Europe/Brussels:20240306T140000"
    ));
    assert_eq!(
        seen(&listed, date(2024, 3, 1)..date(2024, 4, 1)),
        ["2024-03-04 09:00 +30", "2024-03-06 14:00 +30"]
    );
}

#[test]
fn a_replaced_occurrence_shows_as_its_replacement() {
    let lines = [
        one(&format!("{STANDUP}\nRRULE:FREQ=WEEKLY")),
        one("UID:w\nSUMMARY:Verplaatst\n\
             RECURRENCE-ID;TZID=Europe/Brussels:20240311T090000\n\
             DTSTART;TZID=Europe/Brussels:20240312T140000\n\
             DTEND;TZID=Europe/Brussels:20240312T150000"),
        one("UID:w\nSTATUS:CANCELLED\n\
             RECURRENCE-ID:20240318T080000Z\n\
             DTSTART;TZID=Europe/Brussels:20240318T090000"),
        one("UID:elsewhere\nSUMMARY:Los\n\
             RECURRENCE-ID;TZID=Europe/Brussels:20240320T090000\n\
             DTSTART;TZID=Europe/Brussels:20240320T100000"),
    ]
    .join("\n");
    let events = events(&lines);
    let zones = zones();
    let clock = Clock::new(&zones, BRUSSELS);
    let found = occurrences(&events, &clock, date(2024, 3, 4)..date(2024, 3, 26));
    assert_eq!(
        shown(&found, &clock),
        [
            "2024-03-04 09:00 +30",
            "2024-03-12 14:00 +60",
            "2024-03-20 10:00 +0",
            "2024-03-25 09:00 +30",
        ]
    );
    let titles: Vec<&str> = found
        .iter()
        .map(|found| found.event.summary.as_str())
        .collect();
    assert_eq!(titles, ["Stand-up", "Verplaatst", "Los", "Stand-up"]);
    // The replacement shows where it is, also when its old place is not
    // on the days asked for.
    let found = occurrences(&events, &clock, date(2024, 3, 12)..date(2024, 3, 13));
    assert_eq!(shown(&found, &clock), ["2024-03-12 14:00 +60"]);
}

#[test]
fn a_cancelled_event_never_shows() {
    let lines = one(&format!("{STANDUP}\nRRULE:FREQ=WEEKLY\nSTATUS:CANCELLED"));
    assert!(seen(&lines, date(2024, 3, 1)..date(2024, 4, 1)).is_empty());
}

#[test]
fn whole_days_repeat_as_whole_days() {
    let birthday = one("DTSTART;VALUE=DATE:20240229\nRRULE:FREQ=YEARLY");
    assert_eq!(
        seen(&birthday, date(2024, 2, 1)..date(2024, 3, 1)),
        ["2024-02-29 x1"]
    );
    assert!(seen(&birthday, date(2025, 2, 20)..date(2025, 3, 10)).is_empty());
    assert_eq!(
        seen(&birthday, date(2028, 2, 1)..date(2028, 3, 1)),
        ["2028-02-29 x1"]
    );

    let weekend = one("DTSTART;VALUE=DATE:20240510\nDTEND;VALUE=DATE:20240513\n\
                       RRULE:FREQ=WEEKLY;COUNT=3");
    // Its last day is enough to show it; the day after is not.
    assert_eq!(
        seen(&weekend, date(2024, 5, 12)..date(2024, 5, 13)),
        ["2024-05-10 x3"]
    );
    assert!(seen(&weekend, date(2024, 5, 13)..date(2024, 5, 17)).is_empty());
    assert_eq!(
        seen(&weekend, date(2024, 5, 1)..date(2024, 7, 1)),
        ["2024-05-10 x3", "2024-05-17 x3", "2024-05-24 x3"]
    );
}

#[test]
fn whole_days_have_exceptions_by_day() {
    let lines = [
        one(
            "UID:d\nDTSTART;VALUE=DATE:20240304\nRRULE:FREQ=DAILY;COUNT=6\n\
             EXDATE;VALUE=DATE:20240305\nEXDATE:20240306T000000Z",
        ),
        one("UID:d\nRECURRENCE-ID;VALUE=DATE:20240307\n\
             DTSTART;VALUE=DATE:20240320\nDTEND;VALUE=DATE:20240322"),
    ]
    .join("\n");
    assert_eq!(
        seen(&lines, date(2024, 3, 1)..date(2024, 4, 1)),
        [
            "2024-03-04 x1",
            "2024-03-08 x1",
            "2024-03-09 x1",
            "2024-03-20 x2"
        ]
    );
}

#[test]
fn excluded_occurrences_still_count_towards_the_count() {
    let lines = one(&format!(
        "{STANDUP}\nRRULE:FREQ=DAILY;COUNT=5\nEXDATE;TZID=Europe/Brussels:20240305T090000"
    ));
    let found = seen(&lines, date(2024, 3, 1)..date(2024, 4, 1));
    assert_eq!(found.len(), 4);
    assert_eq!(found[3], "2024-03-08 09:00 +30");
    // Asking for later days does not start the count again.
    assert_eq!(seen(&lines, date(2024, 3, 7)..date(2024, 3, 20)).len(), 2);
}

#[test]
fn a_rule_ends_on_a_day_a_reading_or_an_instant() {
    let last = |until: &str| {
        let lines = one(&format!("{STANDUP}\nRRULE:FREQ=WEEKLY;UNTIL={until}"));
        let found = seen(&lines, date(2024, 3, 1)..date(2024, 5, 1));
        found.last().map(|last| last[..10].to_owned())
    };
    // 09:00 in Brussels is 08:00 UTC in winter and 07:00 UTC in summer.
    assert_eq!(last("20240325T080000Z").as_deref(), Some("2024-03-25"));
    assert_eq!(last("20240325T075959Z").as_deref(), Some("2024-03-18"));
    assert_eq!(last("20240401T070000Z").as_deref(), Some("2024-04-01"));
    assert_eq!(last("20240401T065959Z").as_deref(), Some("2024-03-25"));
    // The same digits mean something else without the Z: a reading of the
    // event's own clock.
    assert_eq!(last("20240401T080000Z").as_deref(), Some("2024-04-01"));
    assert_eq!(last("20240401T080000").as_deref(), Some("2024-03-25"));
    assert_eq!(last("20240401T090000").as_deref(), Some("2024-04-01"));
    assert_eq!(last("20240401").as_deref(), Some("2024-04-01"));
    assert_eq!(last("20240331").as_deref(), Some("2024-03-25"));
    assert_eq!(last("20240101").as_deref(), Some("2024-03-04"));
}

#[test]
fn readings_without_a_known_zone_are_the_viewers() {
    let zones = zones();
    let lines = [
        one("DTSTART:20240304T090000\nDURATION:PT1H"),
        one("DTSTART;TZID=Mars/Olympus:20240304T100000"),
        one("DTSTART:20240304T110000Z"),
    ]
    .join("\n");
    let events = events(&lines);
    let window = date(2024, 3, 4)..date(2024, 3, 5);
    let brussels = Clock::new(&zones, BRUSSELS);
    assert_eq!(
        shown(&occurrences(&events, &brussels, window.clone()), &brussels),
        [
            "2024-03-04 09:00 +60",
            "2024-03-04 10:00 +0",
            "2024-03-04 12:00 +0"
        ]
    );
    let new_york = Clock::new(&zones, NEW_YORK);
    assert_eq!(
        shown(&occurrences(&events, &new_york, window.clone()), &new_york),
        [
            "2024-03-04 06:00 +0",
            "2024-03-04 09:00 +60",
            "2024-03-04 10:00 +0"
        ]
    );
    // A viewer nobody can place reads everything as UTC.
    let lost = Clock::new(&zones, "Nowhere/Land");
    assert_eq!(
        shown(&occurrences(&events, &lost, window), &lost),
        [
            "2024-03-04 09:00 +60",
            "2024-03-04 10:00 +0",
            "2024-03-04 11:00 +0"
        ]
    );
}

#[test]
fn whole_days_come_before_the_times_of_their_day() {
    let lines = [
        one("DTSTART;TZID=Europe/Brussels:20240304T000000\nSUMMARY:Middernacht"),
        one("DTSTART;VALUE=DATE:20240304\nSUMMARY:Hele dag"),
        one("DTSTART;VALUE=DATE:20240303\nDTEND;VALUE=DATE:20240306\nSUMMARY:Reis"),
    ]
    .join("\n");
    assert_eq!(
        seen(&lines, date(2024, 3, 4)..date(2024, 3, 5)),
        ["2024-03-03 x3", "2024-03-04 x1", "2024-03-04 00:00 +0"]
    );
}

#[test]
fn no_more_days_are_looked_at_than_the_limit() {
    let lines = one(&format!("{STANDUP}\nRRULE:FREQ=DAILY"));
    let found = seen(&lines, date(2024, 3, 4)..date(2100, 1, 1));
    assert_eq!(found.len(), MAX_AGENDA_DAYS as usize);
    let found = seen(&lines, Date::MIN..Date::MAX);
    assert!(found.is_empty());
}

#[test]
fn the_work_for_one_calendar_is_bounded() {
    // Rules that must be counted from a start long ago, each a walk of
    // tens of thousands of days.
    let costly = event("DTSTART:19000101T090000\nRRULE:FREQ=DAILY;COUNT=4000000000");
    let events = vec![costly; 400];
    let zones = zones();
    let clock = Clock::new(&zones, BRUSSELS);
    let window = date(2024, 3, 4)..date(2024, 3, 6);
    let found = occurrences_within(&events, &clock, window.clone(), 100_000);
    // The budget runs out after two events; what was found stays.
    assert_eq!(found.len(), 4);
    assert!(occurrences_within(&events, &clock, window, 0).is_empty());

    let every_day = event("DTSTART:20240101T090000Z\nRRULE:FREQ=DAILY");
    let events = vec![every_day; 300];
    let found = occurrences(&events, &clock, date(2024, 1, 1)..date(2026, 1, 1));
    assert!(found.len() >= MAX_CALENDAR_OCCURRENCES);
    assert!(found.len() < MAX_CALENDAR_OCCURRENCES + MAX_OCCURRENCES);
}
