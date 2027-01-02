//! Times and dates as the pages write them, in both languages.
//!
//! The words are those of the app's language. Whether the clock has 12 or
//! 24 hours, and whether the day or the month comes first, is what the
//! user's region says: a [`Regional`], passed in.

use super::regional::Regional;
use crate::calendar::date::{Date, DateTime, Time, Weekday};
use crate::strings::{Lang, Text};
use crate::theme::clock::{HOUR_MS, MINUTE_MS, SECOND_MS};

const SECONDS_PER_MINUTE: i64 = 60;
const MINUTES_PER_HOUR: i64 = 60;
const HALF_DAY_HOURS: u8 = 12;
/// The same in both languages.
const HALVES: [&str; 2] = ["AM", "PM"];

/// The word at `index` of a text that lists words: weekdays, months.
fn word(list: Text, lang: Lang, index: usize) -> &'static str {
    list.get(lang).split(' ').nth(index).unwrap_or_default()
}

fn weekday(list: Text, lang: Lang, day: Weekday) -> &'static str {
    word(list, lang, usize::from(day.days_from_monday()))
}

fn month(list: Text, lang: Lang, date: Date) -> &'static str {
    word(list, lang, usize::from(date.month().saturating_sub(1)))
}

/// One letter for a weekday, as above a column of a calendar.
pub fn weekday_letter(lang: Lang, day: Weekday) -> &'static str {
    weekday(Text::WeekdayLetters, lang, day)
}

/// The short form of a weekday: "wo", "Wed".
pub fn weekday_short(lang: Lang, day: Weekday) -> &'static str {
    weekday(Text::WeekdaysShort, lang, day)
}

pub fn weekday_long(lang: Lang, day: Weekday) -> &'static str {
    weekday(Text::WeekdaysLong, lang, day)
}

/// The short form of the month of `date`: "sep", "Sep".
pub fn month_short(lang: Lang, date: Date) -> &'static str {
    month(Text::MonthsShort, lang, date)
}

/// The month of `date` in full: "september", "September".
pub fn month_long(lang: Lang, date: Date) -> &'static str {
    month(Text::MonthsLong, lang, date)
}

/// A number as two digits: the date in a week strip, the parts of a time.
pub fn two_digits(number: u8) -> String {
    format!("{number:02}")
}

/// A time of day: "09:05", or "9:05 AM" where the clock has 12 hours.
pub fn clock(regional: Regional, time: Time) -> String {
    let style = regional.clock;
    let hour = match time.hour() % HALF_DAY_HOURS {
        _ if !style.twelve => time.hour(),
        0 => HALF_DAY_HOURS,
        hour => hour,
    };
    let (mark, minute) = (style.separator, time.minute());
    let figure = if style.padded {
        format!("{hour:02}{mark}{minute:02}")
    } else {
        format!("{hour}{mark}{minute:02}")
    };
    let half = HALVES[usize::from(time.hour() >= HALF_DAY_HOURS)];
    match (style.twelve, style.marker_first) {
        (false, _) => figure,
        (true, false) => format!("{figure}\u{a0}{half}"),
        (true, true) => format!("{half}\u{a0}{figure}"),
    }
}

/// A day of a month in the order of the region.
fn in_order(regional: Regional, day: u8, month: &str) -> String {
    if regional.month_first {
        format!("{month} {day}")
    } else {
        format!("{day} {month}")
    }
}

/// A day with its weekday, short: "wo 24 sep".
pub fn date_short(lang: Lang, regional: Regional, date: Date) -> String {
    let weekday = weekday_short(lang, date.weekday());
    let day = in_order(regional, date.day(), month_short(lang, date));
    format!("{weekday} {day}")
}

/// A day with its weekday, in full: "woensdag 24 september".
pub fn date_long(lang: Lang, regional: Regional, date: Date) -> String {
    let weekday = weekday_long(lang, date.weekday());
    format!("{weekday} {}", day_month(lang, regional, date))
}

/// A day without its weekday, in full: "24 september".
pub fn day_month(lang: Lang, regional: Regional, date: Date) -> String {
    in_order(regional, date.day(), month_long(lang, date))
}

/// A stretch of time on one day: "10:00 \u{2013} 10:30".
pub fn time_span(regional: Regional, from: Time, to: Time) -> String {
    let (from, to) = (clock(regional, from), clock(regional, to));
    format!("{from} \u{2013} {to}")
}

/// When something starts, seen from `today`: the time alone on the day
/// itself, "morgen 10:00" the day after, and "do 10:00" later on.
pub fn start(lang: Lang, regional: Regional, at: DateTime, today: Date) -> String {
    let time = clock(regional, at.time());
    match at.date().days_since(today) {
        0 => time,
        1 => format!("{} {time}", Text::TimeTomorrow.get(lang)),
        _ => format!("{} {time}", weekday_short(lang, at.date().weekday())),
    }
}

