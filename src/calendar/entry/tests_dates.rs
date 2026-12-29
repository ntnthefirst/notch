//! Days: counted from today, with and without a year, and as numbers.

use super::tests::{Table, check, context};
use super::*;

const DAYS: Table = &[
    // Today is a Wednesday.
    ("woensdag lunch", "[d woensdag] lunch", "2026-03-11 | lunch"),
    (
        "deze woensdag lunch",
        "[d deze woensdag] lunch",
        "2026-03-04 | lunch",
    ),
    (
        "komende zaterdag feest",
        "[d komende zaterdag] feest",
        "2026-03-07 | feest",
    ),
    (
        "volgende vrijdag etentje",
        "[d volgende vrijdag] etentje",
        "2026-03-13 | etentje",
    ),
    (
        "volgende week dinsdag 10u kapper",
        "[d volgende week dinsdag] [t 10u] kapper",
        "2026-03-10 10:00-11:00 | kapper",
    ),
    (
        "next monday review",
        "[d next monday] review",
        "2026-03-09 | review",
    ),
    (
        "overmorgen verhuizen",
        "[d overmorgen] verhuizen",
        "2026-03-06 | verhuizen",
    ),
    // A date without a year is the next one.
    ("oma 3 januari", "oma [d 3 januari]", "2027-01-03 | oma"),
    (
        "vandaag is 4 maart",
        "[d vandaag] is 4 maart",
        "2026-03-04 | is 4 maart",
    ),
    ("feest 4 maart", "feest [d 4 maart]", "2026-03-04 | feest"),
    ("feest 3 maart", "feest [d 3 maart]", "2027-03-03 | feest"),
    (
        "schrikkeldag 29 februari",
        "schrikkeldag [d 29 februari]",
        "2028-02-29 | schrikkeldag",
    ),
    (
        "5 dec sinterklaas",
        "[d 5 dec] sinterklaas",
        "2026-12-05 | sinterklaas",
    ),
    (
        "1ste mei optocht",
        "[d 1ste mei] optocht",
        "2026-05-01 | optocht",
    ),
];

#[test]
fn days_are_counted_from_today() {
    check(&context(), DAYS);
}

const DAY_FIRST: Table = &[
    (
        "tandarts 14/3 om 9u",
        "tandarts [d 14/3] [t om 9u]",
        "2026-03-14 09:00-10:00 | tandarts",
    ),
    (
        "afspraak 14-3-2027",
        "afspraak [d 14-3-2027]",
        "2027-03-14 | afspraak",
    ),
    (
        "afspraak 14.03.27",
        "afspraak [d 14.03.27]",
        "2027-03-14 | afspraak",
    ),
    (
        "deadline 2026-04-01",
        "deadline [d 2026-04-01]",
        "2026-04-01 | deadline",
    ),
    ("oudjaar 31/12", "oudjaar [d 31/12]", "2026-12-31 | oudjaar"),
    // The fourteenth month does not exist.
    ("pi day 3/14", "pi day 3/14", "2026-03-04 | pi day 3/14"),
];

const MONTH_FIRST: Table = &[
    ("pi day 3/14", "pi day [d 3/14]", "2026-03-14 | pi day"),
    (
        "taxes 4/15/2027",
        "taxes [d 4/15/2027]",
        "2027-04-15 | taxes",
    ),
    (
        "release 2026-04-01",
        "release [d 2026-04-01]",
        "2026-04-01 | release",
    ),
    ("party 14/3", "party 14/3", "2026-03-04 | party 14/3"),
];

const YEAR_FIRST: Table = &[
    ("hanami 3/28", "hanami [d 3/28]", "2026-03-28 | hanami"),
    ("trip 27/4/2", "trip [d 27/4/2]", "2027-04-02 | trip"),
];

#[test]
fn numeric_dates_follow_the_order_of_the_region() {
    let region = |order: DateOrder| Context { order, ..context() };
    check(&region(DateOrder::DayMonthYear), DAY_FIRST);
    check(&region(DateOrder::MonthDayYear), MONTH_FIRST);
    check(&region(DateOrder::YearMonthDay), YEAR_FIRST);
}
