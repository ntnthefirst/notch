//! Repeats and places.

use super::tests::{Table, check, context};

const REPEATS: Table = &[
    (
        "elke dag 8u medicatie",
        "[r elke dag] [t 8u] medicatie",
        "2026-03-05 08:00-09:00 repeat=daily | medicatie",
    ),
    (
        "yoga daily 7pm",
        "yoga [r daily] [t 7pm]",
        "2026-03-04 19:00-20:00 repeat=daily | yoga",
    ),
    (
        "maandelijks huur betalen",
        "[r maandelijks] huur betalen",
        "2026-03-04 repeat=monthly | huur betalen",
    ),
    (
        "rent monthly",
        "rent [r monthly]",
        "2026-03-04 repeat=monthly | rent",
    ),
    (
        "verjaardag Mila 3 juni jaarlijks",
        "verjaardag Mila [d 3 juni] [r jaarlijks]",
        "2026-06-03 repeat=yearly | verjaardag Mila",
    ),
    (
        "elk jaar 21 juli nationale feestdag",
        "[r elk jaar] [d 21 juli] nationale feestdag",
        "2026-07-21 repeat=yearly | nationale feestdag",
    ),
    (
        "elke 2 weken vrijdag 16u retro",
        "[r elke 2 weken] [d vrijdag] [t 16u] retro",
        "2026-03-06 16:00-17:00 repeat=weekly/2 | retro",
    ),
    (
        "every other friday 4pm retro",
        "[r every other friday] [t 4pm] retro",
        "2026-03-06 16:00-17:00 repeat=weekly/2:FR | retro",
    ),
    (
        "elke maandag en woensdag 18u sport",
        "[r elke maandag en woensdag] [t 18u] sport",
        "2026-03-04 18:00-19:00 repeat=weekly:MO,WE | sport",
    ),
    (
        "gym every monday, wednesday & friday 6am",
        "gym [r every monday, wednesday & friday] [t 6am]",
        "2026-03-06 06:00-07:00 repeat=weekly:MO,WE,FR | gym",
    ),
    (
        "werkdagen 9u standup",
        "[r werkdagen] [t 9u] standup",
        "2026-03-05 09:00-10:00 repeat=weekly:MO,TU,WE,TH,FR | standup",
    ),
    (
        "iedere vrijdagavond 8u kaarten",
        "[r iedere vrijdagavond] [t 8u] kaarten",
        "2026-03-06 20:00-21:00 repeat=weekly:FR | kaarten",
    ),
    (
        "wekelijks rapport",
        "[r wekelijks] rapport",
        "2026-03-04 repeat=weekly | rapport",
    ),
];

#[test]
fn repeats_are_read() {
    check(&context(), REPEATS);
}

const PLACES: Table = &[
    (
        "lunch met Sam bij Otomat morgen 12u30",
        "lunch met Sam [p bij Otomat] [d morgen] [t 12u30]",
        "2026-03-05 12:30-13:30 @Otomat | lunch met Sam",
    ),
    (
        "concert in de Vooruit zaterdag 20u",
        "concert [p in de Vooruit] [d zaterdag] [t 20u]",
        "2026-03-07 20:00-21:00 @de Vooruit | concert",
    ),
    (
        "overleg @ Kouter 1 morgen 10u",
        "overleg [p @ Kouter 1] [d morgen] [t 10u]",
        "2026-03-05 10:00-11:00 @Kouter 1 | overleg",
    ),
    (
        "team lunch noon friday at Luigi's Pizza",
        "team lunch [t noon] [d friday] [p at Luigi's Pizza]",
        "2026-03-06 12:00-13:00 @Luigi's Pizza | team lunch",
    ),
    (
        "morgenavond eten bij Sam",
        "[d morgenavond] eten [p bij Sam]",
        "2026-03-05 @Sam | eten",
    ),
    (
        "expo in Huis van Alijn, zondag",
        "expo [p in Huis van Alijn], [d zondag]",
        "2026-03-08 @Huis van Alijn | expo",
    ),
    (
        "werken @thuis vrijdag",
        "werken [p @thuis] [d vrijdag]",
        "2026-03-06 @thuis | werken",
    ),
    // Without a capital these can be anything.
    (
        "werken in de tuin zaterdag",
        "werken in de tuin [d zaterdag]",
        "2026-03-07 | werken in de tuin",
    ),
    ("eten bij oma", "eten bij oma", "2026-03-04 | eten bij oma"),
    (
        "movie at home",
        "movie at home",
        "2026-03-04 | movie at home",
    ),
    // A month is not a town.
    (
        "Feest in Maart",
        "Feest in Maart",
        "2026-03-04 | Feest in Maart",
    ),
];

#[test]
fn places_are_read_when_they_are_written_as_names() {
    check(&context(), PLACES);
}
