//! Legacy code pages. Programs that take their command line as bytes,
//! which includes some that ship with Windows, see every name through the
//! one of this PC; mail is still written in many others.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows::Win32::Foundation::BOOL;
use windows::Win32::Globalization::{
    CP_ACP, CP_UTF8, GetACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar,
    WC_NO_BEST_FIT_CHARS, WideCharToMultiByte,
};
use windows::core::PCSTR;

/// Whether a program that works in the legacy code page gets this text
/// exactly as it is, with no character replaced.
pub fn fits_legacy(text: &OsStr) -> bool {
    let wide: Vec<u16> = text.encode_wide().collect();
    if wide.is_empty() {
        return true;
    }
    // SAFETY: the call has no preconditions.
    if unsafe { GetACP() } == CP_UTF8 {
        // Windows was set to UTF-8, which holds every character.
        return String::from_utf16(&wide).is_ok();
    }
    let mut replaced = BOOL(0);
    // SAFETY: the text is a valid slice, no output buffer is given so
    // nothing is written but the count, and `replaced` is a valid place
    // for the answer.
    let length = unsafe {
        WideCharToMultiByte(
            CP_ACP,
            WC_NO_BEST_FIT_CHARS,
            &wide,
            None,
            PCSTR::null(),
            Some(&mut replaced),
        )
    };
    length > 0 && !replaced.as_bool()
}

/// The text that `bytes` are in the code page `page`. What the page has no
/// character for becomes a mark. `None` when Windows does not have it.
pub fn decode(page: u32, bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return Some(String::new());
    }
    let none = MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0);
    // SAFETY: the bytes are a valid slice, and without a buffer the call
    // only counts.
    let length = unsafe { MultiByteToWideChar(page, none, bytes, None) };
    let mut wide = vec![0_u16; usize::try_from(length).ok().filter(|length| *length > 0)?];
    // SAFETY: as above, and `wide` is valid for writing its own length.
    let written = unsafe { MultiByteToWideChar(page, none, bytes, Some(&mut wide)) };
    let written = usize::try_from(written).ok().filter(|count| *count > 0)?;
    Some(String::from_utf16_lossy(wide.get(..written)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_read_in_the_code_page_they_were_written_in() {
        let latin = decode(1252, b"Zo\xeb \x80 5");
        assert_eq!(latin.as_deref(), Some("Zo\u{eb} \u{20ac} 5"));
        let japanese = decode(932, b"\x93\xfa\x96\x7b");
        assert_eq!(japanese.as_deref(), Some("\u{65e5}\u{672c}"));
        assert_eq!(decode(1252, b"").as_deref(), Some(""));
        assert_eq!(decode(64_999, b"abc"), None);
    }

    #[test]
    fn plain_names_always_fit() {
        assert!(fits_legacy(OsStr::new("")));
        assert!(fits_legacy(OsStr::new("report (2).pdf")));
    }

    #[test]
    fn a_mix_of_scripts_only_fits_when_windows_runs_in_utf8() {
        // No legacy code page holds Japanese, Greek and Hebrew together.
        let mixed = OsStr::new("\u{65e5}\u{672c} \u{3b5}\u{3bb} \u{5e2}\u{5d1}.txt");
        // SAFETY: the call has no preconditions.
        let utf8 = unsafe { GetACP() } == CP_UTF8;
        assert_eq!(fits_legacy(mixed), utf8);
    }
}
