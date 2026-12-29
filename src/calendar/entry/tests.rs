//! Whole sentences, in Dutch and English, each with the parts that must be
//! understood and what it must be read as.

use super::*;
use crate::calendar::event::EventTime;
use crate::calendar::rrule::Frequency;
use crate::calendar::testing::{BRUSSELS, at, day_text, utc};
use crate::calendar::zone::FixedZones;

/// Wednesday 4 March 2026, ten in the morning, in Belgium.
pub(super) fn context() -> Context {
    Context {
        now: at(2026, 3, 4, 10, 0),
        zone: ZoneRef::Named(BRUSSELS.to_owned()),
        order: DateOrder::DayMonthYear,
    }
}

/// The line with what was understood in brackets, each with the first
/// letter of what it is: `lunch [d morgen] [t 12u]`.
pub(super) fn marked(text: &str, reading: &Reading) -> String {
    let mut marked = String::new();
    let mut at = 0;
    for part in &reading.parts {
        let letter = match part.kind {
            PartKind::Date => 'd',
            PartKind::Time => 't',
            PartKind::Length => 'l',
            PartKind::Repeat => 'r',
            PartKind::Place => 'p',
        };
        marked.push_str(&text[at..part.range.start]);
        marked.push_str(&format!("[{letter} {}]", &text[part.range.clone()]));
        at = part.range.end;
    }
    marked.push_str(&text[at..]);
    marked
}

/// A reading on one line: the day, the times, the repeat, the place and
/// the title, as in `2026-03-05 12:00-13:00 repeat=weekly:MO @Gent | lunch`.
/// Whole days show as `x3` when there is more than one, and an end on a
/// later day as `+1`.
pub(super) fn shown(reading: &Reading) -> String {
    let draft = &reading.draft;
    let mut shown = match &draft.time {
        EventTime::AllDay { start, end } => match end.days_since(*start) {
            1 => day_text(*start),
            days => format!("{} x{days}", day_text(*start)),
        },
        EventTime::Timed { start, end } => {
            assert_eq!(start.zone, ZoneRef::Named(BRUSSELS.to_owned()));
            assert_eq!(end.zone, start.zone);
            let clock =
                |time: DateTime| format!("{:02}:{:02}", time.time().hour(), time.time().minute());
            let later = match end.local.date().days_since(start.local.date()) {
                0 => String::new(),
                days => format!("+{days}"),
            };
            let day = day_text(start.local.date());
            format!("{day} {}-{}{later}", clock(start.local), clock(end.local))
        }
    };
    if let Some(rule) = &draft.rule {
        let frequency = match rule.frequency {
            Frequency::Daily => "daily",
            Frequency::Weekly => "weekly",
            Frequency::Monthly => "monthly",
            Frequency::Yearly => "yearly",
        };
        shown.push_str(&format!(" repeat={frequency}"));
        if rule.interval != 1 {
            shown.push_str(&format!("/{}", rule.interval));
        }
        let days: Vec<String> = rule
            .by_day
            .iter()
            .map(|day| format!("{:?}", day.weekday)[..2].to_uppercase())
            .collect();
        if !days.is_empty() {
            shown.push_str(&format!(":{}", days.join(",")));
        }
    }
    if !draft.location.is_empty() {
        shown.push_str(&format!(" @{}", draft.location));
    }
    format!("{shown} | {}", draft.summary)
}

/// Lines to read: the text, the same with what must be understood marked,
/// and what it must be read as.
pub(super) type Table = &'static [(&'static str, &'static str, &'static str)];

pub(super) fn check(context: &Context, sentences: Table) {
    for (text, parts, expected) in sentences {
        let reading = read(text, context);
        assert_eq!(marked(text, &reading), *parts, "the parts of {text:?}");
        assert_eq!(shown(&reading), *expected, "the reading of {text:?}");
    }
}

