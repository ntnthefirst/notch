//! These tests read the time zone data of the machine they run on. They
//! change nothing.

use super::*;
use crate::calendar::agenda::{Agenda, CalendarId, Source};
use crate::calendar::date::DateTime;
use crate::calendar::testing::{at, date, events, hours, utc};
use crate::calendar::zone::LocalTime;

#[test]
fn windows_and_iana_names_lead_to_the_same_zone() {
    let zones = SystemZones::new();
    for name in [
        "Romance Standard Time",
        "romance standard time",
        "Europe/Brussels",
        "Europe/Paris",
    ] {
        let offset = |at| zones.offset_at(name, at);
        assert_eq!(offset(utc(2024, 1, 15, 12, 0)), Some(hours(1)), "{name}");
        assert_eq!(offset(utc(2024, 7, 1, 12, 0)), Some(hours(2)), "{name}");
    }
}

#[test]
fn brussels_changes_at_the_right_minute() {
    let zones = SystemZones::new();
    let offset = |at| zones.offset_at("Europe/Brussels", at);
    assert_eq!(offset(utc(2024, 3, 31, 0, 59)), Some(hours(1)));
    assert_eq!(offset(utc(2024, 3, 31, 1, 0)), Some(hours(2)));
    assert_eq!(offset(utc(2024, 10, 27, 0, 59)), Some(hours(2)));
    assert_eq!(offset(utc(2024, 10, 27, 1, 0)), Some(hours(1)));
}

#[test]
fn new_york_changes_at_the_right_minute() {
    let zones = SystemZones::new();
    for name in ["America/New_York", "Eastern Standard Time"] {
        let offset = |at| zones.offset_at(name, at);
        assert_eq!(offset(utc(2024, 3, 10, 6, 59)), Some(hours(-5)), "{name}");
        assert_eq!(offset(utc(2024, 3, 10, 7, 0)), Some(hours(-4)), "{name}");
        assert_eq!(offset(utc(2024, 11, 3, 5, 59)), Some(hours(-4)), "{name}");
        assert_eq!(offset(utc(2024, 11, 3, 6, 0)), Some(hours(-5)), "{name}");
        // New Year in UTC is still the evening before in New York.
        assert_eq!(offset(utc(2025, 1, 1, 0, 0)), Some(hours(-5)), "{name}");
    }
}

#[test]
fn a_year_with_other_rules_uses_its_own_data() {
    let zones = SystemZones::new();
    let offset = |at| zones.offset_at("America/New_York", at);
    // Until 2006 the United States changed in April and October. Under the
    // rules of today both of these days would be in daylight time.
    assert_eq!(offset(utc(2006, 3, 20, 12, 0)), Some(hours(-5)));
    assert_eq!(offset(utc(2006, 11, 1, 12, 0)), Some(hours(-5)));
    assert_eq!(offset(utc(2006, 4, 2, 6, 59)), Some(hours(-5)));
    assert_eq!(offset(utc(2006, 4, 2, 7, 0)), Some(hours(-4)));
    assert_eq!(offset(utc(2006, 10, 29, 5, 59)), Some(hours(-4)));
    assert_eq!(offset(utc(2006, 10, 29, 6, 0)), Some(hours(-5)));
    assert_eq!(offset(utc(2007, 3, 20, 12, 0)), Some(hours(-4)));
}

#[test]
fn a_southern_zone_has_summer_around_new_year() {
    let zones = SystemZones::new();
    let offset = |at| zones.offset_at("Australia/Sydney", at);
    assert_eq!(offset(utc(2024, 1, 15, 0, 0)), Some(hours(11)));
    assert_eq!(offset(utc(2024, 7, 1, 0, 0)), Some(hours(10)));
    assert_eq!(offset(utc(2024, 4, 6, 15, 59)), Some(hours(11)));
    assert_eq!(offset(utc(2024, 4, 6, 16, 0)), Some(hours(10)));
    assert_eq!(offset(utc(2024, 10, 5, 16, 0)), Some(hours(11)));
    assert_eq!(offset(utc(2024, 12, 31, 20, 0)), Some(hours(11)));
}

#[test]
fn skipped_and_repeated_readings_follow_the_calendar_rules() {
    let zones = SystemZones::new();
    assert_eq!(
        zones.to_utc("Romance Standard Time", at(2024, 3, 31, 2, 30)),
        Some(LocalTime::Gap(utc(2024, 3, 31, 1, 30)))
    );
    assert_eq!(
        zones.to_utc("Europe/Brussels", at(2024, 10, 27, 2, 30)),
        Some(LocalTime::Overlap {
            first: utc(2024, 10, 27, 0, 30),
            second: utc(2024, 10, 27, 1, 30),
        })
    );
    assert_eq!(
        zones.to_utc("America/New_York", at(2024, 11, 3, 1, 30)),
        Some(LocalTime::Overlap {
            first: utc(2024, 11, 3, 5, 30),
            second: utc(2024, 11, 3, 6, 30),
        })
    );
    assert_eq!(
        zones.to_local("Europe/Brussels", utc(2024, 7, 1, 10, 0)),
        Some(at(2024, 7, 1, 12, 0))
    );
}

