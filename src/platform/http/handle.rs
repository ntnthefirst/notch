//! The small pieces every WinHTTP call here needs: a handle that closes
//! itself, text the way WinHTTP wants it, and what a failure means.

use std::ffi::c_void;

use windows::Win32::Networking::WinHttp::{
    ERROR_WINHTTP_CANNOT_CONNECT, ERROR_WINHTTP_CONNECTION_ERROR, ERROR_WINHTTP_NAME_NOT_RESOLVED,
    ERROR_WINHTTP_SECURE_CHANNEL_ERROR, ERROR_WINHTTP_SECURE_FAILURE, ERROR_WINHTTP_TIMEOUT,
    WinHttpCloseHandle, WinHttpSetOption,
};
use windows::core::{Error, HRESULT};

use crate::net::FetchError;

/// A WinHTTP handle that is closed when it goes out of scope.
pub(super) struct Handle(pub(super) *mut c_void);

impl Handle {
    /// Takes over a handle a WinHTTP call just returned. Null means the
    /// call failed and the reason is the thread's last error.
    pub(super) fn new(raw: *mut c_void) -> Result<Self, FetchError> {
        if raw.is_null() {
            Err(reason(&Error::from_win32()))
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from WinHTTP, is not null, and is closed
        // here and nowhere else.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

pub(super) fn set_option(handle: &Handle, option: u32, value: u32) -> Result<(), FetchError> {
    // SAFETY: the handle is open, and these options take a 32-bit number,
    // passed as its four bytes.
    unsafe { WinHttpSetOption(Some(handle.0), option, Some(&value.to_ne_bytes())) }
        .map_err(|error| reason(&error))
}

/// Text as WinHTTP wants it: UTF-16 with a closing null.
pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// What a failed WinHTTP call means for the caller.
pub(super) fn reason(error: &Error) -> FetchError {
    let code = error.code();
    let is = |codes: &[u32]| {
        codes
            .iter()
            .any(|win32| code == HRESULT::from_win32(*win32))
    };
    if is(&[ERROR_WINHTTP_TIMEOUT]) {
        FetchError::Timeout
    } else if is(&[
        ERROR_WINHTTP_NAME_NOT_RESOLVED,
        ERROR_WINHTTP_CANNOT_CONNECT,
        ERROR_WINHTTP_CONNECTION_ERROR,
    ]) {
        FetchError::Unreachable
    } else if is(&[
        ERROR_WINHTTP_SECURE_FAILURE,
        ERROR_WINHTTP_SECURE_CHANNEL_ERROR,
    ]) {
        FetchError::Insecure
    } else {
        FetchError::Failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_from_windows_become_reasons() {
        let from = |code: u32| reason(&Error::from_hresult(HRESULT::from_win32(code)));
        assert_eq!(from(ERROR_WINHTTP_TIMEOUT), FetchError::Timeout);
        assert_eq!(
            from(ERROR_WINHTTP_NAME_NOT_RESOLVED),
            FetchError::Unreachable
        );
        assert_eq!(from(ERROR_WINHTTP_CANNOT_CONNECT), FetchError::Unreachable);
        assert_eq!(
            from(ERROR_WINHTTP_CONNECTION_ERROR),
            FetchError::Unreachable
        );
        assert_eq!(from(ERROR_WINHTTP_SECURE_FAILURE), FetchError::Insecure);
        assert_eq!(
            from(ERROR_WINHTTP_SECURE_CHANNEL_ERROR),
            FetchError::Insecure
        );
        assert_eq!(from(5), FetchError::Failed);
    }

    #[test]
    fn text_for_windows_ends_in_a_null() {
        assert_eq!(wide("GET"), [71, 69, 84, 0]);
        assert_eq!(wide(""), [0]);
    }
}
