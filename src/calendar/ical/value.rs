//! The value types of iCalendar: text, dates, date-times, durations and UTC
//! offsets.

use crate::calendar::date::{Date, DateTime, Span, Time, Timestamp};
use crate::calendar::event::{When, ZoneRef, ZonedTime};
use crate::calendar::limits::MAX_ID_CHARS;
use crate::calendar::zone::{UtcOffset, plain_id};

const DATE_DIGITS: usize = 8;
const SECONDS_PER_MINUTE: i64 = 60;
const SECONDS_PER_HOUR: i64 = 3_600;
const SECONDS_PER_DAY: i64 = 86_400;
const SECONDS_PER_WEEK: i64 = 604_800;
/// A leap second is written as second 60; clocks here stop at 59.
const LAST_SECOND: u8 = 59;

/// Undoes the escaping of a text value and keeps at most `max_chars`
/// characters of it. A tab becomes a space and other control characters,
/// line breaks aside, are dropped: they have no business in a title.
pub(super) fn text(raw: &str, max_chars: usize) -> String {
    let mut text = String::new();
    let mut characters = raw.chars();
    let mut kept = 0;
    while kept < max_chars
        && let Some(character) = characters.next()
    {
        let plain = match character {
            '\\' => match characters.next() {
                Some('n' | 'N') => '\n',
                Some(escaped) => escaped,
                None => break,
            },
            '\t' => ' ',
            other => other,
        };
        if plain == '\n' || !plain.is_control() {
            text.push(plain);
            kept += 1;
        }
    }
    text
}

/// A date written as `YYYYMMDD`.
pub(super) fn date(raw: &str) -> Option<Date> {
    if raw.len() != DATE_DIGITS || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Date::new(
        raw[..4].parse().ok()?,
        raw[4..6].parse().ok()?,
        raw[6..].parse().ok()?,
    )
}

/// A date-time written as `YYYYMMDDTHHMMSS`, with a `Z` at the end when it
/// is in UTC. Returns the reading and whether it is in UTC.
pub(super) fn date_time(raw: &str) -> Option<(DateTime, bool)> {
    let (reading, utc) = match raw.strip_suffix(['Z', 'z']) {
        Some(reading) => (reading, true),
        None => (raw, false),
    };
    let (day, clock) = reading.split_once(['T', 't'])?;
    if !matches!(clock.len(), 4 | 6) || !clock.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let second: u8 = clock
        .get(4..6)
        .map_or(Some(0), |second| second.parse().ok())?;
    let time = Time::new(
        clock[..2].parse().ok()?,
        clock[2..4].parse().ok()?,
        second.min(LAST_SECOND),
    )?;
    Some((date(day)?.at(time), utc))
}

/// A date or a date-time, as properties such as `DTSTART` hold them. The
/// shape of the value decides which, because feeds forget to say.
pub(super) fn when(raw: &str, zone_id: Option<&str>) -> Option<When> {
    let raw = raw.trim();
    if let Some(day) = date(raw) {
        return Some(When::Day(day));
    }
    let (local, utc) = date_time(raw)?;
    let zone = match zone_id.map(str::trim).filter(|id| !id.is_empty()) {
        _ if utc => ZoneRef::Utc,
        Some(id) => ZoneRef::Named(zone_name(id)),
        None => ZoneRef::Floating,
    };
    Some(When::Time(ZonedTime { local, zone }))
}

/// A zone name as the rest of the engine uses it: without a vendor prefix
/// and of a sane length.
pub(super) fn zone_name(id: &str) -> String {
    plain_id(id.trim()).chars().take(MAX_ID_CHARS).collect()
}

/// An instant written as a UTC date-time. Readings without the `Z` are not
/// instants.
pub(super) fn instant(raw: &str) -> Option<Timestamp> {
    match date_time(raw.trim())? {
        (reading, true) => Some(Timestamp::from_utc(reading)),
        (_, false) => None,
    }
}

/// A duration such as `PT1H30M`, `P1D`, `-PT15M` or `P2W`. Days and weeks
/// count as 24 hours and 7 days.
pub(super) fn duration(raw: &str) -> Option<Span> {
    let raw = raw.trim();
    let (sign, body) = match raw.strip_prefix('-') {
        Some(body) => (-1, body),
        None => (1, raw.strip_prefix('+').unwrap_or(raw)),
    };
    let body = body.strip_prefix(['P', 'p'])?;
    let mut seconds = 0_i64;
    let mut in_time = false;
    let mut parts = 0;
    let mut digits = 0_i64;
    let mut has_digits = false;
    for character in body.chars() {
        if let Some(digit) = character.to_digit(10) {
            digits = digits.checked_mul(10)?.checked_add(i64::from(digit))?;
            has_digits = true;
            continue;
        }
        let unit = match (character.to_ascii_uppercase(), in_time) {
            ('T', false) if !has_digits => {
                in_time = true;
                continue;
            }
            ('W', false) => SECONDS_PER_WEEK,
            ('D', false) => SECONDS_PER_DAY,
            ('H', true) => SECONDS_PER_HOUR,
            ('M', true) => SECONDS_PER_MINUTE,
            ('S', true) => 1,
            _ => return None,
        };
        if !has_digits {
            return None;
        }
        seconds = seconds.checked_add(digits.checked_mul(unit)?)?;
        (digits, has_digits) = (0, false);
        parts += 1;
    }
    (parts > 0 && !has_digits).then(|| Span::seconds(sign * seconds))
}

/// A UTC offset written as `+0100`, `-0500` or `+013000`.
pub(super) fn utc_offset(raw: &str) -> Option<UtcOffset> {
    let raw = raw.trim();
    let (sign, digits) = match raw.strip_prefix('-') {
        Some(digits) => (-1, digits),
        None => (1, raw.strip_prefix('+')?),
    };
    if !matches!(digits.len(), 4 | 6) || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let hours: i32 = digits[..2].parse().ok()?;
    let minutes: i32 = digits[2..4].parse().ok()?;
    let seconds: i32 = digits
        .get(4..6)
        .map_or(Some(0), |seconds| seconds.parse().ok())?;
    if minutes > 59 || seconds > 59 {
        return None;
    }
    let total = hours * SECONDS_PER_HOUR as i32 + minutes * SECONDS_PER_MINUTE as i32 + seconds;
    UtcOffset::from_seconds(sign * total)
}
