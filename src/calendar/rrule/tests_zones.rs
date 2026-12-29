//! Repeating events and daylight saving time: the meeting stays where it is
//! on its own clock, and moves for a viewer whose clocks change on another
//! day. Brussels changes on 31 March and 27 October 2024, New York on
//! 10 March and 3 November.

use super::*;
use crate::calendar::clock::Clock;
use crate::calendar::date::Span;
use crate::calendar::event::Event;
use crate::calendar::testing::{BRUSSELS, NEW_YORK, date, event, shown, utc, zones};

/// What a viewer in the named zone sees of one event on the given days.
fn seen(viewer: &str, event: &Event, days: std::ops::Range<Date>) -> Vec<String> {
    let zones = zones();
    let clock = Clock::new(&zones, viewer);
    shown(
        &occurrences(std::slice::from_ref(event), &clock, days),
        &clock,
    )
}

/// The instants at which the occurrences of one event start and end.
fn instants(event: &Event, days: std::ops::Range<Date>) -> Vec<(Timestamp, Timestamp)> {
    let zones = zones();
    let clock = Clock::new(&zones, BRUSSELS);
    occurrences(std::slice::from_ref(event), &clock, days)
        .iter()
        .map(|found| match found.time {
            OccurrenceTime::Timed { start, end } => (start, end),
            OccurrenceTime::AllDay { .. } => panic!("expected a timed occurrence"),
        })
        .collect()
}

fn meeting(zone: &str, start: &str, rule: &str) -> Event {
    event(&format!(
        "DTSTART;TZID={zone}:{start}T090000\nDTEND;TZID={zone}:{start}T100000\nRRULE:{rule}"
    ))
}

#[test]
fn nine_in_brussels_stays_nine_when_the_clocks_go_forward() {
    let weekly = meeting(BRUSSELS, "20240318", "FREQ=WEEKLY");
    let days = date(2024, 3, 18)..date(2024, 4, 9);
    assert_eq!(
        seen(BRUSSELS, &weekly, days.clone()),
        [
            "2024-03-18 09:00 +60",
            "2024-03-25 09:00 +60",
            "2024-04-01 09:00 +60",
            "2024-04-08 09:00 +60",
        ]
    );
    let starts: Vec<Timestamp> = instants(&weekly, days)
        .iter()
        .map(|found| found.0)
        .collect();
    assert_eq!(
        starts,
        [
            utc(2024, 3, 18, 8, 0),
            utc(2024, 3, 25, 8, 0),
            utc(2024, 4, 1, 7, 0),
            utc(2024, 4, 8, 7, 0),
        ]
    );
}

#[test]
fn nine_in_brussels_stays_nine_when_the_clocks_go_back() {
    let weekly = meeting(BRUSSELS, "20241014", "FREQ=WEEKLY");
    let days = date(2024, 10, 14)..date(2024, 11, 5);
    assert_eq!(
        seen(BRUSSELS, &weekly, days.clone()),
        [
            "2024-10-14 09:00 +60",
            "2024-10-21 09:00 +60",
            "2024-10-28 09:00 +60",
            "2024-11-04 09:00 +60",
        ]
    );
    let starts: Vec<Timestamp> = instants(&weekly, days)
        .iter()
        .map(|found| found.0)
        .collect();
    assert_eq!(starts[1], utc(2024, 10, 21, 7, 0));
    assert_eq!(starts[2], utc(2024, 10, 28, 8, 0));
}

#[test]
fn nine_in_new_york_stays_nine_through_both_changes() {
    let daily = meeting(NEW_YORK, "20240301", "FREQ=DAILY");
    assert_eq!(
        seen(NEW_YORK, &daily, date(2024, 3, 9)..date(2024, 3, 12)),
        [
            "2024-03-09 09:00 +60",
            "2024-03-10 09:00 +60",
            "2024-03-11 09:00 +60"
        ]
    );
    assert_eq!(
        seen(NEW_YORK, &daily, date(2024, 11, 2)..date(2024, 11, 5)),
        [
            "2024-11-02 09:00 +60",
            "2024-11-03 09:00 +60",
            "2024-11-04 09:00 +60"
        ]
    );
    let spring = instants(&daily, date(2024, 3, 9)..date(2024, 3, 11));
    assert_eq!(spring[0].0, utc(2024, 3, 9, 14, 0));
    assert_eq!(spring[1].0, utc(2024, 3, 10, 13, 0));
    let autumn = instants(&daily, date(2024, 11, 2)..date(2024, 11, 4));
    assert_eq!(autumn[0].0, utc(2024, 11, 2, 13, 0));
    assert_eq!(autumn[1].0, utc(2024, 11, 3, 14, 0));
}

