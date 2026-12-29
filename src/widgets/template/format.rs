//! How numbers are written in a widget.
//!
//! Dutch writes a decimal comma, English a point. Thousands are not
//! grouped: both languages use the other's decimal sign for that, which is
//! exactly the confusion a small card should not cause. Large numbers have
//! the `compact` form instead.
//!
//! Every function gives nothing for a number too long to show.

use crate::strings::{Lang, Text};
use crate::theme::widgets::SHOWABLE_BELOW;

/// Decimals of a number that came without a filter.
const PLAIN_DECIMALS: usize = 2;
/// From here a compact number has rounded up to the next thousand.
const NEXT_UNIT_FROM: f64 = 999.5;
/// Below this a compact number keeps one decimal.
const ONE_DECIMAL_BELOW: f64 = 99.95;
/// Sits between a number and a short form of more than one letter.
const NO_BREAK_SPACE: char = '\u{a0}';

const UNITS: [(f64, Text); 4] = [
    (1e3, Text::NumberThousand),
    (1e6, Text::NumberMillion),
    (1e9, Text::NumberBillion),
    (1e12, Text::NumberTrillion),
];

/// The number with at most two decimals and no zeros at the end.
pub(super) fn plain(value: f64, lang: Lang) -> Option<String> {
    showable(value).then(|| localise(&trimmed(value, PLAIN_DECIMALS), lang))
}

/// The number with exactly `decimals` decimals.
pub(super) fn fixed(value: f64, decimals: u8, lang: Lang) -> Option<String> {
    showable(value).then(|| localise(&rounded(value, usize::from(decimals)), lang))
}

/// A share of one as a percentage.
pub(super) fn percent(share: f64, decimals: u8, lang: Lang) -> Option<String> {
    fixed(share * 100.0, decimals, lang).map(|number| format!("{number}%"))
}

/// The number shortened to thousands, millions and so on: 12.3k, 4.5M.
pub(super) fn compact(value: f64, lang: Lang) -> Option<String> {
    if !showable(value) {
        return None;
    }
    let size = value.abs();
    if size < NEXT_UNIT_FROM {
        return Some(localise(&trimmed(value, 1), lang));
    }
    let (scale, suffix) = UNITS
        .iter()
        .find(|(scale, _)| size < NEXT_UNIT_FROM * scale)
        .unwrap_or(&UNITS[UNITS.len() - 1]);
    let scaled = value / scale;
    let decimals = usize::from(scaled.abs() < ONE_DECIMAL_BELOW);
    let suffix = suffix.get(lang);
    let gap = if suffix.chars().count() > 1 {
        NO_BREAK_SPACE.to_string()
    } else {
        String::new()
    };
    Some(format!(
        "{}{gap}{suffix}",
        localise(&trimmed(scaled, decimals), lang)
    ))
}

fn showable(value: f64) -> bool {
    value.is_finite() && value.abs() < SHOWABLE_BELOW
}

/// `value` with `decimals` decimals, in the English form. A half rounds
/// away from zero, as people expect of 42.5%, and a value that rounds to
/// zero loses its minus sign.
fn rounded(value: f64, decimals: usize) -> String {
    let factor = 10_f64.powi(i32::try_from(decimals).unwrap_or(0));
    let value = (value * factor).round() / factor;
    let text = format!("{value:.decimals$}");
    match text.strip_prefix('-') {
        Some(digits) if digits.bytes().all(|byte| matches!(byte, b'0' | b'.')) => digits.to_owned(),
        _ => text,
    }
}

