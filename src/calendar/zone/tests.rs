use super::*;
use crate::calendar::testing::{BRUSSELS, NEW_YORK, at, hours, utc, zones};

#[test]
fn offsets_stay_within_a_day() {
    assert_eq!(UtcOffset::from_seconds(0), Some(UtcOffset::UTC));
    assert_eq!(UtcOffset::from_seconds(7_200).unwrap().as_seconds(), 7_200);
    assert!(UtcOffset::from_seconds(86_399).is_some());
    assert!(UtcOffset::from_seconds(86_400).is_none());
    assert!(UtcOffset::from_seconds(-86_400).is_none());
    assert!(UtcOffset::from_seconds(i32::MIN).is_none());
}

#[test]
fn an_offset_converts_between_clock_and_instant() {
    let noon = utc(2024, 7, 1, 12, 0);
    assert_eq!(hours(2).local(noon), at(2024, 7, 1, 14, 0));
    assert_eq!(hours(-5).local(noon), at(2024, 7, 1, 7, 0));
    assert_eq!(hours(2).instant(at(2024, 7, 1, 14, 0)), noon);
    assert_eq!(hours(-5).instant(at(2024, 7, 1, 7, 0)), noon);
}

#[test]
fn fixed_zones_know_utc_under_its_names() {
    for name in ["UTC", "utc", "Z", "GMT", "Etc/UTC", "Etc/GMT", " UTC "] {
        assert_eq!(FixedZones::parse(name), Some(UtcOffset::UTC), "{name}");
    }
}

#[test]
fn fixed_zones_read_written_offsets() {
    let seconds = |id| FixedZones::parse(id).map(UtcOffset::as_seconds);
    assert_eq!(seconds("+02:00"), Some(7_200));
    assert_eq!(seconds("-0530"), Some(-19_800));
    assert_eq!(seconds("+2"), Some(7_200));
    assert_eq!(seconds("UTC+2"), Some(7_200));
    assert_eq!(seconds("UTC-03:30"), Some(-12_600));
    assert_eq!(seconds("GMT+0100"), Some(3_600));
    assert_eq!(seconds("+00:00"), Some(0));
    // The IANA names count the other way round.
    assert_eq!(seconds("Etc/GMT-2"), Some(7_200));
    assert_eq!(seconds("Etc/GMT+5"), Some(-18_000));
}

#[test]
fn fixed_zones_refuse_everything_else() {
    for name in [
        "",
        "Europe/Brussels",
        "0200",
        "+",
        "+24:00",
        "+02:60",
        "+2:5",
        "+-2",
        "+1:2:3",
        "+12345",
        "UTC+x",
        "Etc/GMT+99",
        "Etc/GMT+0530",
        "Romance Standard Time",
    ] {
        assert_eq!(FixedZones::parse(name), None, "{name}");
    }
    assert_eq!(FixedZones.offset_at("nowhere", utc(2024, 1, 1, 0, 0)), None);
    assert_eq!(
        FixedZones.to_local("+01:00", utc(2024, 1, 1, 0, 0)),
        Some(at(2024, 1, 1, 1, 0))
    );
}

#[test]
fn brussels_changes_offset_on_the_last_sundays_of_march_and_october() {
    let zones = zones();
    let offset = |at| zones.offset_at(BRUSSELS, at);
    assert_eq!(offset(utc(2024, 1, 15, 12, 0)), Some(hours(1)));
    assert_eq!(offset(utc(2024, 3, 31, 0, 59)), Some(hours(1)));
    assert_eq!(offset(utc(2024, 3, 31, 1, 0)), Some(hours(2)));
    assert_eq!(offset(utc(2024, 7, 1, 12, 0)), Some(hours(2)));
    assert_eq!(offset(utc(2024, 10, 27, 0, 59)), Some(hours(2)));
    assert_eq!(offset(utc(2024, 10, 27, 1, 0)), Some(hours(1)));
    assert_eq!(offset(utc(2025, 3, 30, 1, 0)), Some(hours(2)));
    assert_eq!(offset(utc(2025, 10, 26, 1, 0)), Some(hours(1)));
}

