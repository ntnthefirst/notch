//! The Dutch and English words of dates, times and repeats, in lower case,
//! as the scanner hands words over. Both languages are read at once: people
//! mix them, and the display language says little about how somebody types.
//!
//! Short forms that are words of their own are left out on purpose: `zo`,
//! `do` and `ma` are not days here, and neither are `sat` and `sun`.

use super::found::DayPart;
use crate::calendar::date::Weekday;
use crate::calendar::rrule::Frequency;

const MONTHS: &[(&str, u8)] = &[
    ("januari", 1),
    ("january", 1),
    ("jan", 1),
    ("februari", 2),
    ("february", 2),
    ("feb", 2),
    ("maart", 3),
    ("march", 3),
    ("mrt", 3),
    ("mar", 3),
    ("april", 4),
    ("apr", 4),
    ("mei", 5),
    ("may", 5),
    ("juni", 6),
    ("june", 6),
    ("jun", 6),
    ("juli", 7),
    ("july", 7),
    ("jul", 7),
    ("augustus", 8),
    ("august", 8),
    ("aug", 8),
    ("september", 9),
    ("sept", 9),
    ("sep", 9),
    ("oktober", 10),
    ("october", 10),
    ("okt", 10),
    ("oct", 10),
    ("november", 11),
    ("nov", 11),
    ("december", 12),
    ("dec", 12),
];

const WEEKDAYS: &[(&str, Weekday)] = &[
    ("maandag", Weekday::Monday),
    ("monday", Weekday::Monday),
    ("dinsdag", Weekday::Tuesday),
    ("tuesday", Weekday::Tuesday),
    ("woensdag", Weekday::Wednesday),
    ("wednesday", Weekday::Wednesday),
    ("donderdag", Weekday::Thursday),
    ("thursday", Weekday::Thursday),
    ("vrijdag", Weekday::Friday),
    ("friday", Weekday::Friday),
    ("zaterdag", Weekday::Saturday),
    ("saturday", Weekday::Saturday),
    ("zondag", Weekday::Sunday),
    ("sunday", Weekday::Sunday),
];

/// Words for a day counted from today, some with a part of the day.
const DAYS: &[(&str, i64, Option<DayPart>)] = &[
    ("vandaag", 0, None),
    ("today", 0, None),
    ("morgen", 1, None),
    ("tomorrow", 1, None),
    ("overmorgen", 2, None),
    ("vanochtend", 0, Some(DayPart::Morning)),
    ("vanmorgen", 0, Some(DayPart::Morning)),
    ("vanmiddag", 0, Some(DayPart::Afternoon)),
    ("vanavond", 0, Some(DayPart::Evening)),
    ("tonight", 0, Some(DayPart::Evening)),
    ("morgenochtend", 1, Some(DayPart::Morning)),
    ("morgenvroeg", 1, Some(DayPart::Morning)),
    ("morgenmiddag", 1, Some(DayPart::Afternoon)),
    ("morgenavond", 1, Some(DayPart::Evening)),
];

/// Parts of the day, as a word after a day and as the end of a Dutch
/// compound such as `vrijdagavond`. Longer endings stand before the ones
/// they end in.
const PARTS: &[(&str, DayPart)] = &[
    ("voormiddag", DayPart::Morning),
    ("namiddag", DayPart::Afternoon),
    ("ochtend", DayPart::Morning),
    ("morgen", DayPart::Morning),
    ("middag", DayPart::Afternoon),
    ("avond", DayPart::Evening),
    ("morning", DayPart::Morning),
    ("afternoon", DayPart::Afternoon),
    ("evening", DayPart::Evening),
    ("night", DayPart::Evening),
];

/// The hours of a clock face written out, for `half drie`.
const NUMBERS: &[(&str, u32)] = &[
    ("een", 1),
    ("\u{e9}\u{e9}n", 1),
    ("one", 1),
    ("twee", 2),
    ("two", 2),
    ("drie", 3),
    ("three", 3),
    ("vier", 4),
    ("four", 4),
    ("vijf", 5),
    ("five", 5),
    ("zes", 6),
    ("six", 6),
    ("zeven", 7),
    ("seven", 7),
    ("acht", 8),
    ("eight", 8),
    ("negen", 9),
    ("nine", 9),
    ("tien", 10),
    ("ten", 10),
    ("elf", 11),
    ("eleven", 11),
    ("twaalf", 12),
    ("twelve", 12),
];

/// Words that say on their own how often something repeats.
const ADVERBS: &[(&str, Frequency)] = &[
    ("dagelijks", Frequency::Daily),
    ("daily", Frequency::Daily),
    ("wekelijks", Frequency::Weekly),
    ("weekly", Frequency::Weekly),
    ("maandelijks", Frequency::Monthly),
    ("monthly", Frequency::Monthly),
    ("jaarlijks", Frequency::Yearly),
    ("yearly", Frequency::Yearly),
    ("annually", Frequency::Yearly),
];

