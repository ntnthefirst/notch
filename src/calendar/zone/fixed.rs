//! Zones whose clocks never change: UTC and plain offsets from it.

use super::{UtcOffset, Zones};
use crate::calendar::date::Timestamp;

/// Names that mean UTC itself.
const UTC_NAMES: [&str; 9] = [
    "UTC",
    "Z",
    "GMT",
    "UCT",
    "Zulu",
    "Universal",
    "Etc/UTC",
    "Etc/GMT",
    "Etc/UCT",
];
/// The IANA names for whole-hour offsets. Their sign is the reverse of the
/// usual one: `Etc/GMT-2` is two hours ahead of UTC.
const ETC_PREFIX: &str = "Etc/GMT";
const SECONDS_PER_HOUR: i32 = 3_600;
const SECONDS_PER_MINUTE: i32 = 60;
const MAX_HOURS: i32 = 23;
const MAX_MINUTES: i32 = 59;

/// Knows UTC under its usual names and offsets written out, such as
/// `+02:00`, `-0530`, `UTC+2` and `Etc/GMT-2`.
#[derive(Clone, Copy, Debug, Default)]
pub struct FixedZones;

impl FixedZones {
    /// The offset a name spells out, or `None` when it is not such a name.
    pub fn parse(id: &str) -> Option<UtcOffset> {
        let id = id.trim();
        if UTC_NAMES.iter().any(|name| name.eq_ignore_ascii_case(id)) {
            return Some(UtcOffset::UTC);
        }
        if let Some(hours) = strip_prefix_ignore_case(id, ETC_PREFIX) {
            let (sign, digits) = split_sign(hours)?;
            return offset(-sign, digits.parse().ok()?, 0);
        }
        let clock = strip_prefix_ignore_case(id, "UTC")
            .or_else(|| strip_prefix_ignore_case(id, "GMT"))
            .unwrap_or(id);
        let (sign, digits) = split_sign(clock)?;
        let (hours, minutes) = split_clock(digits)?;
        offset(sign, hours, minutes)
    }
}

impl Zones for FixedZones {
    fn offset_at(&self, zone: &str, _at: Timestamp) -> Option<UtcOffset> {
        Self::parse(zone)
    }
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

/// Splits `+0200` into its sign and digits. A name without a sign is not an
/// offset.
fn split_sign(text: &str) -> Option<(i32, &str)> {
    if let Some(digits) = text.strip_prefix('+') {
        Some((1, digits))
    } else {
        text.strip_prefix('-').map(|digits| (-1, digits))
    }
}

/// Reads `2`, `02`, `0200`, `2:00` or `02:00` as hours and minutes.
fn split_clock(digits: &str) -> Option<(i32, i32)> {
    if !digits
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b':')
    {
        return None;
    }
    match digits.split_once(':') {
        Some((hours, minutes)) if minutes.len() == 2 => {
            Some((hours.parse().ok()?, minutes.parse().ok()?))
        }
        Some(_) => None,
        None if digits.len() == 4 => Some((digits[..2].parse().ok()?, digits[2..].parse().ok()?)),
        None if digits.len() <= 2 => Some((digits.parse().ok()?, 0)),
        None => None,
    }
}

fn offset(sign: i32, hours: i32, minutes: i32) -> Option<UtcOffset> {
    if !(0..=MAX_HOURS).contains(&hours) || !(0..=MAX_MINUTES).contains(&minutes) {
        return None;
    }
    UtcOffset::from_seconds(sign * (hours * SECONDS_PER_HOUR + minutes * SECONDS_PER_MINUTE))
}
