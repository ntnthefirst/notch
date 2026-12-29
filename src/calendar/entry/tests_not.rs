//! What must not be read into a line, and what holds for every line.

use super::tests::{Table, check, context, marked, shown};
use super::*;
use crate::calendar::limits::MAX_ENTRY_BYTES;

/// Lines in which nothing is a date, a time or a place: they are a whole
/// day today, with the line as the title.
const NOTHING: &[&str] = &[
    "Plan 9",
    "kamer 12",
    "2 broden",
    "31 februari",
    "30 februari feest",
    "32 maart",
    "0 januari",
    "half",
    "kwart",
    "half vol",
    "kwart liter melk",
    "top 10 films",
    "iPhone 15 kopen",
    "Windows 11 installeren",
    "24/7 support",
    "versie 2.5 testen",
    "B12 halen",
    "A4 papier",
    "3 personen",
    "3-4 personen",
    "5 km lopen",
    "12.30",
    "1,5u",
    "25u",
    "12u75",
    "12:75",
    "13pm",
    "0am",
    "week 12",
    "mei 2026",
    "maart",
    "March",
    "om",
    "at",
    "in",
    "@",
    "een uur",
    "van 9 tot 5",
    "9 to 5 the movie",
    "the 5 whys",
    "Zo doen we dat",
    "Ma bellen",
    "do the dishes",
    "sun protection",
    "meet at 3 Main Street",
    "burgers at 5 Guys",
    "rapport over 2025",
    "99 luftballons",
    "1/2/3/4",
    "14/3/5/2026",
    "COVID-19 vaccin",
    "kopen: 6 eieren, 2 liter melk",
    "bel 0471 12 34 56",
    "factuur 2026001",
    "",
    "   ",
];

#[test]
fn numbers_and_words_that_are_no_dates_stay_in_the_title() {
    let today = "2026-03-04";
    for text in NOTHING {
        let reading = read(text, &context());
        assert_eq!(marked(text, &reading), *text, "{text:?}");
        assert_eq!(
            shown(&reading),
            format!("{today} | {}", text.trim()),
            "{text:?}"
        );
    }
}

const BESIDE: Table = &[
    (
        "lunch 31 februari 12u",
        "lunch 31 februari [t 12u]",
        "2026-03-04 12:00-13:00 | lunch 31 februari",
    ),
    ("Plan 9 morgen", "Plan 9 [d morgen]", "2026-03-05 | Plan 9"),
    (
        "kamer 12 vrijdag 14u",
        "kamer 12 [d vrijdag] [t 14u]",
        "2026-03-06 14:00-15:00 | kamer 12",
    ),
    (
        "2 broden halen morgen",
        "2 broden halen [d morgen]",
        "2026-03-05 | 2 broden halen",
    ),
    (
        "afspraak met Jan 12u",
        "afspraak met Jan [t 12u]",
        "2026-03-04 12:00-13:00 | afspraak met Jan",
    ),
    (
        "lunch met Jan 3 maart",
        "lunch met Jan [d 3 maart]",
        "2027-03-03 | lunch met Jan",
    ),
    (
        "call with April 3pm",
        "call with April [t 3pm]",
        "2026-03-04 15:00-16:00 | call with April",
    ),
    // Minutes say nothing about a day without a time.
    (
        "30 min joggen",
        "30 min joggen",
        "2026-03-04 | 30 min joggen",
    ),
    // A second day or time is not the one that counts.
    (
        "maandag overleg over dinsdag",
        "[d maandag] overleg over dinsdag",
        "2026-03-09 | overleg over dinsdag",
    ),
    (
        "14u vergadering 16u bellen",
        "[t 14u] vergadering 16u bellen",
        "2026-03-04 14:00-15:00 | vergadering 16u bellen",
    ),
    (
        "overleg 14u-16u 2u",
        "overleg [t 14u-16u] 2u",
        "2026-03-04 14:00-16:00 | overleg 2u",
    ),
    // No space, no reading: "morgen12u" is one word to the user.
    (
        "lunch morgen12u",
        "lunch morgen12u",
        "2026-03-04 | lunch morgen12u",
    ),
    (
        "3pm - 5 people",
        "[t 3pm] - 5 people",
        "2026-03-04 15:00-16:00 | 5 people",
    ),
];

#[test]
fn what_is_not_understood_stays_beside_what_is() {
    check(&context(), BESIDE);
}

#[test]
fn a_line_that_is_too_long_is_only_a_title() {
    let long = format!("morgen 12u {}", "x".repeat(MAX_ENTRY_BYTES));
    let reading = read(&long, &context());
    assert!(reading.parts.is_empty());
    assert_eq!(reading.draft.summary, long);
    assert_eq!(shown(&reading), format!("2026-03-04 | {long}"));
}

/// Lines that hold whatever a keyboard can produce.
const ODD: &[&str] = &[
    "\u{10348} morgen 12u \u{10348}",
    "caf\u{e9} \u{e0} 15u \u{2013} 16u",
    "\u{65e5}\u{672c}\u{8a9e} 3 juni",
    "morgen\t12u\nlunch",
    "12u12u12u12u",
    "----",
    "@@@ @ @",
    "om om om 3 3 3",
    "elke elke elke",
    "half half 3",
    "van van 9u tot tot 10u",
    "9u-",
    "-9u",
    "::::30",
    "99999999999999999999 uur",
    "in in in de de de",
    "'s avonds 's morgens",
    "e\u{301}e\u{301}n uur",
    "for for an an hour",
    "every other other week",
    "3/3/3/3/3/3",
    "31/12/9999 23u",
    "1/1/0001",
    "over 999 dagen",
    "over 999 weken",
];

/// Every line a user passes through while typing a sentence, and a few
/// odd ones: nothing panics, and the parts lie in the text, in order,
/// without overlap.

#[test]
fn every_line_gives_parts_that_lie_in_the_text() {
    let sentences = [
        "lunch met Sam bij Otomat morgen van 12u30 tot 14u, elke week",
        "Conference June 3rd, 2027 9am-5pm for 3 days at Campus Noord every year",
        "vrijdagavond kwart voor 8 \u{e9}\u{e9}n uurtje film @ Sphinx",
    ];
    let typed = sentences.iter().flat_map(|sentence| {
        sentence
            .char_indices()
            .map(|(end, _)| &sentence[..end])
            .chain([*sentence])
    });
    for text in typed.chain(ODD.iter().copied()) {
        let reading = read(text, &context());
        let mut at = 0;
        for part in &reading.parts {
            assert!(part.range.start >= at, "{text:?}");
            assert!(part.range.start < part.range.end, "{text:?}");
            assert!(text.get(part.range.clone()).is_some(), "{text:?}");
            at = part.range.end;
        }
        // The title holds nothing that the line did not.
        assert!(reading.draft.summary.len() <= text.len(), "{text:?}");
    }
}

#[test]
fn the_same_line_is_read_differently_as_the_day_goes_on() {
    let evening = Context {
        now: crate::calendar::testing::at(2026, 3, 4, 21, 0),
        ..context()
    };
    check(
        &evening,
        &[
            (
                "lunch 12u",
                "lunch [t 12u]",
                "2026-03-05 12:00-13:00 | lunch",
            ),
            (
                "laat 23u",
                "laat [t 23u]",
                "2026-03-04 23:00-00:00+1 | laat",
            ),
            // A repeat on days of the week starts on the first of them
            // that is still to come.
            (
                "elke woensdag 20u koor",
                "[r elke woensdag] [t 20u] koor",
                "2026-03-11 20:00-21:00 repeat=weekly:WE | koor",
            ),
        ],
    );
}