const DUTCH: Table = &[
    (
        "lunch met Sam morgen 12u",
        "lunch met Sam [d morgen] [t 12u]",
        "2026-03-05 12:00-13:00 | lunch met Sam",
    ),
    (
        "vrijdag 9:30-10:30 standup",
        "[d vrijdag] [t 9:30-10:30] standup",
        "2026-03-06 09:30-10:30 | standup",
    ),
    (
        "tandarts 14 maart om 15u",
        "tandarts [d 14 maart] [t om 15u]",
        "2026-03-14 15:00-16:00 | tandarts",
    ),
    (
        "elke maandag 9u teamoverleg",
        "[r elke maandag] [t 9u] teamoverleg",
        "2026-03-09 09:00-10:00 repeat=weekly:MO | teamoverleg",
    ),
    (
        "verjaardag Mila 3 juni",
        "verjaardag Mila [d 3 juni]",
        "2026-06-03 | verjaardag Mila",
    ),
    (
        "morgen 14u30 tandarts",
        "[d morgen] [t 14u30] tandarts",
        "2026-03-05 14:30-15:30 | tandarts",
    ),
    (
        "elke maandag 9u stand-up",
        "[r elke maandag] [t 9u] stand-up",
        "2026-03-09 09:00-10:00 repeat=weekly:MO | stand-up",
    ),
    (
        "vergadering overmorgen van 14u tot 15u30",
        "vergadering [d overmorgen] [t van 14u tot 15u30]",
        "2026-03-06 14:00-15:30 | vergadering",
    ),
    (
        "vandaag 17u borrel",
        "[d vandaag] [t 17u] borrel",
        "2026-03-04 17:00-18:00 | borrel",
    ),
    (
        "Tandarts, morgen om 9u15",
        "Tandarts, [d morgen] [t om 9u15]",
        "2026-03-05 09:15-10:15 | Tandarts",
    ),
    (
        "afspraak op 14 maart 2027 om 10u",
        "afspraak [d op 14 maart 2027] [t om 10u]",
        "2027-03-14 10:00-11:00 | afspraak",
    ),
    (
        "vrijdag 14 maart 2031 re\u{fc}nie",
        "[d vrijdag 14 maart 2031] re\u{fc}nie",
        "2031-03-14 | re\u{fc}nie",
    ),
];

#[test]
fn dutch_sentences_are_read() {
    check(&context(), DUTCH);
}

const ENGLISH: Table = &[
    (
        "dinner tomorrow 7pm",
        "dinner [d tomorrow] [t 7pm]",
        "2026-03-05 19:00-20:00 | dinner",
    ),
    (
        "next tuesday 3-4pm dentist",
        "[d next tuesday] [t 3-4pm] dentist",
        "2026-03-10 15:00-16:00 | dentist",
    ),
    (
        "every weekday 9am standup",
        "[r every weekday] [t 9am] standup",
        "2026-03-05 09:00-10:00 repeat=weekly:MO,TU,WE,TH,FR | standup",
    ),
    (
        "lunch with Sam at 12",
        "lunch with Sam [t at 12]",
        "2026-03-04 12:00-13:00 | lunch with Sam",
    ),
    (
        "Call mom March 14",
        "Call mom [d March 14]",
        "2026-03-14 | Call mom",
    ),
    (
        "Conference June 3rd, 2027 for 3 days",
        "Conference [d June 3rd, 2027] [l for 3 days]",
        "2027-06-03 x3 | Conference",
    ),
    (
        "party on the 3rd of June",
        "party [d on the 3rd of June]",
        "2026-06-03 | party",
    ),
    (
        "meeting 2pm to 4pm friday",
        "meeting [t 2pm to 4pm] [d friday]",
        "2026-03-06 14:00-16:00 | meeting",
    ),
    (
        "birthday party on saturday",
        "birthday party [d on saturday]",
        "2026-03-07 | birthday party",
    ),
    (
        "this friday movie night",
        "[d this friday] movie night",
        "2026-03-06 | movie night",
    ),
    (
        "workshop March 14 2027 9am for 2 hours at Campus Noord",
        "workshop [d March 14 2027] [t 9am] [l for 2 hours] [p at Campus Noord]",
        "2027-03-14 09:00-11:00 @Campus Noord | workshop",
    ),
];

#[test]
fn english_sentences_are_read() {
    check(&context(), ENGLISH);
}

#[test]
fn the_context_is_the_clock_of_the_user() {
    // Half past ten at night in UTC is already the next day two hours
    // further east.
    let now = utc(2026, 3, 4, 22, 30);
    let context = Context::at(now, &FixedZones, "+02:00", DateOrder::DayMonthYear);
    assert_eq!(context.now, at(2026, 3, 5, 0, 30));
    let reading = read("morgen 9u ontbijt", &context);
    let EventTime::Timed { start, end } = reading.draft.time else {
        panic!("an event with a time");
    };
    assert_eq!(start.local, at(2026, 3, 6, 9, 0));
    assert_eq!(end.local, at(2026, 3, 6, 10, 0));
    assert_eq!(start.zone, ZoneRef::Named("+02:00".to_owned()));
    assert_eq!(end.zone, start.zone);
}
