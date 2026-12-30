//! How the values of an event are spelled in a calendar file.

use crate::calendar::date::{Date, DateTime, Span, Timestamp, Weekday};
use crate::calendar::event::{When, ZoneRef};
use crate::calendar::rrule::{End, Frequency, Rule, Until, WeekdayNum};

const SECONDS_PER_MINUTE: i64 = 60;
const SECONDS_PER_HOUR: i64 = 3_600;
const SECONDS_PER_DAY: i64 = 86_400;

/// A text as the value of a property. A line break becomes `\n` and the
/// characters that mean something in the format get a backslash. A tab
/// becomes a space and other control characters are left out, as the reader
/// does; a carriage return goes with them, so no text can end the line it
/// is on.
pub(super) fn escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            ';' => escaped.push_str("\\;"),
            ',' => escaped.push_str("\\,"),
            '\n' => escaped.push_str("\\n"),
            '\t' => escaped.push(' '),
            other if other.is_control() => {}
            other => escaped.push(other),
        }
    }
    escaped
}

/// A link as the value of a property. The format writes links as they are,
/// commas and semicolons included, so other programs can open them. Only a
/// backslash, which a link should not have, is doubled to come back whole.
pub(super) fn link(text: &str) -> String {
    let mut link = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => link.push_str("\\\\"),
            other if other.is_control() => {}
            other => link.push(other),
        }
    }
    link
}

fn date(day: Date) -> String {
    format!("{:04}{:02}{:02}", day.year(), day.month(), day.day())
}

fn date_time(reading: DateTime) -> String {
    let time = reading.time();
    format!(
        "{}T{:02}{:02}{:02}",
        date(reading.date()),
        time.hour(),
        time.minute(),
        time.second()
    )
}

/// An instant, as a reading of a clock set to UTC.
pub(super) fn instant(at: Timestamp) -> String {
    format!("{}Z", date_time(at.utc()))
}

/// The line of a property that holds a day or a time, such as `DTSTART`.
pub(super) fn when(name: &str, when: &When) -> String {
    let time = match when {
        When::Day(day) => return format!("{name};VALUE=DATE:{}", date(*day)),
        When::Time(time) => time,
    };
    let reading = date_time(time.local);
    match &time.zone {
        ZoneRef::Utc => format!("{name}:{reading}Z"),
        ZoneRef::Floating => format!("{name}:{reading}"),
        ZoneRef::Named(zone) => match zone_parameter(zone) {
            Some(zone) => format!("{name};TZID={zone}:{reading}"),
            None => format!("{name}:{reading}"),
        },
    }
}

/// A zone name as the value of a parameter, in quotes when it holds a
/// character that would end the parameter, as `+02:00` does. `None` for a
/// name with nothing in it.
fn zone_parameter(zone: &str) -> Option<String> {
    let name: String = zone
        .trim()
        .chars()
        .filter(|character| *character != '"' && !character.is_control())
        .collect();
    if name.is_empty() {
        None
    } else if name.contains([':', ';', ',']) {
        Some(format!("\"{name}\""))
    } else {
        Some(name)
    }
}

/// A length of time such as `PT1H30M`, `P1D` or `-PT15M`.
pub(super) fn duration(span: Span) -> String {
    let seconds = span.as_seconds().unsigned_abs();
    let days = seconds / SECONDS_PER_DAY.unsigned_abs();
    let hours = seconds % SECONDS_PER_DAY.unsigned_abs() / SECONDS_PER_HOUR.unsigned_abs();
    let minutes = seconds % SECONDS_PER_HOUR.unsigned_abs() / SECONDS_PER_MINUTE.unsigned_abs();
    let rest = seconds % SECONDS_PER_MINUTE.unsigned_abs();

    let mut text = String::from(if span.is_negative() { "-P" } else { "P" });
    if days > 0 {
        text.push_str(&format!("{days}D"));
    }
    let clock = [(hours, 'H'), (minutes, 'M'), (rest, 'S')];
    if clock.iter().any(|(amount, _)| *amount > 0) {
        text.push('T');
        for (amount, unit) in clock.into_iter().filter(|(amount, _)| *amount > 0) {
            text.push_str(&format!("{amount}{unit}"));
        }
    } else if days == 0 {
        text.push_str("T0S");
    }
    text
}

/// A repeat rule as the value of `RRULE`.
pub(super) fn rule(rule: &Rule) -> String {
    let frequency = match rule.frequency {
        Frequency::Daily => "DAILY",
        Frequency::Weekly => "WEEKLY",
        Frequency::Monthly => "MONTHLY",
        Frequency::Yearly => "YEARLY",
    };
    let mut text = format!("FREQ={frequency}");
    if rule.interval != 1 {
        text.push_str(&format!(";INTERVAL={}", rule.interval));
    }
    match rule.end {
        End::Never => {}
        End::Count(count) => text.push_str(&format!(";COUNT={count}")),
        End::Until(Until::Day(day)) => text.push_str(&format!(";UNTIL={}", date(day))),
        End::Until(Until::Local(reading)) => {
            text.push_str(&format!(";UNTIL={}", date_time(reading)));
        }
        End::Until(Until::Utc(at)) => text.push_str(&format!(";UNTIL={}", instant(at))),
    }
    if rule.week_start != Weekday::Monday {
        text.push_str(&format!(";WKST={}", weekday(rule.week_start)));
    }
    list(&mut text, "BYDAY", &rule.by_day, |day| weekday_number(*day));
    list(&mut text, "BYMONTH", &rule.by_month, u8::to_string);
    list(&mut text, "BYMONTHDAY", &rule.by_month_day, i8::to_string);
    list(&mut text, "BYSETPOS", &rule.by_set_pos, i16::to_string);
    text
}

/// Adds a part with a list of values, unless the list is empty.
fn list<T>(text: &mut String, name: &str, items: &[T], spell: impl Fn(&T) -> String) {
    if items.is_empty() {
        return;
    }
    let items: Vec<String> = items.iter().map(spell).collect();
    text.push_str(&format!(";{name}={}", items.join(",")));
}

fn weekday(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "MO",
        Weekday::Tuesday => "TU",
        Weekday::Wednesday => "WE",
        Weekday::Thursday => "TH",
        Weekday::Friday => "FR",
        Weekday::Saturday => "SA",
        Weekday::Sunday => "SU",
    }
}

/// `MO` for every Monday, `2TU` for the second Tuesday, `-1FR` for the
/// last Friday.
fn weekday_number(day: WeekdayNum) -> String {
    match day.nth {
        0 => weekday(day.weekday).to_owned(),
        nth => format!("{nth}{}", weekday(day.weekday)),
    }
}
