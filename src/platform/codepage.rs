//! The legacy code page of this PC. Programs that take their command
//! line as bytes, which includes some that ship with Windows, see every
//! name through it.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows::Win32::Foundation::BOOL;
use windows::Win32::Globalization::{
    CP_ACP, CP_UTF8, GetACP, WC_NO_BEST_FIT_CHARS, WideCharToMultiByte,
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

#[cfg(test)]
mod tests {
    use super::*;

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
