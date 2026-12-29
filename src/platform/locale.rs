//! The Windows display language.

use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::core::PWSTR;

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
}
