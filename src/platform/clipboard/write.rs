//! Putting an item back on the clipboard.

use windows::Win32::Foundation::{E_INVALIDARG, HWND};
use windows::Win32::System::DataExchange::{
    EmptyClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::core::{Error, HSTRING};

use super::open::{OpenError, Opened};
use crate::clipboard::outgoing::{self, Payload, Slot};
use crate::clipboard::port::{Form, PasteError};
use crate::platform::hglobal::Block;
use crate::platform::picture;
use crate::theme::clipboard::PICTURE_MAX_PIXELS;

fn failed(error: Error) -> PasteError {
    PasteError::Failed(error.code().0)
}

/// The number of a format with a registered name. Registering a name
/// that is known already gives the number it has.
fn number_of(slot: Slot) -> Result<u32, PasteError> {
    let name = match slot {
        Slot::Fixed(id) => return Ok(id),
        Slot::Named(name) => HSTRING::from(name),
    };
    // SAFETY: `name` is a zero-terminated string that outlives the call.
    match unsafe { RegisterClipboardFormatW(&name) } {
        0 => Err(failed(Error::from_win32())),
        id => Ok(id),
    }
}

/// Replaces what is on the clipboard by `forms`, as [`outgoing::plan`]
/// lays them out.
pub fn write(window: HWND, forms: &[Form<'_>]) -> Result<(), PasteError> {
    let plan = outgoing::plan(forms).ok_or(PasteError::Failed(E_INVALIDARG.0))?;
    // Every block is made before the clipboard is touched. Whatever fails
    // here leaves the clipboard as it was, and no other program has to
    // wait while a picture is unpacked.
    let mut blocks = Vec::with_capacity(plan.len());
    for block in &plan {
        let memory = match &block.payload {
            Payload::Bytes(bytes) => Block::from_bytes(bytes),
            Payload::BitmapOf(png) => picture::bitmap_block(png, PICTURE_MAX_PIXELS),
        };
        blocks.push((number_of(block.slot)?, memory.map_err(failed)?));
    }
    let _open = Opened::open(window).map_err(|error| match error {
        OpenError::Busy => PasteError::Busy,
        OpenError::Failed(code) => PasteError::Failed(code),
    })?;
    // SAFETY: the clipboard is open, by this thread, for `window`. The
    // call makes that window the owner, which placing data requires.
    unsafe { EmptyClipboard() }.map_err(failed)?;
    for (id, memory) in blocks {
        // SAFETY: the clipboard is open and was emptied by this thread.
        // The handle is a block of movable global memory that this app
        // owns and has no lock on, which is what the call takes.
        unsafe { SetClipboardData(id, memory.handle()) }.map_err(failed)?;
        // The clipboard owns the block from here on. The blocks not yet
        // placed are freed when the loop is left early.
        memory.release();
    }
    Ok(())
}
