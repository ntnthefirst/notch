//! Sentences about events: when one is, how it repeats, and the line
//! someone would type to get it. Pure.

use crate::calendar::agenda::{DayPart, Item, Phase};
use crate::calendar::date::{Date, DateTime, Span, Time, Timestamp};
use crate::calendar::event::{Event, EventTime, Reminder};
use crate::calendar::rrule::{End, Frequency, Rule, Until};
use crate::pages::format;
use crate::pages::regional::Regional;
use crate::strings::{Lang, Text};

/// Between two facts on one line.
const DOT: &str = " \u{b7} ";

/// Joins the facts that are there.
pub(super) fn facts(facts: &[&str]) -> String {
    let there: Vec<&str> = facts
        .iter()
        .map(|fact| fact.trim())
        .filter(|fact| !fact.is_empty())
        .collect();
    there.join(DOT)
}

/// When something is on the day it is shown under: only the part of it
/// that day has.
pub(super) fn hours(lang: Lang, regional: Regional, item: &Item<'_, '_>) -> String {
    let (from, to) = (item.entry.local_start, item.entry.local_end);
    if item.fills_day() {
        return Text::TimeAllDay.get(lang).to_owned();
    }
    match item.part {
        DayPart::First => format!(
            "{} \u{2013} {}",
            format::clock(regional, from.time()),
            format::date_short(lang, regional, to.date())
        ),
        DayPart::Last => format!(
            "{} {}",
            Text::TimeUntil.get(lang),
            format::clock(regional, to.time())
        ),
        DayPart::Whole | DayPart::Middle => time_or_span(regional, from.time(), to.time()),
    }
}

pub(super) fn time_or_span(regional: Regional, from: Time, to: Time) -> String {
    if from == to {
        format::clock(regional, from)
    } else {
        format::time_span(regional, from, to)
    }
}

/// How long until something starts, or until it ends; empty for what is
/// over or far off.
pub(super) fn countdown(lang: Lang, item: &Item<'_, '_>, now: Timestamp) -> String {
    match item.phase {
        Phase::Next { starts_in } => format::starts_in(lang, starts_in.as_seconds()),
        Phase::Current { .. } if !item.fills_day() => {
            let left = item.entry.end.since(now).as_seconds().max(0);
            let left = u64::try_from(left).unwrap_or(0) * 1_000;
            let left = format::remaining_minutes(lang, left);
            Text::TimeLeft.get(lang).replace("{}", &left)
        }
        _ => String::new(),
    }
}

/// The day, told as someone would: today, tomorrow, or its date.
pub(super) fn day(lang: Lang, regional: Regional, day: Date, today: Date) -> String {
    match day.days_since(today) {
        0 => Text::TileToday.get(lang).to_lowercase(),
        1 => Text::TimeTomorrow.get(lang).to_owned(),
        _ if day.year() == today.year() => format::date_short(lang, regional, day),
        _ => format!("{} {}", format::date_short(lang, regional, day), day.year()),
    }
}

/// When something is, from its start to its end, wherever it is shown.
pub(super) fn when(
    lang: Lang,
    regional: Regional,
    all_day: bool,
    from: DateTime,
    to: DateTime,
    today: Date,
) -> String {
    let first = day(lang, regional, from.date(), today);
    if all_day {
        // Whole days end at the start of the day after the last.
        let last = to.date().add_days(-1);
        return if last > from.date() {
            format!("{first} \u{2013} {}", day(lang, regional, last, today))
        } else {
            facts(&[&first, Text::TimeAllDay.get(lang)])
        };
    }
    if from.date() == to.date() {
        return facts(&[&first, &time_or_span(regional, from.time(), to.time())]);
    }
    let start = format::clock(regional, from.time());
    let end = format::clock(regional, to.time());
    let last = day(lang, regional, to.date(), today);
    format!("{first} {start} \u{2013} {last} {end}")
}

/// The same for a time as it is typed, on the clock of its own zone.
pub(super) fn when_typed(lang: Lang, regional: Regional, time: &EventTime, today: Date) -> String {
    match time {
        EventTime::AllDay { start, end } => when(
            lang,
            regional,
            true,
            start.midnight(),
            end.midnight(),
            today,
        ),
        EventTime::Timed { start, end } => {
            when(lang, regional, false, start.local, end.local, today)
        }
    }
}

