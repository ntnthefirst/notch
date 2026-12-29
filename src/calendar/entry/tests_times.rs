//! Times and spans, one way of writing them per line.

use super::tests::{Table, check, context};

const AS_WRITTEN: Table = &[
    (
        "lunch 12u",
        "lunch [t 12u]",
        "2026-03-04 12:00-13:00 | lunch",
    ),
    (
        "lunch 12u30",
        "lunch [t 12u30]",
        "2026-03-04 12:30-13:30 | lunch",
    ),
    (
        "lunch 12:30",
        "lunch [t 12:30]",
        "2026-03-04 12:30-13:30 | lunch",
    ),
    (
        "lunch 12h30",
        "lunch [t 12h30]",
        "2026-03-04 12:30-13:30 | lunch",
    ),
    (
        "lunch 12 uur",
        "lunch [t 12 uur]",
        "2026-03-04 12:00-13:00 | lunch",
    ),
    (
        "tandarts 14.30 uur",
        "tandarts [t 14.30 uur]",
        "2026-03-04 14:30-15:30 | tandarts",
    ),
    (
        "trein 23:59",
        "trein [t 23:59]",
        "2026-03-04 23:59-00:59+1 | trein",
    ),
    // A time that has gone by today is tomorrow's.
    (
        "ontbijt 8u",
        "ontbijt [t 8u]",
        "2026-03-05 08:00-09:00 | ontbijt",
    ),
    ("nu 10:00", "nu [t 10:00]", "2026-03-05 10:00-11:00 | nu"),
    (
        "vlucht 0:15",
        "vlucht [t 0:15]",
        "2026-03-05 00:15-01:15 | vlucht",
    ),
];

#[test]
fn times_on_the_24_hour_clock_are_read_as_written() {
    check(&context(), AS_WRITTEN);
}

const AM_AND_PM: Table = &[
    ("call 3pm", "call [t 3pm]", "2026-03-04 15:00-16:00 | call"),
    (
        "call 3 pm",
        "call [t 3 pm]",
        "2026-03-04 15:00-16:00 | call",
    ),
    (
        "call 3:30pm",
        "call [t 3:30pm]",
        "2026-03-04 15:30-16:30 | call",
    ),
    (
        "call 3.30pm",
        "call [t 3.30pm]",
        "2026-03-04 15:30-16:30 | call",
    ),
    (
        "lunch 12pm",
        "lunch [t 12pm]",
        "2026-03-04 12:00-13:00 | lunch",
    ),
    (
        "flight 12am",
        "flight [t 12am]",
        "2026-03-05 00:00-01:00 | flight",
    ),
    (
        "run at 11am",
        "run [t at 11am]",
        "2026-03-04 11:00-12:00 | run",
    ),
    (
        "lunch noon",
        "lunch [t noon]",
        "2026-03-04 12:00-13:00 | lunch",
    ),
];

#[test]
fn am_and_pm_say_which_half_of_the_day() {
    check(&context(), AM_AND_PM);
}

const TWELVE_HOURS: Table = &[
    (
        "koffie half 3",
        "koffie [t half 3]",
        "2026-03-04 14:30-15:30 | koffie",
    ),
    (
        "koffie half drie",
        "koffie [t half drie]",
        "2026-03-04 14:30-15:30 | koffie",
    ),
    (
        "lunch half 1",
        "lunch [t half 1]",
        "2026-03-04 12:30-13:30 | lunch",
    ),
    (
        "kwart voor 9 ontbijt",
        "[t kwart voor 9] ontbijt",
        "2026-03-05 08:45-09:45 | ontbijt",
    ),
    (
        "kwart over 3 thee",
        "[t kwart over 3] thee",
        "2026-03-04 15:15-16:15 | thee",
    ),
    (
        "kwart voor 7 eten",
        "[t kwart voor 7] eten",
        "2026-03-04 18:45-19:45 | eten",
    ),
    (
        "review half past 3",
        "review [t half past 3]",
        "2026-03-04 15:30-16:30 | review",
    ),
    (
        "quarter to 5 pickup",
        "[t quarter to 5] pickup",
        "2026-03-04 16:45-17:45 | pickup",
    ),
    (
        "quarter past twelve lunch",
        "[t quarter past twelve] lunch",
        "2026-03-04 12:15-13:15 | lunch",
    ),
    (
        "bellen om 3",
        "bellen [t om 3]",
        "2026-03-04 15:00-16:00 | bellen",
    ),
    (
        "zwemmen om 7",
        "zwemmen [t om 7]",
        "2026-03-05 07:00-08:00 | zwemmen",
    ),
    (
        "diner om 19",
        "diner [t om 19]",
        "2026-03-04 19:00-20:00 | diner",
    ),
    (
        "call at 3 tomorrow",
        "call [t at 3] [d tomorrow]",
        "2026-03-05 15:00-16:00 | call",
    ),
];

