//! How long something lasts, and how long from now it starts.

use super::tests::{Table, check, context};

const LENGTHS: Table = &[
    (
        "joggen morgen 7u 30 min",
        "joggen [d morgen] [t 7u] [l 30 min]",
        "2026-03-05 07:00-07:30 | joggen",
    ),
    (
        "vergadering 14u 2u",
        "vergadering [t 14u] [l 2u]",
        "2026-03-04 14:00-16:00 | vergadering",
    ),
    (
        "2u vergaderen om 14u",
        "[l 2u] vergaderen [t om 14u]",
        "2026-03-04 14:00-16:00 | vergaderen",
    ),
    (
        "film 20u 1u45",
        "film [t 20u] [l 1u45]",
        "2026-03-04 20:00-21:45 | film",
    ),
    (
        "een kwartier pauze om 15u",
        "[l een kwartier] pauze [t om 15u]",
        "2026-03-04 15:00-15:15 | pauze",
    ),
    (
        "overleg 11u anderhalf uur",
        "overleg [t 11u] [l anderhalf uur]",
        "2026-03-04 11:00-12:30 | overleg",
    ),
    (
        "standup 9:30 for 15 minutes",
        "standup [t 9:30] [l for 15 minutes]",
        "2026-03-05 09:30-09:45 | standup",
    ),
    (
        "call 3pm for an hour",
        "call [t 3pm] [l for an hour]",
        "2026-03-04 15:00-16:00 | call",
    ),
    (
        "nap 2pm half an hour",
        "nap [t 2pm] [l half an hour]",
        "2026-03-04 14:00-14:30 | nap",
    ),
    (
        "workshop 13u gedurende 3u",
        "workshop [t 13u] [l gedurende 3u]",
        "2026-03-04 13:00-16:00 | workshop",
    ),
    (
        "conferentie 3 juni 2 dagen",
        "conferentie [d 3 juni] [l 2 dagen]",
        "2026-06-03 x2 | conferentie",
    ),
    (
        "vakantie 1 juli 2 weken",
        "vakantie [d 1 juli] [l 2 weken]",
        "2026-07-01 x14 | vakantie",
    ),
    (
        "retreat friday 9am for 2 days",
        "retreat [d friday] [t 9am] [l for 2 days]",
        "2026-03-06 09:00-09:00+2 | retreat",
    ),
];

#[test]
fn lengths_set_the_end() {
    check(&context(), LENGTHS);
}

const FROM_NOW: Table = &[
    (
        "over 2 uur bellen met Jan",
        "[t over 2 uur] bellen met Jan",
        "2026-03-04 12:00-13:00 | bellen met Jan",
    ),
    (
        "in 30 minutes call Bob",
        "[t in 30 minutes] call Bob",
        "2026-03-04 10:30-11:30 | call Bob",
    ),
    (
        "over een kwartier vertrekken",
        "[t over een kwartier] vertrekken",
        "2026-03-04 10:15-11:15 | vertrekken",
    ),
    (
        "over 3 dagen pakket ophalen",
        "[d over 3 dagen] pakket ophalen",
        "2026-03-07 | pakket ophalen",
    ),
    (
        "in 2 weeks dentist",
        "[d in 2 weeks] dentist",
        "2026-03-18 | dentist",
    ),
    // With a day or a time of its own the line needs no other start.
    (
        "morgen over 2 uur",
        "[d morgen] over 2 uur",
        "2026-03-05 | over 2 uur",
    ),
];

#[test]
fn a_length_from_now_sets_the_start() {
    check(&context(), FROM_NOW);
}
