//! The Windows display language and the habits of the user's region.

use windows::Win32::Globalization::{
    GetLocaleInfoEx, GetUserPreferredUILanguages, LOCALE_IDATE, LOCALE_IMEASURE,
    LOCALE_RETURN_NUMBER, LOCALE_SSHORTTIME, MUI_LANGUAGE_NAME,
};
use windows::core::{PCWSTR, PWSTR};

use crate::calendar::entry::DateOrder;

/// Longest time pattern Windows gives, with its ending null.
const PATTERN_UNITS: usize = 80;
/// What `LOCALE_IMEASURE` answers for the United States' system.
const IMPERIAL: u16 = 1;

/// The user's display languages as tags such as `nl-BE`, most preferred
/// first. Empty when Windows will not say; callers then use their default.
pub fn preferred_ui_languages() -> Vec<String> {
    let mut count = 0_u32;
    let mut length = 0_u32;
    // SAFETY: with no buffer the call only writes the two counters, which
    // are valid for writes.
    let sized = unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, PWSTR::null(), &mut length)
    };
    if sized.is_err() || length == 0 {
        return Vec::new();
    }

    let mut buffer = vec![0_u16; length as usize];
    // SAFETY: `buffer` holds `length` elements, which is what the call is
    // told through `length`, and it outlives the call.
    let filled = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )
    };
    if filled.is_err() {
        return Vec::new();
    }
    split_string_list(&buffer)
}

/// The order of the day, the month and the year in a short date such as
/// `3/4`, as the user's region writes it. `None` when Windows will not say.
pub fn date_order() -> Option<DateOrder> {
    let mut number = [0_u16; 2];
    // SAFETY: no locale name means the user's own. Asked for a number, the
    // call writes one 32-bit value into the buffer, which is that long and
    // valid for writes.
    let written = unsafe {
        GetLocaleInfoEx(
            PCWSTR::null(),
            LOCALE_IDATE | LOCALE_RETURN_NUMBER,
            Some(&mut number),
        )
    };
    if written == 0 {
        return None;
    }
    match u32::from(number[0]) | (u32::from(number[1]) << 16) {
        0 => Some(DateOrder::MonthDayYear),
        1 => Some(DateOrder::DayMonthYear),
        2 => Some(DateOrder::YearMonthDay),
        _ => None,
    }
}

/// The pattern the user's region writes a time with, such as `HH:mm`.
pub fn short_time_pattern() -> Option<String> {
    let mut buffer = [0_u16; PATTERN_UNITS];
    // SAFETY: no locale name means the user's own, and the buffer is valid
    // for writes of its whole length, which the call is told.
    let written = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SSHORTTIME, Some(&mut buffer)) };
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    Some(String::from_utf16_lossy(buffer.get(..length)?))
}

/// Whether the user's region measures the way the United States does, which
/// is where temperatures are in Fahrenheit.
pub fn imperial() -> bool {
    let mut number = [0_u16; 2];
    // SAFETY: as in `date_order`: one 32-bit value into a buffer that long.
    let written = unsafe {
        GetLocaleInfoEx(
            PCWSTR::null(),
            LOCALE_IMEASURE | LOCALE_RETURN_NUMBER,
            Some(&mut number),
        )
    };
    written != 0 && number[0] == IMPERIAL
}

/// Splits a Windows string list: strings separated by a null, ended by an
/// empty string.
fn split_string_list(list: &[u16]) -> Vec<String> {
    list.split(|unit| *unit == 0)
        .take_while(|part| !part.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn splits_on_nulls_and_stops_at_the_empty_string() {
        let list = wide("nl-BE\0en-US\0\0junk");
        assert_eq!(split_string_list(&list), ["nl-BE", "en-US"]);
    }

    #[test]
    fn an_empty_list_has_no_entries() {
        assert!(split_string_list(&wide("\0\0")).is_empty());
        assert!(split_string_list(&[]).is_empty());
    }

    #[test]
    fn windows_reports_at_least_one_display_language() {
        let languages = preferred_ui_languages();
        assert!(!languages.is_empty());
        assert!(languages.iter().all(|tag| !tag.is_empty()));
    }

    #[test]
    fn the_region_writes_a_time_with_an_hour() {
        let pattern = short_time_pattern().unwrap_or_default();
        assert!(pattern.contains(['h', 'H']), "{pattern}");
    }

    #[test]
    fn the_region_has_an_order_for_its_dates() {
        // Which one depends on the machine; that Windows names one of the
        // three does not.
        assert!(date_order().is_some());
    }
}
