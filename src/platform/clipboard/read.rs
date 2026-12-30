//! Reading what is on the clipboard.

use std::path::PathBuf;

use windows::Win32::Foundation::{ERROR_SUCCESS, GetLastError, HWND, SetLastError};
use windows::Win32::System::DataExchange::{
    EnumClipboardFormats, GetClipboardData, GetClipboardFormatNameW, GetClipboardOwner,
    GetClipboardSequenceNumber,
};

use super::open::{OpenError, Opened};
use crate::clipboard::formats::{self, Listing};
use crate::clipboard::item::{CopiedText, RichFormat};
use crate::clipboard::port::{Glance, ReadError, ReadLimits, Session, Undeveloped};
use crate::clipboard::privacy::Permit;
use crate::clipboard::wire::{self, DropLimits};
use crate::platform::{hglobal, window_facts, windows_list};

/// Room for the name of a format. The names the app looks for are far
/// shorter; a longer one is cut off and then matches none of them.
const NAME_UNITS: usize = 256;
/// Bytes of the value that says whether a copy may go into a history.
const FLAG_LEN: usize = 4;

/// The clipboard, held open for reading.
pub struct Reading {
    /// What [`Session::glance`] found. Content is read only after it.
    listing: Option<Listing>,
    /// Keeps the clipboard open for as long as this value lives.
    _open: Opened,
}

impl Reading {
    pub(super) fn open(window: HWND) -> Result<Self, ReadError> {
        let open = Opened::open(window).map_err(|error| match error {
            OpenError::Busy => ReadError::Busy,
            OpenError::Failed(code) => ReadError::Failed(code),
        })?;
        Ok(Self {
            listing: None,
            _open: open,
        })
    }

    /// Runs `read` over the bytes of one format.
    ///
    /// Only for formats that hold a block of memory: text, a file list, a
    /// bitmap with its header, and every format with a registered name.
    fn with_format<R>(&self, id: u32, read: impl FnOnce(&[u8]) -> R) -> Result<R, ReadError> {
        // SAFETY: the clipboard is open, as the call requires: `self`
        // holds it open for as long as it lives.
        let handle =
            unsafe { GetClipboardData(id) }.map_err(|error| ReadError::Failed(error.code().0))?;
        // SAFETY: for the formats this is used for, the handle is a block
        // of global memory that the clipboard owns. It stays valid and
        // unchanged while the clipboard is open, which it is until `self`
        // is dropped, and `read` cannot outlive this call.
        unsafe { hglobal::with_bytes(handle, read) }.ok_or(ReadError::Unreadable)
    }

    /// Lists every format on the clipboard. Reads nothing of what was
    /// copied, only the value of the history flag.
    fn list(&self) -> Result<Listing, ReadError> {
        let mut listing = Listing::default();
        let mut id = 0;
        loop {
            // SAFETY: the clipboard is open, as the listing requires. The
            // last error is cleared first, so that the end of the list
            // can be told from a failure.
            id = unsafe {
                SetLastError(ERROR_SUCCESS);
                EnumClipboardFormats(id)
            };
            if id == 0 {
                // SAFETY: the call has no preconditions.
                let error = unsafe { GetLastError() };
                return if error == ERROR_SUCCESS {
                    Ok(listing)
                } else {
                    Err(ReadError::Failed(error.to_hresult().0))
                };
            }
            let name = if formats::is_named(id) {
                name_of(id)
            } else {
                None
            };
            let value = match name.as_deref() {
                Some(name) if formats::has_value(name) => self
                    .with_format(id, |bytes| bytes.iter().take(FLAG_LEN).copied().collect())
                    .ok(),
                _ => None::<Vec<u8>>,
            };
            // A listing that cannot be completed ends here: the pure side
            // says so, and then nothing is read.
            listing.note(id, name.as_deref(), value.as_deref())?;
        }
    }

    fn listed(&self) -> Result<Listing, ReadError> {
        self.listing.ok_or(ReadError::Unreadable)
    }
}

/// The registered name of a format. `None` when Windows does not tell.
fn name_of(id: u32) -> Option<String> {
    let mut name = [0_u16; NAME_UNITS];
    // SAFETY: the call accepts any number and writes at most the length
    // of `name`.
    let length = unsafe { GetClipboardFormatNameW(id, &mut name) };
    let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
    Some(String::from_utf16_lossy(name.get(..length)?))
}

impl Session for Reading {
    fn glance(&mut self) -> Result<Glance, ReadError> {
        let listing = self.list()?;
        self.listing = Some(listing);
        // SAFETY: the call has no preconditions. The clipboard is open,
        // so the number belongs to the formats that were just listed.
        Ok(listing.glance(unsafe { GetClipboardSequenceNumber() }))
    }

    fn source_app(&mut self) -> Option<String> {
        // SAFETY: the call has no preconditions.
        let owner = unsafe { GetClipboardOwner() }.ok()?;
        window_facts::process_of(owner).and_then(windows_list::program_name)
    }

    fn files(&mut self, _permit: &Permit, limits: &ReadLimits) -> Result<Vec<PathBuf>, ReadError> {
        if !self.listed()?.has_files() {
            return Err(ReadError::Unreadable);
        }
        let limits = DropLimits {
            max_files: limits.max_files,
            max_bytes: limits.max_bytes,
        };
        self.with_format(formats::FILES, |block| wire::drop_list(block, limits))?
    }

    fn text(&mut self, _permit: &Permit, limits: &ReadLimits) -> Result<CopiedText, ReadError> {
        let listing = self.listed()?;
        if !listing.has_text() {
            return Err(ReadError::Unreadable);
        }
        let plain = self.with_format(formats::TEXT, |block| {
            wire::text_from_utf16(block, limits.max_bytes)
        })??;
        let renderings = [
            (RichFormat::Html, listing.html()),
            (RichFormat::Rtf, listing.rtf()),
        ];
        let rich = renderings
            .into_iter()
            .filter_map(|(format, id)| {
                // Formatting that cannot be read is left out; the words
                // are kept without it.
                self.with_format(id?, |block| wire::rich(format, block, limits.max_bytes))
                    .ok()?
            })
            .collect();
        Ok(CopiedText { plain, rich })
    }

    fn picture(&mut self, _permit: &Permit, limits: &ReadLimits) -> Result<Undeveloped, ReadError> {
        let listing = self.listed()?;
        if let Some(id) = listing.png() {
            match self.with_format(id, |block| wire::picture_png(block, limits)) {
                Ok(Ok(picture)) => return Ok(picture),
                Ok(Err(ReadError::TooLarge)) => return Err(ReadError::TooLarge),
                // A PNG file that cannot be used is no reason to give up
                // while there is a bitmap beside it.
                Ok(Err(_)) | Err(_) => {}
            }
        }
        if !listing.has_bitmap() {
            return Err(ReadError::Unreadable);
        }
        self.with_format(formats::BITMAP, |block| wire::picture_bitmap(block, limits))?
    }
}