/// How long until something starts: "over 12 min", "over 2 u", and "nu"
/// once it has. Minutes are rounded up, so the last minute reads as one.
pub fn starts_in(lang: Lang, seconds: i64) -> String {
    if seconds <= 0 {
        return Text::TimeNow.get(lang).to_owned();
    }
    let minutes = (seconds + SECONDS_PER_MINUTE - 1) / SECONDS_PER_MINUTE;
    let (amount, unit) = if minutes < MINUTES_PER_HOUR {
        (minutes, Text::UnitMinutes)
    } else {
        (minutes / MINUTES_PER_HOUR, Text::UnitHours)
    };
    format!("{} {amount} {}", Text::TimeIn.get(lang), unit.get(lang))
}

/// How long something has been going on: "4:12", "1:04:12".
pub fn elapsed(ms: u64) -> String {
    counter(ms / SECOND_MS)
}

/// How long something still takes, to the second: "18:40". Rounded up,
/// so it reads "0:01" until it is really over.
pub fn remaining(ms: u64) -> String {
    counter(ms.div_ceil(SECOND_MS))
}

fn counter(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// How long something still takes, to the minute: "18 min", "2 u". For
/// where a figure that changes every second would be too busy.
pub fn remaining_minutes(lang: Lang, ms: u64) -> String {
    let (amount, unit) = if ms < HOUR_MS {
        (ms.div_ceil(MINUTE_MS), Text::UnitMinutes)
    } else {
        (ms / HOUR_MS, Text::UnitHours)
    };
    format!("{amount} {}", unit.get(lang))
}

/// How large a file is: "188 kB" in both languages, "2,3 MB" in Dutch.
/// As in Explorer a unit is 1024 of the one before it, and nothing is
/// smaller than one kilobyte.
pub fn file_size(lang: Lang, bytes: u64) -> String {
    const UNITS: [&str; 4] = ["kB", "MB", "GB", "TB"];
    const STEP: f64 = 1_024.0;
    let mut amount = bytes as f64 / STEP;
    let mut unit = 0;
    // What would round up to a whole next unit is that unit.
    while amount >= STEP - 0.5 && unit + 1 < UNITS.len() {
        amount /= STEP;
        unit += 1;
    }
    let figure = if unit == 0 {
        format!("{}", amount.ceil())
    } else if amount < 9.95 {
        let figure = format!("{amount:.1}");
        match lang {
            Lang::Nl => figure.replace('.', ","),
            Lang::En => figure,
        }
    } else {
        format!("{amount:.0}")
    };
    format!("{figure} {}", UNITS[unit])
}

/// How many files: "1 bestand", "7 bestanden".
pub fn file_count(lang: Lang, count: usize) -> String {
    let word = if count == 1 {
        Text::TrayFile
    } else {
        Text::TrayFiles
    };
    format!("{count} {}", word.get(lang))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::regional::ClockStyle;

    const DAY: Regional = Regional::USUAL;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).unwrap()
    }

    fn time(hour: u8, minute: u8) -> Time {
        Time::new(hour, minute, 0).unwrap()
    }

    #[test]
    fn every_list_has_a_word_for_each_day_and_each_month() {
        for lang in Lang::ALL {
            for (list, count) in [
                (Text::WeekdayLetters, 7),
                (Text::WeekdaysShort, 7),
                (Text::WeekdaysLong, 7),
                (Text::MonthsShort, 12),
                (Text::MonthsLong, 12),
            ] {
                let words: Vec<&str> = list.get(lang).split(' ').collect();
                assert_eq!(words.len(), count, "{list:?} in {lang:?}");
                assert!(words.iter().all(|word| !word.is_empty()), "{list:?}");
            }
        }
    }

    #[test]
    fn weekdays_and_months_are_named_in_both_languages() {
        // 24 September 2025 was a Wednesday.
        let day = date(2025, 9, 24);
        assert_eq!(weekday_letter(Lang::Nl, day.weekday()), "w");
        assert_eq!(weekday_short(Lang::Nl, day.weekday()), "wo");
        assert_eq!(weekday_short(Lang::En, day.weekday()), "Wed");
        assert_eq!(month_short(Lang::Nl, day), "sep");
        assert_eq!(month_short(Lang::Nl, date(2025, 3, 1)), "mrt");
        assert_eq!(month_short(Lang::En, date(2025, 12, 31)), "Dec");
        assert_eq!(weekday_letter(Lang::En, date(2025, 9, 28).weekday()), "S");
    }

    #[test]
    fn dates_read_day_then_month() {
        let day = date(2025, 9, 4);
        assert_eq!(date_short(Lang::Nl, DAY, day), "do 4 sep");
        assert_eq!(date_short(Lang::En, DAY, day), "Thu 4 Sep");
        assert_eq!(date_long(Lang::Nl, DAY, day), "donderdag 4 september");
        assert_eq!(date_long(Lang::En, DAY, day), "Thursday 4 September");
        assert_eq!(day_month(Lang::Nl, DAY, day), "4 september");
        assert_eq!(two_digits(4), "04");
    }

    #[test]
    fn the_clock_has_twenty_four_hours() {
        assert_eq!(clock(DAY, time(9, 5)), "09:05");
        assert_eq!(clock(DAY, time(23, 59)), "23:59");
        assert_eq!(
            time_span(DAY, time(10, 0), time(10, 30)),
            "10:00 \u{2013} 10:30"
        );
    }

    #[test]
    fn twelve_hours_carry_their_half_of_the_day() {
        let american = Regional {
            clock: ClockStyle::from_pattern("h:mm tt"),
            month_first: true,
            ..DAY
        };
        let shown = |hour, minute| clock(american, time(hour, minute));
        assert_eq!(shown(0, 5), "12:05\u{a0}AM");
        assert_eq!(shown(9, 5), "9:05\u{a0}AM");
        assert_eq!(shown(12, 0), "12:00\u{a0}PM");
        assert_eq!(shown(23, 59), "11:59\u{a0}PM");
        let day = date(2025, 9, 4);
        assert_eq!(date_short(Lang::En, american, day), "Thu Sep 4");
        assert_eq!(date_long(Lang::Nl, american, day), "donderdag september 4");
    }

    #[test]
    fn a_start_names_its_day_only_when_it_is_not_today() {
        let today = date(2025, 9, 24);
        let at = |day: u8| date(2025, 9, day).at(time(10, 0));
        assert_eq!(start(Lang::Nl, DAY, at(24), today), "10:00");
        assert_eq!(start(Lang::Nl, DAY, at(25), today), "morgen 10:00");
        assert_eq!(start(Lang::En, DAY, at(25), today), "tomorrow 10:00");
        assert_eq!(start(Lang::Nl, DAY, at(27), today), "za 10:00");
        assert_eq!(start(Lang::En, DAY, at(27), today), "Sat 10:00");
    }

    #[test]
    fn a_countdown_rounds_up_and_ends_in_now() {
        assert_eq!(starts_in(Lang::Nl, 12 * 60), "over 12 min");
        assert_eq!(starts_in(Lang::En, 12 * 60), "in 12 min");
        assert_eq!(starts_in(Lang::Nl, 61), "over 2 min");
        assert_eq!(starts_in(Lang::Nl, 1), "over 1 min");
        assert_eq!(starts_in(Lang::Nl, 0), "nu");
        assert_eq!(starts_in(Lang::En, -90), "now");
        assert_eq!(starts_in(Lang::Nl, 59 * 60 + 1), "over 1 u");
        assert_eq!(starts_in(Lang::En, 3 * 3_600 + 5), "in 3 h");
    }

    #[test]
    fn counters_show_hours_only_when_there_are_any() {
        assert_eq!(elapsed(0), "0:00");
        assert_eq!(elapsed(252_999), "4:12");
        assert_eq!(elapsed(3_852_000), "1:04:12");
        assert_eq!(remaining(1), "0:01");
        assert_eq!(remaining(1_120_000), "18:40");
        assert_eq!(remaining(0), "0:00");
    }

    #[test]
    fn a_file_size_reads_as_in_explorer() {
        let kb = 1_024;
        assert_eq!(file_size(Lang::Nl, 0), "0 kB");
        assert_eq!(file_size(Lang::Nl, 1), "1 kB");
        assert_eq!(file_size(Lang::Nl, 188 * kb), "188 kB");
        assert_eq!(file_size(Lang::Nl, 2_310 * kb), "2,3 MB");
        assert_eq!(file_size(Lang::En, 2_310 * kb), "2.3 MB");
        assert_eq!(file_size(Lang::En, 48 * kb * kb), "48 MB");
        assert_eq!(file_size(Lang::En, kb * kb - 1), "1.0 MB");
        assert_eq!(file_size(Lang::Nl, u64::MAX), "16777216 TB");
    }

    #[test]
    fn one_file_is_not_called_files() {
        assert_eq!(file_count(Lang::Nl, 1), "1 bestand");
        assert_eq!(file_count(Lang::En, 7), "7 files");
    }

    #[test]
    fn remaining_minutes_never_read_zero_before_the_end() {
        assert_eq!(remaining_minutes(Lang::Nl, 18 * 60_000 + 1), "19 min");
        assert_eq!(remaining_minutes(Lang::Nl, 1), "1 min");
        assert_eq!(remaining_minutes(Lang::Nl, 2 * 3_600_000 + 5), "2 u");
        assert_eq!(remaining_minutes(Lang::En, 3_600_000), "1 h");
    }
}