/// The first day of something that is typed.
pub(super) fn first_day(time: &EventTime) -> Date {
    match time {
        EventTime::AllDay { start, .. } => *start,
        EventTime::Timed { start, .. } => start.local.date(),
    }
}

/// How something repeats: "elke 2 weken · ma, wo".
pub(super) fn repeats(lang: Lang, regional: Regional, rule: &Rule) -> String {
    let (one, many) = match rule.frequency {
        Frequency::Daily => (Text::RepeatDay, Text::RepeatDays),
        Frequency::Weekly => (Text::RepeatWeek, Text::RepeatWeeks),
        Frequency::Monthly => (Text::RepeatMonth, Text::RepeatMonths),
        Frequency::Yearly => (Text::RepeatYear, Text::RepeatYears),
    };
    let every = if rule.interval > 1 {
        let words = (Text::RepeatEvery.get(lang), many.get(lang));
        format!("{} {} {}", words.0, rule.interval, words.1)
    } else {
        one.get(lang).to_owned()
    };
    let days: Vec<&str> = rule
        .by_day
        .iter()
        .map(|day| format::weekday_short(lang, day.weekday))
        .collect();
    let end = match rule.end {
        End::Never => String::new(),
        End::Count(count) => format!("{count} {}", Text::RepeatTimes.get(lang)),
        End::Until(until) => {
            let last = match until {
                Until::Day(day) => day,
                Until::Local(at) => at.date(),
                Until::Utc(at) => at.utc().date(),
            };
            let until = Text::TimeUntil.get(lang);
            format!("{until} {}", format::date_short(lang, regional, last))
        }
    };
    facts(&[&every, &days.join(", "), &end])
}

/// The line someone would type to get this event, which the reader of
/// such lines takes back in: its title, its day, its times.
pub(super) fn line_of(lang: Lang, regional: Regional, event: &Event) -> String {
    let date = |day: Date| format!("{} {}", format::day_month(lang, regional, day), day.year());
    let title = event.summary.trim();
    let time = match &event.time {
        EventTime::AllDay { start, .. } => date(*start),
        EventTime::Timed { start, end } => {
            let (from, to) = (start.local, end.local);
            let times = if from == to || from.date() != to.date() {
                format::clock(regional, from.time())
            } else {
                let (from, to) = (
                    format::clock(regional, from.time()),
                    format::clock(regional, to.time()),
                );
                format!("{from}-{to}")
            };
            format!("{} {times}", date(from.date()))
        }
    };
    let line = format!("{title} {time}");
    let line = line.trim();
    match event.task {
        Some(_) => format!("{} {line}", Text::TaskWord.get(lang)),
        None => line.to_owned(),
    }
}

/// The reminders the page offers. For something with a time they count
/// back from its start; for a whole day from the midnight it starts at.
pub(super) const REMINDERS: [(Text, Option<i64>); 4] = [
    (Text::ReminderNone, None),
    (Text::ReminderAtStart, Some(0)),
    (Text::ReminderTenMinutes, Some(10)),
    (Text::ReminderHour, Some(60)),
];
pub(super) const REMINDERS_ALL_DAY: [(Text, Option<i64>); 3] = [
    (Text::ReminderNone, None),
    (Text::ReminderMorning, Some(-9 * 60)),
    (Text::ReminderDayBefore, Some(15 * 60)),
];

/// The reminders on offer for an event.
pub(super) fn reminders(all_day: bool) -> &'static [(Text, Option<i64>)] {
    if all_day {
        &REMINDERS_ALL_DAY
    } else {
        &REMINDERS
    }
}

/// Which of those an event has, or `None` for one set some other way.
pub(super) fn chosen_reminder(event: &Event) -> Option<usize> {
    let offers = reminders(event.is_all_day());
    match event.reminders.as_slice() {
        [] => Some(0),
        [only] => offers.iter().position(|(_, lead)| {
            lead.is_some_and(|lead| *only == Reminder::before_start(Span::minutes(lead)))
        }),
        _ => None,
    }
}