#[test]
fn a_meeting_abroad_moves_while_only_one_side_has_changed() {
    // Seen from Brussels, 09:00 in New York is 15:00, except in the weeks
    // in which only one of the two has changed its clocks.
    let daily = meeting(NEW_YORK, "20240301", "FREQ=DAILY");
    assert_eq!(
        seen(BRUSSELS, &daily, date(2024, 3, 9)..date(2024, 3, 11)),
        ["2024-03-09 15:00 +60", "2024-03-10 14:00 +60"]
    );
    assert_eq!(
        seen(BRUSSELS, &daily, date(2024, 3, 30)..date(2024, 4, 1)),
        ["2024-03-30 14:00 +60", "2024-03-31 15:00 +60"]
    );
    assert_eq!(
        seen(BRUSSELS, &daily, date(2024, 10, 26)..date(2024, 10, 28)),
        ["2024-10-26 15:00 +60", "2024-10-27 14:00 +60"]
    );
    assert_eq!(
        seen(BRUSSELS, &daily, date(2024, 11, 2)..date(2024, 11, 4)),
        ["2024-11-02 14:00 +60", "2024-11-03 15:00 +60"]
    );
    // And the other way round: 09:00 in Brussels seen from New York.
    let daily = meeting(BRUSSELS, "20240301", "FREQ=DAILY");
    assert_eq!(
        seen(NEW_YORK, &daily, date(2024, 3, 9)..date(2024, 3, 11)),
        ["2024-03-09 03:00 +60", "2024-03-10 04:00 +60"]
    );
    assert_eq!(
        seen(NEW_YORK, &daily, date(2024, 3, 30)..date(2024, 4, 1)),
        ["2024-03-30 04:00 +60", "2024-03-31 03:00 +60"]
    );
}

#[test]
fn a_start_in_the_skipped_hour_moves_to_after_it() {
    let early = event(
        "DTSTART;TZID=Europe/Brussels:20240329T023000\n\
         DTEND;TZID=Europe/Brussels:20240329T030000\nRRULE:FREQ=DAILY",
    );
    assert_eq!(
        seen(BRUSSELS, &early, date(2024, 3, 30)..date(2024, 4, 2)),
        [
            "2024-03-30 02:30 +30",
            "2024-03-31 03:30 +30",
            "2024-04-01 02:30 +30"
        ]
    );
    // An end in the skipped hour moves the same way.
    let into = event(
        "DTSTART;TZID=Europe/Brussels:20240329T013000\n\
         DTEND;TZID=Europe/Brussels:20240329T023000\nRRULE:FREQ=DAILY",
    );
    assert_eq!(
        instants(&into, date(2024, 3, 31)..date(2024, 4, 1)),
        [(utc(2024, 3, 31, 0, 30), utc(2024, 3, 31, 1, 30))]
    );
}

#[test]
fn a_start_in_the_repeated_hour_is_the_first_of_the_two() {
    let early = event(
        "DTSTART;TZID=Europe/Brussels:20241025T023000\n\
         DTEND;TZID=Europe/Brussels:20241025T033000\nRRULE:FREQ=DAILY",
    );
    assert_eq!(
        instants(&early, date(2024, 10, 26)..date(2024, 10, 29)),
        [
            (utc(2024, 10, 26, 0, 30), utc(2024, 10, 26, 1, 30)),
            // From the first 02:30 to 03:30, with the repeated hour between.
            (utc(2024, 10, 27, 0, 30), utc(2024, 10, 27, 2, 30)),
            (utc(2024, 10, 28, 1, 30), utc(2024, 10, 28, 2, 30)),
        ]
    );
}

#[test]
fn a_night_keeps_its_hours_on_the_clock() {
    let night = event(
        "DTSTART;TZID=Europe/Brussels:20240301T220000\n\
         DTEND;TZID=Europe/Brussels:20240302T060000\nRRULE:FREQ=DAILY",
    );
    // From ten to six: an hour shorter in March, an hour longer in October.
    assert_eq!(
        seen(BRUSSELS, &night, date(2024, 3, 30)..date(2024, 3, 31)),
        ["2024-03-29 22:00 +480", "2024-03-30 22:00 +420"]
    );
    assert_eq!(
        seen(BRUSSELS, &night, date(2024, 10, 26)..date(2024, 10, 27)),
        ["2024-10-25 22:00 +480", "2024-10-26 22:00 +540"]
    );
}