/// Like [`rounded`], without zeros at the end of the decimals.
fn trimmed(value: f64, decimals: usize) -> String {
    let text = rounded(value, decimals);
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

fn localise(number: &str, lang: Lang) -> String {
    match lang {
        Lang::Nl => number.replace('.', ","),
        Lang::En => number.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_numbers_keep_at_most_two_decimals() {
        let cases = [
            (0.0, "0"),
            (18.0, "18"),
            (18.5, "18.5"),
            (18.456, "18.46"),
            (-3.10, "-3.1"),
            (1234567.0, "1234567"),
            (0.004, "0"),
        ];
        for (value, expected) in cases {
            assert_eq!(plain(value, Lang::En).as_deref(), Some(expected), "{value}");
        }
    }

    #[test]
    fn dutch_writes_a_decimal_comma() {
        assert_eq!(plain(18.5, Lang::Nl).as_deref(), Some("18,5"));
        assert_eq!(fixed(2.0, 2, Lang::Nl).as_deref(), Some("2,00"));
        assert_eq!(percent(0.425, 1, Lang::Nl).as_deref(), Some("42,5%"));
        assert_eq!(compact(12_300.0, Lang::Nl).as_deref(), Some("12,3k"));
    }

    #[test]
    fn fixed_always_shows_its_decimals() {
        assert_eq!(fixed(2.0, 0, Lang::En).as_deref(), Some("2"));
        assert_eq!(fixed(2.0, 3, Lang::En).as_deref(), Some("2.000"));
        assert_eq!(fixed(2.345, 1, Lang::En).as_deref(), Some("2.3"));
        assert_eq!(fixed(-7.56, 1, Lang::En).as_deref(), Some("-7.6"));
    }

    #[test]
    fn a_value_that_rounds_to_zero_has_no_minus_sign() {
        assert_eq!(fixed(-0.001, 2, Lang::En).as_deref(), Some("0.00"));
        assert_eq!(fixed(-0.0, 0, Lang::En).as_deref(), Some("0"));
        assert_eq!(plain(-0.001, Lang::En).as_deref(), Some("0"));
        assert_eq!(compact(-0.04, Lang::En).as_deref(), Some("0"));
    }

    #[test]
    fn percent_takes_a_share_of_one() {
        assert_eq!(percent(0.0, 0, Lang::En).as_deref(), Some("0%"));
        assert_eq!(percent(0.42, 0, Lang::En).as_deref(), Some("42%"));
        assert_eq!(percent(1.0, 0, Lang::En).as_deref(), Some("100%"));
        assert_eq!(percent(1.5, 1, Lang::En).as_deref(), Some("150.0%"));
    }

    #[test]
    fn compact_shortens_thousands_and_up() {
        let cases = [
            (0.0, "0"),
            (7.0, "7"),
            (12.34, "12.3"),
            (999.0, "999"),
            (1_000.0, "1k"),
            (1_234.0, "1.2k"),
            (15_300.0, "15.3k"),
            (153_000.0, "153k"),
            (2_500_000.0, "2.5M"),
            (1_200_000_000.0, "1.2B"),
            (3_400_000_000_000.0, "3.4T"),
            (-45_600.0, "-45.6k"),
        ];
        for (value, expected) in cases {
            assert_eq!(
                compact(value, Lang::En).as_deref(),
                Some(expected),
                "{value}"
            );
        }
    }

    #[test]
    fn compact_never_shows_a_thousand_of_a_unit() {
        // Rounding 999 950 gives 1000k, which belongs to the next unit.
        assert_eq!(compact(999.6, Lang::En).as_deref(), Some("1k"));
        assert_eq!(compact(999_950.0, Lang::En).as_deref(), Some("1M"));
        assert_eq!(compact(999_499.0, Lang::En).as_deref(), Some("999k"));
        assert_eq!(compact(999_999_999.0, Lang::En).as_deref(), Some("1B"));
    }

    #[test]
    fn dutch_short_forms_of_more_letters_stand_apart() {
        assert_eq!(
            compact(2_500_000.0, Lang::Nl).as_deref(),
            Some("2,5\u{a0}mln")
        );
        assert_eq!(compact(1.2e9, Lang::Nl).as_deref(), Some("1,2\u{a0}mld"));
        assert_eq!(compact(3.4e12, Lang::Nl).as_deref(), Some("3,4\u{a0}bln"));
    }

    #[test]
    fn numbers_too_long_to_show_give_nothing() {
        for value in [1e15, -1e15, 1e300, f64::INFINITY, f64::NAN] {
            assert_eq!(plain(value, Lang::En), None, "{value}");
            assert_eq!(fixed(value, 2, Lang::En), None, "{value}");
            assert_eq!(compact(value, Lang::En), None, "{value}");
        }
        assert_eq!(percent(1e14, 0, Lang::En), None);
        assert!(plain(999_999_999_999_999.0, Lang::En).is_some());
    }
}
