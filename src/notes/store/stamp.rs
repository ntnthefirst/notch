//! Moments as a note's file shows them: `2026-12-29T13:30:12.345Z`.
//!
//! That is the internet's way of writing a time (RFC 3339), always in
//! universal time, so a file means the same on every machine and a person
//! can still read it. The models count in milliseconds since 1970, and
//! this translates between the two.

use crate::theme::clock::{DAY_MS, HOUR_MS, MINUTE_MS, SECOND_MS};

/// Days from the first of March of the year zero to the start of 1970.
/// Counting years from March puts the leap day at the end of a year.
const DAYS_TO_1970: u64 = 719_468;
/// Days in the four hundred years after which the calendar repeats.
const DAYS_IN_400_YEARS: u64 = 146_097;

pub(super) fn format(ms: u64) -> String {
    let (year, month, day) = date(ms / DAY_MS);
    let in_day = ms % DAY_MS;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        in_day / HOUR_MS,
        in_day % HOUR_MS / MINUTE_MS,
        in_day % MINUTE_MS / SECOND_MS,
        in_day % SECOND_MS,
    )
}

/// Reads what [`format`] writes. The thousandths may be left out, as
/// someone who types a time by hand would. Nothing else is guessed at.
pub(super) fn parse(text: &str) -> Option<u64> {
    let mut rest = text.as_bytes();
    let year = digits(&mut rest, 4, 9)?;
    skip(&mut rest, b'-')?;
    let month = digits(&mut rest, 2, 2)?;
    skip(&mut rest, b'-')?;
    let day = digits(&mut rest, 2, 2)?;
    skip(&mut rest, b'T')?;
    let hour = digits(&mut rest, 2, 2)?;
    skip(&mut rest, b':')?;
    let minute = digits(&mut rest, 2, 2)?;
    skip(&mut rest, b':')?;
    let second = digits(&mut rest, 2, 2)?;
    let milli = match skip(&mut rest, b'.') {
        Some(()) => digits(&mut rest, 3, 3)?,
        None => 0,
    };
    skip(&mut rest, b'Z')?;
    let real = rest.is_empty()
        && (1..=12).contains(&month)
        && (1..=days_in(year, month)).contains(&day)
        && hour < 24
        && minute < 60
        && second < 60;
    if !real {
        return None;
    }
    let in_day = hour * HOUR_MS + minute * MINUTE_MS + second * SECOND_MS + milli;
    days(year, month, day)?
        .checked_mul(DAY_MS)?
        .checked_add(in_day)
}

/// Takes between `min` and `max` digits off the front, as a number.
fn digits(rest: &mut &[u8], min: usize, max: usize) -> Option<u64> {
    let count = rest
        .iter()
        .take(max)
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if count < min {
        return None;
    }
    let (found, after) = rest.split_at(count);
    *rest = after;
    Some(
        found
            .iter()
            .fold(0, |number, digit| number * 10 + u64::from(digit - b'0')),
    )
}

fn skip(rest: &mut &[u8], byte: u8) -> Option<()> {
    let (first, after) = rest.split_first()?;
    if *first != byte {
        return None;
    }
    *rest = after;
    Some(())
}

fn days_in(year: u64, month: u64) -> u64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The date that lies `days` days after the first of January 1970.
fn date(days: u64) -> (u64, u64, u64) {
    let shifted = days + DAYS_TO_1970;
    let era = shifted / DAYS_IN_400_YEARS;
    let day_of_era = shifted % DAYS_IN_400_YEARS;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Months counted from March: the fifth of every 153 days starts one.
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

/// The days from the first of January 1970 to a date. Nothing for a date
/// before 1970, which no note can have.
fn days(year: u64, month: u64, day: u64) -> Option<u64> {
    let year = year.checked_sub(u64::from(month <= 2))?;
    let march_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * march_month + 2) / 5 + day - 1;
    let year_of_era = year % 400;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    (year / 400 * DAYS_IN_400_YEARS + day_of_era).checked_sub(DAYS_TO_1970)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_moments_are_written_as_the_calendar_has_them() {
        let cases = [
            (0, "1970-01-01T00:00:00.000Z"),
            (1, "1970-01-01T00:00:00.001Z"),
            (DAY_MS - 1, "1970-01-01T23:59:59.999Z"),
            (951_782_400_000, "2000-02-29T00:00:00.000Z"),
            (951_868_799_999, "2000-02-29T23:59:59.999Z"),
            (951_868_800_000, "2000-03-01T00:00:00.000Z"),
            (1_700_000_000_123, "2023-11-14T22:13:20.123Z"),
            (1_767_225_600_000, "2026-01-01T00:00:00.000Z"),
            (1_800_000_000_000, "2027-01-15T08:00:00.000Z"),
            (4_107_542_399_000, "2100-02-28T23:59:59.000Z"),
            (4_107_542_400_000, "2100-03-01T00:00:00.000Z"),
        ];
        for (ms, text) in cases {
            assert_eq!(format(ms), text);
            assert_eq!(parse(text), Some(ms), "{text}");
        }
    }

    #[test]
    fn every_moment_reads_back_as_it_was_written() {
        // Every day of eight years around a leap day, and steps through
        // the whole range a clock can show.
        for day in 10_950..13_900 {
            let ms = day * DAY_MS + day * 7_919 % DAY_MS;
            assert_eq!(parse(&format(ms)), Some(ms), "{ms}");
        }
        let mut ms = 0_u64;
        for _ in 0..2_000 {
            ms = ms
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            assert_eq!(parse(&format(ms)), Some(ms), "{ms}");
        }
        assert_eq!(parse(&format(u64::MAX)), Some(u64::MAX));
    }

    #[test]
    fn the_thousandths_may_be_left_out() {
        assert_eq!(parse("2027-01-15T08:00:00Z"), Some(1_800_000_000_000));
    }

    #[test]
    fn what_is_not_a_real_moment_is_not_read() {
        for text in [
            "",
            "morgen",
            "2027-01-15",
            "2027-01-15T08:00:00",
            "2027-01-15T08:00:00.000",
            "2027-01-15 08:00:00.000Z",
            "2027-01-15T08:00:00.000Z ",
            " 2027-01-15T08:00:00.000Z",
            "2027-01-15T08:00:00.00Z",
            "2027-01-15T08:00:00.0000Z",
            "2027-01-15T08:00:00.000+01:00",
            "2027-1-15T08:00:00.000Z",
            "27-01-15T08:00:00.000Z",
            "2027-00-15T08:00:00.000Z",
            "2027-13-15T08:00:00.000Z",
            "2027-01-00T08:00:00.000Z",
            "2027-01-32T08:00:00.000Z",
            "2027-02-29T08:00:00.000Z",
            "2100-02-29T08:00:00.000Z",
            "2027-04-31T08:00:00.000Z",
            "2027-01-15T24:00:00.000Z",
            "2027-01-15T08:60:00.000Z",
            "2027-01-15T08:00:60.000Z",
            "1969-12-31T23:59:59.999Z",
            "0000-01-01T00:00:00.000Z",
            "9999999999-01-01T00:00:00.000Z",
            "999999999-12-31T00:00:00.000Z",
            "2027-01-15T08:00:00.000Z\u{e9}",
            "\u{664}\u{660}\u{662}\u{667}-01-15T08:00:00.000Z",
        ] {
            assert_eq!(parse(text), None, "{text:?}");
        }
        assert!(parse("2028-02-29T08:00:00.000Z").is_some());
    }
}