/// What can follow `elke` or `every`, one or several.
const PERIODS: &[(&str, Frequency)] = &[
    ("dag", Frequency::Daily),
    ("dagen", Frequency::Daily),
    ("day", Frequency::Daily),
    ("days", Frequency::Daily),
    ("week", Frequency::Weekly),
    ("weken", Frequency::Weekly),
    ("weeks", Frequency::Weekly),
    ("maand", Frequency::Monthly),
    ("maanden", Frequency::Monthly),
    ("month", Frequency::Monthly),
    ("months", Frequency::Monthly),
    ("jaar", Frequency::Yearly),
    ("jaren", Frequency::Yearly),
    ("year", Frequency::Yearly),
    ("years", Frequency::Yearly),
];

/// Words that announce a day.
pub(super) const ON: &[&str] = &["op", "on"];
/// Words that announce a time.
pub(super) const AT: &[&str] = &["om", "at"];
/// Words that open a span of time.
pub(super) const FROM: &[&str] = &["van", "from"];
/// Words between the two times of a span.
pub(super) const UNTIL: &[&str] = &["tot", "to", "until", "till"];
/// Dashes between the two times of a span.
pub(super) const DASHES: &[char] = &['-', '\u{2013}', '\u{2014}'];
/// `12u`, `12h`, `12 uur`: a time, or a number of hours.
pub(super) const HOUR_MARKS: &[&str] = &["u", "h", "uur"];
/// Marks of the first and the second half of the day.
pub(super) const MORNING: &str = "am";
pub(super) const AFTERNOON: &str = "pm";
/// What follows a day number in `3rd`, `1st`, `2de` or `1ste`.
pub(super) const ORDINALS: &[&str] = &["e", "de", "ste", "st", "nd", "rd", "th"];
pub(super) const NEXT: &[&str] = &["volgende", "next"];
pub(super) const THIS: &[&str] = &["deze", "this"];
pub(super) const COMING: &[&str] = &["komende", "aanstaande", "coming"];
pub(super) const WEEK: &[&str] = &["week"];
pub(super) const EVERY: &[&str] = &["elke", "elk", "iedere", "ieder", "every", "each"];
/// `every other week`.
pub(super) const OTHER: &[&str] = &["other", "andere"];
pub(super) const AND: &[&str] = &["en", "and"];
pub(super) const WORKDAY: &[&str] = &["werkdag", "weekdag", "weekday"];
pub(super) const WORKDAYS: &[&str] = &["werkdagen", "weekdagen", "weekdays"];
/// Words that announce how long something lasts.
pub(super) const FOR: &[&str] = &["for", "gedurende"];
/// Words that announce how long from now something starts.
pub(super) const IN: &[&str] = &["in", "over"];
/// One, as an article: `an hour`, `een dag`.
pub(super) const ONE: &[&str] = &["een", "\u{e9}\u{e9}n", "a", "an"];
pub(super) const MINUTES: &[&str] = &["min", "mins", "minuut", "minuten", "minute", "minutes"];
/// Hours that can only be a length, never a time of day.
pub(super) const HOURS: &[&str] = &["hour", "hours", "uren", "hr", "hrs"];
pub(super) const DAY_UNITS: &[&str] = &["dag", "dagen", "day", "days"];
pub(super) const WEEK_UNITS: &[&str] = &["week", "weken", "weeks"];
/// Words a place can follow.
pub(super) const PLACE: &[&str] = &["in", "bij", "at"];
pub(super) const ARTICLES: &[&str] = &["de", "het", "den", "the"];
/// Small words inside the name of a place: `Huis van Alijn`.
pub(super) const NAME_PARTS: &[&str] = &[
    "van", "de", "der", "den", "het", "of", "the", "la", "le", "du",
];

fn lookup<T: Copy>(table: &[(&str, T)], word: &str) -> Option<T> {
    table
        .iter()
        .find(|(name, _)| *name == word)
        .map(|&(_, value)| value)
}

pub(super) fn month(word: &str) -> Option<u8> {
    lookup(MONTHS, word)
}

pub(super) fn weekday(word: &str) -> Option<Weekday> {
    lookup(WEEKDAYS, word)
}

/// A weekday, alone or in a Dutch compound with a part of the day.
pub(super) fn weekday_and_part(word: &str) -> Option<(Weekday, Option<DayPart>)> {
    if let Some(day) = weekday(word) {
        return Some((day, None));
    }
    PARTS.iter().find_map(|&(ending, part)| {
        let day = weekday(word.strip_suffix(ending)?)?;
        Some((day, Some(part)))
    })
}

/// A day counted from today: how many days ahead, and the part of the day
/// the word names.
pub(super) fn day(word: &str) -> Option<(i64, Option<DayPart>)> {
    DAYS.iter()
        .find(|(name, ..)| *name == word)
        .map(|&(_, ahead, part)| (ahead, part))
}

pub(super) fn part(word: &str) -> Option<DayPart> {
    lookup(PARTS, word)
}

pub(super) fn number(word: &str) -> Option<u32> {
    lookup(NUMBERS, word)
}

pub(super) fn adverb(word: &str) -> Option<Frequency> {
    lookup(ADVERBS, word)
}

pub(super) fn period(word: &str) -> Option<Frequency> {
    lookup(PERIODS, word)
}

/// Whether a word names a day, a month or a part of the day, which makes
/// it no name for a place.
pub(super) fn is_date_word(word: &str) -> bool {
    month(word).is_some()
        || weekday_and_part(word).is_some()
        || day(word).is_some()
        || part(word).is_some()
        || word == "noon"
}
