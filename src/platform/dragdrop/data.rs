//! The data object that carries files out of the panel.
//!
//! It offers one thing of its own: a list of files. Beyond that it keeps
//! whatever it is handed, because the shell stores the picture that
//! follows the pointer, and what it needs to draw it, in the data object
//! of the drag.

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::path::PathBuf;

use windows::Win32::Foundation::{
    BOOL, DATA_S_SAMEFORMATETC, DV_E_FORMATETC, DV_E_TYMED, E_INVALIDARG, E_NOTIMPL, E_POINTER,
    OLE_E_ADVISENOTSUPPORTED, RPC_E_WRONG_THREAD, S_OK,
};
use windows::Win32::System::Com::{
    DATADIR_GET, DVASPECT_CONTENT, FORMATETC, IAdviseSink, IDataObject, IDataObject_Impl,
    IEnumFORMATETC, IEnumSTATDATA, IStream, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL, TYMED_ISTREAM,
};
use windows::Win32::System::Ole::{CF_UNICODETEXT, ReleaseStgMedium};
use windows::Win32::UI::Shell::SHCreateStdEnumFmtEtc;
use windows::core::{HRESULT, Result, implement};

use super::bound::ThreadBound;
use super::formats;
use super::memory::{self, Global};

/// One thing the data object holds.
struct Entry {
    format: u16,
    aspect: u32,
    content: Content,
}

enum Content {
    /// Handed out as a fresh global memory block each time.
    Bytes(Vec<u8>),
    /// Handed out as the same stream each time, as streams are shared.
    Stream(IStream),
}

impl Content {
    const fn medium_kind(&self) -> u32 {
        match self {
            Self::Bytes(_) => TYMED_HGLOBAL.0 as u32,
            Self::Stream(_) => TYMED_ISTREAM.0 as u32,
        }
    }

    /// A medium the receiver owns and releases.
    fn to_medium(&self) -> Result<STGMEDIUM> {
        match self {
            Self::Bytes(bytes) => Ok(Global::holding(bytes)?.into_medium()),
            Self::Stream(stream) => Ok(STGMEDIUM {
                tymed: self.medium_kind(),
                u: STGMEDIUM_0 {
                    pstm: ManuallyDrop::new(Some(stream.clone())),
                },
                pUnkForRelease: ManuallyDrop::new(None),
            }),
        }
    }
}

impl Entry {
    fn answers(&self, wanted: &FORMATETC) -> bool {
        self.format == wanted.cfFormat && self.aspect == wanted.dwAspect
    }

    fn describe(&self) -> FORMATETC {
        FORMATETC {
            cfFormat: self.format,
            ptd: std::ptr::null_mut(),
            dwAspect: self.aspect,
            lindex: -1,
            tymed: self.content.medium_kind(),
        }
    }
}

#[implement(IDataObject)]
pub(super) struct FileData {
    entries: ThreadBound<RefCell<Vec<Entry>>>,
}

impl FileData {
    /// A data object that offers these files. Fails when none of the
    /// paths can be offered.
    pub(super) fn offering(paths: &[PathBuf]) -> Result<IDataObject> {
        let list = formats::file_list(paths).ok_or(E_INVALIDARG)?;
        let files = Entry {
            format: formats::FILES.0,
            aspect: DVASPECT_CONTENT.0,
            content: Content::Bytes(list),
        };
        Ok(Self::holding(vec![files]))
    }

    /// A data object that offers this text.
    pub(super) fn saying(text: &str) -> IDataObject {
        let wide = text.encode_utf16().chain(std::iter::once(0));
        let entry = Entry {
            format: CF_UNICODETEXT.0,
            aspect: DVASPECT_CONTENT.0,
            content: Content::Bytes(wide.flat_map(u16::to_le_bytes).collect()),
        };
        Self::holding(vec![entry])
    }

    fn holding(entries: Vec<Entry>) -> IDataObject {
        let entries = ThreadBound::new(RefCell::new(entries));
        Self { entries }.into()
    }

    /// A data object that offers nothing until it is handed something.
    #[cfg(test)]
    pub(super) fn empty() -> IDataObject {
        Self::holding(Vec::new())
    }

    fn entries(&self) -> Result<&RefCell<Vec<Entry>>> {
        self.entries.get().ok_or(RPC_E_WRONG_THREAD.into())
    }

    /// Whether `wanted` can be handed out: `S_OK`, or the reason not.
    fn query(&self, wanted: &FORMATETC) -> HRESULT {
        let Ok(entries) = self.entries() else {
            return RPC_E_WRONG_THREAD;
        };
        match entries.borrow().iter().find(|entry| entry.answers(wanted)) {
            None => DV_E_FORMATETC,
            Some(entry) if entry.content.medium_kind() & wanted.tymed == 0 => DV_E_TYMED,
            Some(_) => S_OK,
        }
    }
}

