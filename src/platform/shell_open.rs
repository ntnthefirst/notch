//! Opening a file or a link with the program Windows has for it.
//!
//! What to open is handed to the shell as one plain name, never as part of
//! a command line, so nothing in a name can turn into an argument. The
//! checks Windows does on a file from the internet stay on.

use std::ffi::OsStr;
use std::path::Path;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{Error, HSTRING, PCWSTR};

use super::files::is_whole;
use crate::net::HttpsUrl;
use crate::notifications::OpenError;

/// Opens a file or a folder. A path that does not name its drive is
/// refused: the shell would go looking for it.
///
/// Call this only in answer to a click by the user, on a thread that has
/// entered COM and not on the one that owns the window. No test calls it.
pub fn open_file(path: &Path) -> Result<(), OpenError> {
    if !is_whole(path) || !path.exists() {
        return Err(OpenError::NotFound);
    }
    open(path.as_os_str())
}

/// Opens a link in the browser of the user. The type only holds `https`
/// addresses on the public internet, so nothing else can reach the shell
/// from here.
///
/// Call this only in answer to a click by the user, as above. No test
/// calls it.
pub fn open_link(url: &HttpsUrl) -> Result<(), OpenError> {
    open(OsStr::new(url.as_str()))
}

fn open(name: &OsStr) -> Result<(), OpenError> {
    let name = HSTRING::from(name);
    let mut request = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // No dialog on failure: the failure is a value for the caller. Not
        // asynchronous, so it also works from a thread that ends right
        // after.
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpFile: PCWSTR(name.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `request` is fully initialised with its own size, and the
    // null-terminated name it points to outlives the call.
    unsafe { ShellExecuteExW(&mut request) }.map_err(|error| reason(&error))
}

fn reason(error: &Error) -> OpenError {
    let gone = [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND];
    if gone.iter().any(|code| code.to_hresult() == error.code()) {
        OpenError::NotFound
    } else {
        OpenError::Failed(error.code().0)
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;

    use super::*;

    // Nothing here opens anything.

    #[test]
    fn what_is_gone_is_told_from_what_failed() {
        let gone = Error::from(ERROR_PATH_NOT_FOUND.to_hresult());
        assert_eq!(reason(&gone), OpenError::NotFound);
        let refused = Error::from(ERROR_ACCESS_DENIED.to_hresult());
        let failed = OpenError::Failed(refused.code().0);
        assert_eq!(reason(&refused), failed);
    }
}