#[test]
fn new_york_changes_offset_in_march_and_november() {
    let zones = zones();
    let offset = |at| zones.offset_at(NEW_YORK, at);
    assert_eq!(offset(utc(2024, 1, 15, 12, 0)), Some(hours(-5)));
    assert_eq!(offset(utc(2024, 3, 10, 6, 59)), Some(hours(-5)));
    assert_eq!(offset(utc(2024, 3, 10, 7, 0)), Some(hours(-4)));
    assert_eq!(offset(utc(2024, 11, 3, 5, 59)), Some(hours(-4)));
    assert_eq!(offset(utc(2024, 11, 3, 6, 0)), Some(hours(-5)));
    // New Year in UTC is still the old year's evening in New York.
    assert_eq!(offset(utc(2025, 1, 1, 0, 0)), Some(hours(-5)));
}

#[test]
fn a_reading_outside_any_change_has_one_instant() {
    let zones = zones();
    assert_eq!(
        zones.to_utc(BRUSSELS, at(2024, 7, 1, 12, 0)),
        Some(LocalTime::Single(utc(2024, 7, 1, 10, 0)))
    );
    assert_eq!(
        zones.to_utc(BRUSSELS, at(2024, 1, 15, 12, 0)),
        Some(LocalTime::Single(utc(2024, 1, 15, 11, 0)))
    );
    assert_eq!(
        zones.to_utc(NEW_YORK, at(2024, 7, 1, 12, 0)),
        Some(LocalTime::Single(utc(2024, 7, 1, 16, 0)))
    );
    assert_eq!(
        zones.to_local(NEW_YORK, utc(2024, 1, 15, 12, 0)),
        Some(at(2024, 1, 15, 7, 0))
    );
}

#[test]
fn readings_right_around_a_change_have_one_instant() {
    let zones = zones();
    let single = |zone, local| match zones.to_utc(zone, local) {
        Some(LocalTime::Single(instant)) => instant,
        other => panic!("expected one instant, got {other:?}"),
    };
    // Spring in Brussels: 01:59 is the last minute before the gap, 03:00
    // the first one after it.
    assert_eq!(
        single(BRUSSELS, at(2024, 3, 31, 1, 59)),
        utc(2024, 3, 31, 0, 59)
    );
    assert_eq!(
        single(BRUSSELS, at(2024, 3, 31, 3, 0)),
        utc(2024, 3, 31, 1, 0)
    );
    // Autumn: 01:59 comes before the repeated hour, 03:00 after it.
    assert_eq!(
        single(BRUSSELS, at(2024, 10, 26, 23, 0)),
        utc(2024, 10, 26, 21, 0)
    );
    assert_eq!(
        single(BRUSSELS, at(2024, 10, 27, 1, 59)),
        utc(2024, 10, 26, 23, 59)
    );
    assert_eq!(
        single(BRUSSELS, at(2024, 10, 27, 3, 0)),
        utc(2024, 10, 27, 2, 0)
    );
    assert_eq!(
        single(NEW_YORK, at(2024, 3, 10, 1, 59)),
        utc(2024, 3, 10, 6, 59)
    );
    assert_eq!(
        single(NEW_YORK, at(2024, 3, 10, 3, 0)),
        utc(2024, 3, 10, 7, 0)
    );
    assert_eq!(
        single(NEW_YORK, at(2024, 11, 3, 0, 59)),
        utc(2024, 11, 3, 4, 59)
    );
    assert_eq!(
        single(NEW_YORK, at(2024, 11, 3, 2, 0)),
        utc(2024, 11, 3, 7, 0)
    );
}

#[test]
fn a_skipped_reading_moves_forward_by_the_jump() {
    let zones = zones();
    // 02:30 does not exist; it is read as 03:30 summer time.
    let brussels = zones.to_utc(BRUSSELS, at(2024, 3, 31, 2, 30)).unwrap();
    assert_eq!(brussels, LocalTime::Gap(utc(2024, 3, 31, 1, 30)));
    assert_eq!(
        zones.to_local(BRUSSELS, brussels.instant()),
        Some(at(2024, 3, 31, 3, 30))
    );
    assert_eq!(
        zones.to_utc(BRUSSELS, at(2024, 3, 31, 2, 0)),
        Some(LocalTime::Gap(utc(2024, 3, 31, 1, 0)))
    );
    // The example of RFC 5545: 02:30 on 11 March 2007 is 03:30 EDT.
    let new_york = zones.to_utc(NEW_YORK, at(2007, 3, 11, 2, 30)).unwrap();
    assert_eq!(new_york, LocalTime::Gap(utc(2007, 3, 11, 7, 30)));
    assert_eq!(
        zones.to_local(NEW_YORK, new_york.instant()),
        Some(at(2007, 3, 11, 3, 30))
    );
}

