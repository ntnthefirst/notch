//! The clipboard of Windows: the calls behind the real clipboard port.
//!
//! There is one clipboard for the whole PC, and every desktop shares it,
//! the hidden test desktop included. Code in this folder reads what the
//! user copied, replaces it, and presses keys in the window the user works
//! in. So nothing in this folder may ever run in a test, and there are no
//! tests here. A test profile gets a clipboard that exists inside the
//! process instead; [`crate::ports`] sees to that.
//!
//! To keep that affordable, this folder only fetches and carries. What a
//! change holds, whether it may be read, what the bytes mean, what goes
//! back and which keys are pressed is all decided in
//! [`crate::clipboard`], where it is tested without Windows. Pictures are
//! converted in [`super::picture`], which is tested on bytes in memory.
//!
//! Every function here belongs to the thread that owns the window it is
//! given.

mod open;
mod paste;
mod read;
mod write;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, GetClipboardSequenceNumber, RemoveClipboardFormatListener,
};
use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};

use crate::clipboard::formats;
use crate::clipboard::port::{ReadError, Subscription};

pub use paste::{focused, paste};
pub use read::Reading;
pub use write::write;

// The numbers the pure side knows the fixed formats by are the ones
// Windows uses.
const _: () = assert!(formats::TEXT == CF_UNICODETEXT.0 as u32);
const _: () = assert!(formats::FILES == CF_HDROP.0 as u32);
const _: () = assert!(formats::BITMAP == CF_DIB.0 as u32);

/// Windows reports clipboard changes to the window until this is dropped.
pub struct Listener {
    window: HWND,
}

impl Subscription for Listener {}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: the call accepts any window value. For a window that is
        // gone it fails, and Windows has already stopped reporting to it.
        let _ = unsafe { RemoveClipboardFormatListener(self.window) };
    }
}

/// Asks Windows to post a message to `window` for every change of the
/// clipboard: [`super::service_window::message::CLIPBOARD_CHANGE`].
pub fn listen(window: HWND) -> Result<Listener, ReadError> {
    // SAFETY: the call accepts any window value and fails for one that is
    // no window or that is subscribed already.
    unsafe { AddClipboardFormatListener(window) }
        .map_err(|error| ReadError::Failed(error.code().0))?;
    Ok(Listener { window })
}

/// The number Windows gives the current state of the clipboard.
pub fn sequence() -> u32 {
    // SAFETY: the call has no preconditions.
    unsafe { GetClipboardSequenceNumber() }
}

/// Opens the clipboard for reading, in the name of `window`. It is closed
/// again when what this returns is dropped.
pub fn open(window: HWND) -> Result<Reading, ReadError> {
    Reading::open(window)
}