/// The reminder behind the choice at `index`.
pub(super) fn reminder_at(all_day: bool, index: usize) -> Option<Reminder> {
    let (_, lead) = reminders(all_day).get(index)?;
    lead.map(|lead| Reminder::before_start(Span::minutes(lead)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::entry::{self, Context, DateOrder};
    use crate::calendar::event::ZoneRef;

    const LINES: [(Lang, &str); 8] = [
        (Lang::Nl, "morgen 14u30 tandarts"),
        (Lang::Nl, "vandaag van 10u30 tot 11u45 verslag"),
        (Lang::Nl, "verjaardag Mila 15 november"),
        (Lang::Nl, "vrijdag 9u ontbijt"),
        (Lang::En, "dentist tomorrow 2:30pm"),
        (Lang::En, "today 10:30am to 11:45am report"),
        (Lang::En, "birthday Mila November 15"),
        (Lang::En, "friday 9am breakfast"),
    ];

    fn context() -> Context {
        Context {
            now: Date::new(2026, 11, 10)
                .unwrap()
                .at(Time::new(10, 56, 0).unwrap()),
            zone: ZoneRef::Named("Europe/Amsterdam".to_owned()),
            order: DateOrder::DayMonthYear,
        }
    }

    fn event(line: &str) -> Event {
        let draft = entry::read(line, &context()).draft;
        let mut event = Event::new("u".to_owned(), draft.summary, draft.time);
        event.recurrence.rule = draft.rule;
        event
    }

    #[test]
    fn the_line_of_an_event_reads_back_as_that_event() {
        for (lang, line) in LINES {
            let event = event(line);
            let again = entry::read(&line_of(lang, Regional::USUAL, &event), &context()).draft;
            assert_eq!(again.summary, event.summary, "{line}");
            assert_eq!(again.time, event.time, "{line}");
            assert_eq!(again.rule, None, "{line}");
        }
    }

    #[test]
    fn the_line_reads_back_on_a_clock_of_twelve_hours_too() {
        let american = Regional {
            clock: crate::pages::regional::ClockStyle::from_pattern("h:mm tt"),
            month_first: true,
            fahrenheit: true,
        };
        for (lang, line) in LINES {
            let event = event(line);
            let typed = line_of(lang, american, &event);
            let again = entry::read(&typed, &context()).draft;
            assert_eq!(again.summary, event.summary, "{typed}");
            assert_eq!(again.time, event.time, "{typed}");
        }
    }

    #[test]
    fn a_day_is_told_as_someone_would() {
        let today = Date::new(2026, 11, 10).unwrap();
        assert_eq!(day(Lang::Nl, Regional::USUAL, today, today), "vandaag");
        assert_eq!(
            day(Lang::En, Regional::USUAL, today.add_days(1), today),
            "tomorrow"
        );
        assert_eq!(
            day(Lang::Nl, Regional::USUAL, today.add_days(3), today),
            "vr 13 nov"
        );
        assert_eq!(
            day(Lang::Nl, Regional::USUAL, today.add_days(60), today),
            "za 9 jan 2027"
        );
    }

    #[test]
    fn a_time_that_is_typed_is_told_in_full() {
        let today = Date::new(2026, 11, 10).unwrap();
        let told = |line| when_typed(Lang::Nl, Regional::USUAL, &event(line).time, today);
        assert_eq!(
            told("morgen 14u30 tandarts"),
            "morgen \u{b7} 14:30 \u{2013} 15:30"
        );
        assert_eq!(told("verjaardag 15 november"), "zo 15 nov \u{b7} Hele dag");
    }

    #[test]
    fn a_rule_is_told_in_a_few_words() {
        let told = |line: &str, lang| {
            repeats(lang, Regional::USUAL, &event(line).recurrence.rule.unwrap())
        };
        assert_eq!(
            told("elke maandag 9u stand-up", Lang::Nl),
            "elke week \u{b7} ma"
        );
        assert_eq!(told("elke dag 9u stand-up", Lang::Nl), "elke dag");
        let mut rule = Rule::new(Frequency::Monthly);
        rule.interval = 3;
        rule.end = End::Count(5);
        assert_eq!(
            repeats(Lang::En, Regional::USUAL, &rule),
            "every 3 months \u{b7} 5 times"
        );
    }

    #[test]
    fn a_reminder_is_found_among_those_on_offer() {
        let mut event = event("morgen 14u30 tandarts");
        assert_eq!(chosen_reminder(&event), Some(0));
        for index in 0..REMINDERS.len() {
            event.reminders = reminder_at(false, index).into_iter().collect();
            assert_eq!(chosen_reminder(&event), Some(index));
        }
        event.reminders = vec![Reminder::before_start(Span::minutes(17))];
        assert_eq!(chosen_reminder(&event), None);
    }
}
