//! Writes a result as text.

use crate::theme::clipboard::{CALC_MAX_DECIMALS, CALC_MAX_DIGITS};

const GROUP_SIZE: usize = 3;

/// `value` in plain decimal notation, with the given decimal mark and,
/// when the expression grouped its thousands, the same separator.
pub(super) fn write(value: f64, decimal: char, grouping: Option<char>) -> String {
    let size = value.abs();
    let places = CALC_MAX_DIGITS
        .saturating_sub(whole_digits(size))
        .min(CALC_MAX_DECIMALS);
    let fixed = format!("{size:.places$}");
    let (whole, fraction) = fixed.split_once('.').unwrap_or((&fixed, ""));
    let fraction = fraction.trim_end_matches('0');

    let mut text = String::new();
    // A value that rounds to nothing is shown as a plain zero.
    let shows_digits = whole != "0" || !fraction.is_empty();
    if value < 0.0 && shows_digits {
        text.push('-');
    }
    push_grouped(&mut text, whole, grouping);
    if !fraction.is_empty() {
        text.push(decimal);
        text.push_str(fraction);
    }
    text
}

/// How many digits `size` has before the decimal mark; none below one.
fn whole_digits(size: f64) -> usize {
    let mut digits = 0;
    let mut rest = size;
    while rest >= 1.0 {
        rest /= 10.0;
        digits += 1;
    }
    digits
}

fn push_grouped(text: &mut String, whole: &str, grouping: Option<char>) {
    let Some(separator) = grouping else {
        text.push_str(whole);
        return;
    };
    for (index, digit) in whole.chars().enumerate() {
        let left = whole.len() - index;
        if index > 0 && left % GROUP_SIZE == 0 {
            text.push(separator);
        }
        text.push(digit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_numbers_have_no_decimal_mark() {
        assert_eq!(write(42.0, ',', None), "42");
        assert_eq!(write(-15.0, '.', None), "-15");
        assert_eq!(write(0.0, ',', None), "0");
    }

    #[test]
    fn the_decimal_mark_is_the_one_asked_for() {
        assert_eq!(write(3.75, ',', None), "3,75");
        assert_eq!(write(3.75, '.', None), "3.75");
        assert_eq!(write(-0.5, ',', None), "-0,5");
    }

    #[test]
    fn trailing_zeros_and_rounding_noise_are_dropped() {
        assert_eq!(write(0.1 + 0.2, '.', None), "0.3");
        assert_eq!(write(2.0 / 3.0 * 3.0, '.', None), "2");
        assert_eq!(write(1.0 / 3.0, ',', None), "0,3333333333");
        assert_eq!(write(2.0 / 3.0, '.', None), "0.6666666667");
    }

    #[test]
    fn a_value_that_rounds_to_zero_has_no_sign() {
        assert_eq!(write(0.3 - 0.1 - 0.2, ',', None), "0");
        assert_eq!(write(-0.0, ',', None), "0");
    }

    #[test]
    fn large_values_trade_decimals_for_whole_digits() {
        assert_eq!(write(1_000_000.0 / 3.0, '.', None), "333333.333333");
        assert_eq!(write(123_456_789_012.345, '.', None), "123456789012");
        assert_eq!(write(999_999_999_999_999.0, '.', None), "999999999999999");
    }

    #[test]
    fn thousands_are_grouped_with_the_given_separator() {
        assert_eq!(write(1_234_567.5, ',', Some('.')), "1.234.567,5");
        assert_eq!(write(1_234_567.5, '.', Some(',')), "1,234,567.5");
        assert_eq!(write(12_345.0, ',', Some(' ')), "12 345");
        assert_eq!(write(-1000.0, ',', Some('.')), "-1.000");
        assert_eq!(write(999.0, ',', Some('.')), "999");
        assert_eq!(write(100_000.0, ',', Some('\u{a0}')), "100\u{a0}000");
    }
}