#[test]
fn readings_on_a_12_hour_clock_fall_in_the_day() {
    check(&context(), TWELVE_HOURS);
}

const DAY_PARTS: Table = &[
    (
        "etentje vanavond 8u",
        "etentje [d vanavond] [t 8u]",
        "2026-03-04 20:00-21:00 | etentje",
    ),
    (
        "vrijdagavond half 8 film",
        "[d vrijdagavond] [t half 8] film",
        "2026-03-06 19:30-20:30 | film",
    ),
    (
        "deze namiddag 4u afhalen",
        "[d deze namiddag] [t 4u] afhalen",
        "2026-03-04 16:00-17:00 | afhalen",
    ),
    (
        "morgenochtend half 7 lopen",
        "[d morgenochtend] [t half 7] lopen",
        "2026-03-05 06:30-07:30 | lopen",
    ),
    (
        "tomorrow evening 8:30 drinks",
        "[d tomorrow evening] [t 8:30] drinks",
        "2026-03-05 20:30-21:30 | drinks",
    ),
    (
        "tonight at 9 movie",
        "[d tonight] [t at 9] movie",
        "2026-03-04 21:00-22:00 | movie",
    ),
    // What says its own half of the day keeps it.
    (
        "vanavond 20u film",
        "[d vanavond] [t 20u] film",
        "2026-03-04 20:00-21:00 | film",
    ),
    (
        "tonight 11am correction",
        "[d tonight] [t 11am] correction",
        "2026-03-04 11:00-12:00 | correction",
    ),
    (
        "saturday morning market",
        "[d saturday morning] market",
        "2026-03-07 | market",
    ),
];

#[test]
fn a_part_of_the_day_moves_the_time_into_it() {
    check(&context(), DAY_PARTS);
}

const SPANS: Table = &[
    (
        "overleg 14u-15u30",
        "overleg [t 14u-15u30]",
        "2026-03-04 14:00-15:30 | overleg",
    ),
    (
        "overleg 14u - 15u30",
        "overleg [t 14u - 15u30]",
        "2026-03-04 14:00-15:30 | overleg",
    ),
    (
        "overleg 14:00\u{2013}15:30",
        "overleg [t 14:00\u{2013}15:30]",
        "2026-03-04 14:00-15:30 | overleg",
    ),
    (
        "kantoor 9-17u",
        "kantoor [t 9-17u]",
        "2026-03-05 09:00-17:00 | kantoor",
    ),
    (
        "kantoor 13-17u",
        "kantoor [t 13-17u]",
        "2026-03-04 13:00-17:00 | kantoor",
    ),
    (
        "werk 9u tot 5u",
        "werk [t 9u tot 5u]",
        "2026-03-05 09:00-17:00 | werk",
    ),
    (
        "les 14u tot 16",
        "les [t 14u tot 16]",
        "2026-03-04 14:00-16:00 | les",
    ),
    (
        "nachtdienst 22u-6u",
        "nachtdienst [t 22u-6u]",
        "2026-03-04 22:00-06:00+1 | nachtdienst",
    ),
    (
        "flight 11pm-2am",
        "flight [t 11pm-2am]",
        "2026-03-04 23:00-02:00+1 | flight",
    ),
    (
        "brunch 11-1pm sunday",
        "brunch [t 11-1pm] [d sunday]",
        "2026-03-08 11:00-13:00 | brunch",
    ),
    (
        "class 3pm-5",
        "class [t 3pm-5]",
        "2026-03-04 15:00-17:00 | class",
    ),
    (
        "shift from 9am to 5pm",
        "shift [t from 9am to 5pm]",
        "2026-03-05 09:00-17:00 | shift",
    ),
    (
        "koffie half 3 tot 4u",
        "koffie [t half 3 tot 4u]",
        "2026-03-04 14:30-16:00 | koffie",
    ),
    (
        "vanavond 8u-10u film",
        "[d vanavond] [t 8u-10u] film",
        "2026-03-04 20:00-22:00 | film",
    ),
];

#[test]
fn spans_have_a_start_and_an_end() {
    check(&context(), SPANS);
}
