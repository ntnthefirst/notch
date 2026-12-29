//! The words and codes that tell an address from other short text.

use super::Shape;

/// The fifty states and the federal district, as the post writes them.
const STATES: &[&str] = &[
    "AL", "AK", "AZ", "AR", "CA", "CO", "CT", "DE", "DC", "FL", "GA", "HI", "ID", "IL", "IN", "IA",
    "KS", "KY", "LA", "ME", "MD", "MA", "MI", "MN", "MS", "MO", "MT", "NE", "NV", "NH", "NJ", "NM",
    "NY", "NC", "ND", "OH", "OK", "OR", "PA", "RI", "SC", "SD", "TN", "TX", "UT", "VT", "VA", "WA",
    "WV", "WI", "WY",
];

/// How a country is written on the last line of an address, in lower case.
const COUNTRIES: &[(&str, Shape)] = &[
    ("belgi\u{eb}", Shape::Belgian),
    ("belgie", Shape::Belgian),
    ("belgium", Shape::Belgian),
    ("belgique", Shape::Belgian),
    ("belgien", Shape::Belgian),
    ("nederland", Shape::Dutch),
    ("netherlands", Shape::Dutch),
    ("the netherlands", Shape::Dutch),
    ("usa", Shape::American),
    ("u.s.a.", Shape::American),
    ("us", Shape::American),
    ("united states", Shape::American),
    ("united states of america", Shape::American),
    ("verenigde staten", Shape::American),
];

/// What Dutch and German street names in Belgium end in.
const STREET_ENDINGS: &[&str] = &[
    "straat",
    "laan",
    "weg",
    "plein",
    "lei",
    "dreef",
    "baan",
    "markt",
    "kaai",
    "vest",
    "singel",
    "dijk",
    "pad",
    "hof",
    "gracht",
    "kade",
    "plaats",
    "poort",
    "wal",
    "park",
    "berg",
    "veld",
    "vaart",
    "brug",
    "steeg",
    "wijk",
    "ring",
    "dam",
    "stra\u{df}e",
    "strasse",
    "platz",
    "gasse",
];

/// Whole words that name a kind of street, mostly French.
const STREET_WORDS: &[&str] = &[
    "rue",
    "avenue",
    "boulevard",
    "chauss\u{e9}e",
    "chaussee",
    "place",
    "all\u{e9}e",
    "allee",
    "chemin",
    "quai",
    "square",
    "impasse",
    "clos",
    "dr\u{e8}ve",
    "dreve",
    "route",
    "voie",
    "sentier",
    "cours",
    "dorp",
];

/// Words before a box number in Belgium: `bus 3`, `bte 3`.
const BOX_WORDS: &[&str] = &["bus", "bte", "bo\u{ee}te", "boite", "box"];

/// Words before the number of a flat or office in the United States.
const UNIT_WORDS: &[&str] = &[
    "apt",
    "apartment",
    "suite",
    "ste",
    "unit",
    "floor",
    "fl",
    "room",
    "rm",
];

pub(super) fn is_state(word: &str) -> bool {
    STATES.contains(&word)
}

/// The country a last line names, if it is one.
pub(super) fn country(line: &str) -> Option<Shape> {
    let lowered = line.to_lowercase();
    COUNTRIES
        .iter()
        .find(|(name, _)| *name == lowered)
        .map(|&(_, shape)| shape)
}

/// Whether a word of a street name says it is a street.
pub(super) fn names_a_street(word: &str) -> bool {
    let lowered = word.to_lowercase();
    STREET_WORDS.contains(&lowered.as_str())
        || STREET_ENDINGS
            .iter()
            .any(|ending| lowered.ends_with(ending))
}

pub(super) fn is_box_word(word: &str) -> bool {
    BOX_WORDS.contains(&word.to_lowercase().as_str())
}

pub(super) fn is_unit_word(word: &str) -> bool {
    let lowered = word.to_lowercase();
    UNIT_WORDS.contains(&lowered.trim_end_matches('.'))
}