#[test]
fn utc_is_a_zone_and_nonsense_is_not() {
    let zones = SystemZones::new();
    let noon = utc(2024, 7, 1, 12, 0);
    assert_eq!(zones.offset_at("UTC", noon), Some(UtcOffset::UTC));
    assert_eq!(zones.offset_at("Etc/UTC", noon), Some(UtcOffset::UTC));
    assert_eq!(zones.offset_at("Mars/Olympus", noon), None);
    assert_eq!(zones.offset_at("", noon), None);
    // Asked twice, the remembered answer is the same.
    assert_eq!(zones.offset_at("Mars/Olympus", noon), None);
    assert_eq!(zones.offset_at("UTC", noon), Some(UtcOffset::UTC));
}

#[test]
fn years_windows_cannot_describe_have_no_answer() {
    let zones = SystemZones::new();
    assert_eq!(zones.offset_at("UTC", utc(1500, 1, 1, 0, 0)), None);
}

#[test]
fn the_zone_set_in_windows_is_known() {
    let zones = SystemZones::new();
    let local = local_zone().unwrap();
    assert!(zones.offset_at(&local, utc(2024, 7, 1, 12, 0)).is_some());
}

#[test]
fn every_windows_name_in_the_table_exists_here() {
    let zones = SystemZones::new();
    for (iana, windows) in iana::TABLE {
        assert!(zones.position(windows).is_some(), "{iana} -> {windows}");
        assert_eq!(iana::windows_name(&iana.to_uppercase()), Some(*windows));
    }
    assert_eq!(iana::windows_name("Mars/Olympus"), None);
}

#[test]
fn the_table_agrees_with_icu_where_icu_has_an_answer() {
    let Some(icu) = icu::Icu::load() else {
        // A system without ICU has only the table to go by.
        return;
    };
    assert_eq!(
        icu.windows_name("Europe/Brussels").as_deref(),
        Some("Romance Standard Time")
    );
    assert_eq!(icu.windows_name("Mars/Olympus"), None);
    assert_eq!(icu.windows_name(""), None);
    for (iana, windows) in iana::TABLE {
        if let Some(answer) = icu.windows_name(iana) {
            assert_eq!(answer, *windows, "{iana}");
        }
    }
}

#[test]
fn the_zones_can_be_shared_between_threads() {
    fn shared<T: Send + Sync>() {}
    shared::<SystemZones>();
}

#[test]
fn an_agenda_built_on_these_zones_keeps_nine_at_nine() {
    // The same meetings under an IANA name and under a Windows name, for a
    // viewer whose zone Windows names, across both changes of 2024.
    let events = events(
        "BEGIN:VEVENT\nDTSTART;TZID=Europe/Brussels:20240101T090000\nRRULE:FREQ=DAILY\nEND:VEVENT\n\
         BEGIN:VEVENT\nDTSTART;TZID=Eastern Standard Time:20240101T090000\nRRULE:FREQ=DAILY\n\
         END:VEVENT",
    );
    let sources = [Source {
        calendar: CalendarId::Own,
        colour: 0,
        events: &events,
        zones: None,
    }];
    let zones = SystemZones::new();
    let viewer = "Romance Standard Time";
    let starts = |first, days| -> Vec<DateTime> {
        let agenda = Agenda::build(&sources, &zones, viewer, first, days);
        agenda
            .entries()
            .iter()
            .map(|entry| entry.local_start)
            .collect()
    };
    assert_eq!(
        starts(date(2024, 3, 9), 2),
        [
            at(2024, 3, 9, 9, 0),
            at(2024, 3, 9, 15, 0),
            at(2024, 3, 10, 9, 0),
            // New York has changed its clocks, Brussels not yet.
            at(2024, 3, 10, 14, 0),
        ]
    );
    assert_eq!(
        starts(date(2024, 3, 31), 1),
        [at(2024, 3, 31, 9, 0), at(2024, 3, 31, 15, 0)]
    );
    assert_eq!(
        starts(date(2024, 10, 27), 1),
        [at(2024, 10, 27, 9, 0), at(2024, 10, 27, 14, 0)]
    );
    assert_eq!(
        starts(date(2024, 11, 3), 1),
        [at(2024, 11, 3, 9, 0), at(2024, 11, 3, 15, 0)]
    );
}