#[test]
fn a_repeated_reading_has_two_instants_and_the_first_one_wins() {
    let zones = zones();
    let brussels = zones.to_utc(BRUSSELS, at(2024, 10, 27, 2, 30)).unwrap();
    assert_eq!(
        brussels,
        LocalTime::Overlap {
            first: utc(2024, 10, 27, 0, 30),
            second: utc(2024, 10, 27, 1, 30),
        }
    );
    assert_eq!(brussels.instant(), utc(2024, 10, 27, 0, 30));
    assert_eq!(
        zones.to_utc(BRUSSELS, at(2024, 10, 27, 2, 0)),
        Some(LocalTime::Overlap {
            first: utc(2024, 10, 27, 0, 0),
            second: utc(2024, 10, 27, 1, 0),
        })
    );
    // The example of RFC 5545: 01:30 on 4 November 2007 is 01:30 EDT.
    let new_york = zones.to_utc(NEW_YORK, at(2007, 11, 4, 1, 30)).unwrap();
    assert_eq!(new_york.instant(), utc(2007, 11, 4, 5, 30));
    assert_eq!(
        new_york,
        LocalTime::Overlap {
            first: utc(2007, 11, 4, 5, 30),
            second: utc(2007, 11, 4, 6, 30),
        }
    );
}

#[test]
fn every_instant_survives_a_trip_through_the_local_clock() {
    let zones = zones();
    for zone in [BRUSSELS, NEW_YORK] {
        // Every quarter of an hour through the autumn change of 2024.
        let mut instant = utc(2024, 10, 26, 12, 0);
        while instant < utc(2024, 11, 4, 12, 0) {
            let local = zones.to_local(zone, instant).unwrap();
            let back = match zones.to_utc(zone, local).unwrap() {
                LocalTime::Single(only) => vec![only],
                LocalTime::Overlap { first, second } => vec![first, second],
                LocalTime::Gap(_) => vec![],
            };
            assert!(back.contains(&instant), "{zone} {local:?}");
            instant = instant.plus(Span::minutes(15));
        }
    }
}

#[test]
fn unknown_zones_have_no_answer() {
    let zones = zones();
    assert_eq!(zones.offset_at("Mars/Olympus", utc(2024, 1, 1, 0, 0)), None);
    assert_eq!(zones.to_utc("Mars/Olympus", at(2024, 1, 1, 0, 0)), None);
    assert_eq!(
        zones.to_local("europe/brussels", utc(2024, 1, 1, 0, 0)),
        None
    );
}

#[test]
fn a_layered_source_asks_the_second_only_when_the_first_is_silent() {
    let named = zones();
    let layered = Layered {
        first: &named,
        then: &FixedZones,
    };
    let noon = utc(2024, 7, 1, 12, 0);
    assert_eq!(layered.offset_at(BRUSSELS, noon), Some(hours(2)));
    assert_eq!(layered.offset_at("UTC", noon), Some(UtcOffset::UTC));
    assert_eq!(layered.offset_at("+03:00", noon), Some(hours(3)));
    assert_eq!(layered.offset_at("Mars/Olympus", noon), None);
    assert_eq!(
        layered.to_utc(BRUSSELS, at(2024, 3, 31, 2, 30)),
        Some(LocalTime::Gap(utc(2024, 3, 31, 1, 30)))
    );
}

#[test]
fn vendor_prefixes_are_stripped_from_zone_names() {
    assert_eq!(
        plain_id("/mozilla.org/20050126_1/Europe/Brussels"),
        "Europe/Brussels"
    );
    assert_eq!(
        plain_id("/freeassociation.sourceforge.net/America/Argentina/Buenos_Aires"),
        "America/Argentina/Buenos_Aires"
    );
    assert_eq!(plain_id("Europe/Brussels"), "Europe/Brussels");
    assert_eq!(plain_id("Romance Standard Time"), "Romance Standard Time");
    assert_eq!(plain_id("/unknown/thing"), "/unknown/thing");
    assert_eq!(plain_id("/Europe"), "/Europe");
    assert_eq!(plain_id(""), "");
}
