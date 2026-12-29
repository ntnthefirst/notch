//! The Dutch and English words of dates: months, days and a few more.
//! All in lower case, as the scanner hands words over.

/// A day of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

const MONTHS: &[(&str, u32)] = &[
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
    ("ma", Weekday::Monday),
    ("mon", Weekday::Monday),
    ("dinsdag", Weekday::Tuesday),
    ("tuesday", Weekday::Tuesday),
    ("di", Weekday::Tuesday),
    ("tue", Weekday::Tuesday),
    ("tues", Weekday::Tuesday),
    ("woensdag", Weekday::Wednesday),
    ("wednesday", Weekday::Wednesday),
    ("wo", Weekday::Wednesday),
    ("wed", Weekday::Wednesday),
    ("donderdag", Weekday::Thursday),
    ("thursday", Weekday::Thursday),
    ("do", Weekday::Thursday),
    ("thu", Weekday::Thursday),
    ("thur", Weekday::Thursday),
    ("thurs", Weekday::Thursday),
    ("vrijdag", Weekday::Friday),
    ("friday", Weekday::Friday),
    ("vr", Weekday::Friday),
    ("fri", Weekday::Friday),
    ("zaterdag", Weekday::Saturday),
    ("saturday", Weekday::Saturday),
    ("za", Weekday::Saturday),
    ("sat", Weekday::Saturday),
    ("zondag", Weekday::Sunday),
    ("sunday", Weekday::Sunday),
    ("zo", Weekday::Sunday),
    ("sun", Weekday::Sunday),
];

/// Days from today.
const RELATIVE_DAYS: &[(&str, u8)] = &[
    ("vandaag", 0),
    ("today", 0),
    ("morgen", 1),
    ("tomorrow", 1),
    ("overmorgen", 2),
];

/// What follows a day number in `29th`, `1st`, `2de` or `1ste`.
pub(super) const ORDINALS: &[&str] = &["st", "nd", "rd", "th", "e", "de", "ste"];

/// Words that announce a time after a day.
pub(super) const AT: &[&str] = &["om", "at"];
/// Words that announce a day after a time.
pub(super) const ON: &[&str] = &["op", "on"];
/// Words that open a span of time.
pub(super) const FROM: &[&str] = &["van", "from"];
/// Words between the two times of a span.
pub(super) const UNTIL: &[&str] = &["tot", "to", "until", "till"];
/// Marks of the first and the second half of the day.
pub(super) const MORNING: &str = "am";
pub(super) const AFTERNOON: &str = "pm";
/// Dutch for "o'clock", written out and short.
pub(super) const HOUR_WORD: &str = "uur";
pub(super) const HOUR_LETTER: &str = "u";

pub(super) fn month(word: &str) -> Option<u32> {
    lookup(MONTHS, word)
}

pub(super) fn weekday(word: &str) -> Option<Weekday> {
    lookup(WEEKDAYS, word)
}

pub(super) fn relative_day(word: &str) -> Option<u8> {
    lookup(RELATIVE_DAYS, word)
}

fn lookup<T: Copy>(table: &[(&str, T)], word: &str) -> Option<T> {
    table
        .iter()
        .find(|(name, _)| *name == word)
        .map(|&(_, value)| value)
}
