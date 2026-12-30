//! Reading the head of an answer: its status and the few headers the app
//! has a use for.

use windows::Win32::Networking::WinHttp::{
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpQueryHeaders,
};
use windows::core::PCWSTR;

use super::handle::{Handle, reason};
use crate::net::FetchError;
use crate::theme::net::URL_MAX_CHARS;

/// Room for the longest header that is handed back, in UTF-16 units with
/// the closing null. A longer `Location` is no address the app would use
/// anyway, and a longer name for a version is not worth keeping.
const HEADER_MAX_UNITS: usize = URL_MAX_CHARS + 1;

pub(super) fn status(request: &Handle) -> Result<u16, FetchError> {
    let mut status = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the answer was received; with the number flag the call
    // writes one 32-bit number into `status`, whose size `size` holds.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .map_err(|error| reason(&error))?;
    u16::try_from(status).map_err(|_| FetchError::Failed)
}

/// One header of the answer, such as `WINHTTP_QUERY_LOCATION`, when the
/// answer has it and it is of a sane length.
pub(super) fn header(request: &Handle, which: u32) -> Option<String> {
    let mut buffer = [0_u16; HEADER_MAX_UNITS];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: the answer was received; the call writes at most `size`
    // bytes into `buffer`, which is that large, and sets `size` to the
    // bytes written, not counting the closing null.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            which,
            PCWSTR::null(),
            Some(buffer.as_mut_ptr().cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .ok()?;
    let units = (size as usize / size_of::<u16>()).min(buffer.len());
    String::from_utf16(&buffer[..units]).ok()
}