/// Copies what a medium holds, so the copy can outlive the medium.
///
/// # Safety
///
/// `medium` must be a valid medium whose tag matches its content.
unsafe fn copy_of(medium: &STGMEDIUM) -> Result<Content> {
    if medium.tymed == TYMED_HGLOBAL.0 as u32 {
        // SAFETY: the tag says the union holds a block, and the caller
        // promises the medium is valid, so the block is live for the
        // call.
        let bytes = unsafe { memory::with_bytes(medium.u.hGlobal, <[u8]>::to_vec) };
        bytes.map(Content::Bytes).ok_or(E_INVALIDARG.into())
    } else if medium.tymed == TYMED_ISTREAM.0 as u32 {
        // SAFETY: the tag says the union holds a stream. Cloning takes a
        // reference of our own and leaves theirs alone.
        let stream = unsafe { (*medium.u.pstm).clone() };
        stream.map(Content::Stream).ok_or(E_INVALIDARG.into())
    } else {
        Err(DV_E_TYMED.into())
    }
}

impl IDataObject_Impl for FileData_Impl {
    fn GetData(&self, wanted: *const FORMATETC) -> Result<STGMEDIUM> {
        // SAFETY: COM passes a pointer that is valid for the call, or
        // null, which becomes an error here.
        let wanted = unsafe { wanted.as_ref() }.ok_or(E_POINTER)?;
        self.query(wanted).ok()?;
        let entries = self.entries()?.borrow();
        let entry = entries.iter().find(|entry| entry.answers(wanted));
        entry.ok_or(DV_E_FORMATETC)?.content.to_medium()
    }

    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn QueryGetData(&self, wanted: *const FORMATETC) -> HRESULT {
        // SAFETY: as in `GetData`.
        match unsafe { wanted.as_ref() } {
            Some(wanted) => self.query(wanted),
            None => E_POINTER,
        }
    }

    fn GetCanonicalFormatEtc(&self, given: *const FORMATETC, same: *mut FORMATETC) -> HRESULT {
        // SAFETY: as in `GetData`, for both pointers; the second one is
        // valid for a write.
        let (Some(given), Some(same)) = (unsafe { given.as_ref() }, unsafe { same.as_mut() })
        else {
            return E_POINTER;
        };
        // Nothing here depends on a target device, so every way to ask
        // for a format gives the same data.
        *same = *given;
        same.ptd = std::ptr::null_mut();
        DATA_S_SAMEFORMATETC
    }

    fn SetData(
        &self,
        format: *const FORMATETC,
        medium: *const STGMEDIUM,
        release: BOOL,
    ) -> Result<()> {
        // SAFETY: as in `GetData`, for both pointers.
        let format = unsafe { format.as_ref() }.ok_or(E_POINTER)?;
        // SAFETY: as above.
        let given = unsafe { medium.as_ref() }.ok_or(E_POINTER)?;
        let entry = Entry {
            format: format.cfFormat,
            aspect: format.dwAspect,
            // SAFETY: the caller hands in a valid medium.
            content: unsafe { copy_of(given) }?,
        };
        let replaced = {
            let mut entries = self.entries()?.borrow_mut();
            let old = entries.iter().position(|old| old.answers(format));
            let replaced = old.map(|index| entries.swap_remove(index));
            entries.push(entry);
            replaced
        };
        // Outside the borrow: letting go of a stream calls into someone
        // else's code.
        drop(replaced);
        if release.as_bool() {
            // The medium is ours now, and a copy of what it holds was
            // taken above, so it can go.
            // SAFETY: the caller gave up the medium by asking for its
            // release, so this bitwise copy is its only owner, and it is
            // released exactly once.
            unsafe { ReleaseStgMedium(&mut std::ptr::read(medium)) };
        }
        Ok(())
    }

    fn EnumFormatEtc(&self, direction: u32) -> Result<IEnumFORMATETC> {
        if direction != DATADIR_GET.0 as u32 {
            return Err(E_NOTIMPL.into());
        }
        let formats: Vec<FORMATETC> = {
            let entries = self.entries()?.borrow();
            entries.iter().map(Entry::describe).collect()
        };
        // SAFETY: the slice is valid for the call, which copies it.
        unsafe { SHCreateStdEnumFmtEtc(&formats) }
    }

    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Option<&IAdviseSink>) -> Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn DUnadvise(&self, _: u32) -> Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}