#[test]
fn a_flight_keeps_its_length() {
    let flight = event(
        "DTSTART;TZID=Europe/Brussels:20240304T100000\n\
         DTEND;TZID=America/New_York:20240304T123000\nRRULE:FREQ=WEEKLY;COUNT=5",
    );
    let found = instants(&flight, date(2024, 3, 1)..date(2024, 4, 10));
    assert_eq!(found.len(), 5);
    assert!(
        found
            .iter()
            .all(|(start, end)| end.since(*start) == Span::minutes(510))
    );
    assert_eq!(found[0], (utc(2024, 3, 4, 9, 0), utc(2024, 3, 4, 17, 30)));
    assert_eq!(found[4].0, utc(2024, 4, 1, 8, 0));
}

#[test]
fn days_are_the_viewers_days() {
    // Half past eleven at night in New York is the next morning in
    // Brussels.
    let late = event("DTSTART;TZID=America/New_York:20240304T233000\nDURATION:PT15M");
    assert!(seen(BRUSSELS, &late, date(2024, 3, 4)..date(2024, 3, 5)).is_empty());
    assert_eq!(
        seen(BRUSSELS, &late, date(2024, 3, 5)..date(2024, 3, 6)),
        ["2024-03-05 05:30 +15"]
    );
    assert_eq!(
        seen(NEW_YORK, &late, date(2024, 3, 4)..date(2024, 3, 5)),
        ["2024-03-04 23:30 +15"]
    );
    assert!(seen(NEW_YORK, &late, date(2024, 3, 5)..date(2024, 3, 6)).is_empty());
}

#[test]
fn whole_days_are_the_same_days_everywhere() {
    let holiday = event("DTSTART;VALUE=DATE:20240510\nDTEND;VALUE=DATE:20240512");
    for viewer in [BRUSSELS, NEW_YORK, "Nowhere/Land"] {
        assert!(seen(viewer, &holiday, date(2024, 5, 9)..date(2024, 5, 10)).is_empty());
        assert_eq!(
            seen(viewer, &holiday, date(2024, 5, 10)..date(2024, 5, 11)),
            ["2024-05-10 x2"]
        );
        assert_eq!(
            seen(viewer, &holiday, date(2024, 5, 11)..date(2024, 5, 12)).len(),
            1
        );
        assert!(seen(viewer, &holiday, date(2024, 5, 12)..date(2024, 5, 13)).is_empty());
    }
}

#[test]
fn a_day_with_a_clock_change_is_still_one_day() {
    // 31 March has 23 hours in Brussels and 27 October has 25.
    let hourly_marks = event(
        "DTSTART;TZID=Europe/Brussels:20240330T233000\nRDATE;TZID=Europe/Brussels:\
         20240331T000000,20240331T233000,20240401T000000,20241026T233000,\
         20241027T000000,20241027T233000,20241028T000000",
    );
    assert_eq!(
        seen(BRUSSELS, &hourly_marks, date(2024, 3, 31)..date(2024, 4, 1)),
        ["2024-03-31 00:00 +0", "2024-03-31 23:30 +0"]
    );
    assert_eq!(
        seen(
            BRUSSELS,
            &hourly_marks,
            date(2024, 10, 27)..date(2024, 10, 28)
        ),
        ["2024-10-27 00:00 +0", "2024-10-27 23:30 +0"]
    );
}

#[test]
fn a_monthly_meeting_on_the_31st_and_one_on_the_last_friday() {
    let on_31st = meeting(BRUSSELS, "20240131", "FREQ=MONTHLY");
    let found = seen(BRUSSELS, &on_31st, date(2024, 1, 1)..date(2024, 9, 1));
    let days: Vec<&str> = found.iter().map(|found| &found[..10]).collect();
    // Months without a 31st are skipped, not moved to their last day.
    assert_eq!(
        days,
        [
            "2024-01-31",
            "2024-03-31",
            "2024-05-31",
            "2024-07-31",
            "2024-08-31"
        ]
    );
    // 31 March is the day the clocks go forward; nine stays nine.
    assert_eq!(found[1], "2024-03-31 09:00 +60");

    let last_friday = meeting(BRUSSELS, "20240126", "FREQ=MONTHLY;BYDAY=-1FR");
    let found = seen(BRUSSELS, &last_friday, date(2024, 1, 1)..date(2024, 6, 1));
    let days: Vec<&str> = found.iter().map(|found| &found[..10]).collect();
    assert_eq!(
        days,
        [
            "2024-01-26",
            "2024-02-23",
            "2024-03-29",
            "2024-04-26",
            "2024-05-31"
        ]
    );
}
