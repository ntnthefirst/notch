//! Holding the clipboard open, and letting go of it on every path.

use std::marker::PhantomData;
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, OpenClipboard};

use crate::clipboard::port::retry;
use crate::theme::clipboard::{OPEN_ATTEMPTS, OPEN_RETRY_MS};

/// Why the clipboard did not open.
pub(super) enum OpenError {
    /// Another program kept it open for as long as the app waits.
    Busy,
    /// Windows refused, with this code.
    Failed(i32),
}

/// The clipboard, open. No other program can open it until this value is
/// dropped, which closes it again.
pub(super) struct Opened {
    // The clipboard is closed by the thread that opened it.
    _same_thread: PhantomData<*const ()>,
}

impl Opened {
    /// Opens the clipboard for `window`, trying a few times when another
    /// program holds it. Every program opens the clipboard only for the
    /// moment it reads or writes, so a short wait is usually enough.
    pub(super) fn open(window: HWND) -> Result<Self, OpenError> {
        let attempt = || {
            // SAFETY: the call accepts any window value and fails for one
            // that is no window. On success the clipboard is open for
            // this thread; the value returned closes it again.
            match unsafe { OpenClipboard(window) } {
                Ok(()) => Some(Ok(Self {
                    _same_thread: PhantomData,
                })),
                // Another program has it open: worth another try.
                Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => None,
                Err(error) => Some(Err(OpenError::Failed(error.code().0))),
            }
        };
        let wait = || thread::sleep(Duration::from_millis(u64::from(OPEN_RETRY_MS)));
        retry(OPEN_ATTEMPTS, wait, attempt).unwrap_or(Err(OpenError::Busy))
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: balances the successful OpenClipboard in `open`, on the
        // same thread, as the type cannot leave it.
        let _ = unsafe { CloseClipboard() };
    }
}
