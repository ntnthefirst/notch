//! Global memory blocks, the form in which drag and drop passes bytes
//! from one program to another.

use windows::Win32::Foundation::{E_OUTOFMEMORY, GlobalFree, HGLOBAL};
use windows::Win32::System::Com::{STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::ReleaseStgMedium;
use windows::core::Result;

/// A block of global memory that is freed when this value is dropped,
/// unless it was handed on first.
pub(super) struct Global(HGLOBAL);

impl Global {
    /// A new block that holds a copy of `bytes`.
    pub(super) fn holding(bytes: &[u8]) -> Result<Self> {
        // A block of no bytes cannot be locked, and a receiver that gets
        // one cannot tell it from a failure.
        let size = bytes.len().max(1);
        // SAFETY: the call has no preconditions.
        let block = Self(unsafe { GlobalAlloc(GMEM_MOVEABLE, size) }?);
        // SAFETY: the block was allocated just above and is not locked
        // anywhere else.
        let start = unsafe { GlobalLock(block.0) }.cast::<u8>();
        if start.is_null() {
            return Err(E_OUTOFMEMORY.into());
        }
        // SAFETY: `start` points to at least `size` writable bytes that
        // nothing else refers to, and `bytes` is no longer than that.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), start, bytes.len()) };
        // SAFETY: balances the lock above. The call reports "no longer
        // locked" as an error with no error code, which is the outcome
        // wanted here.
        let _ = unsafe { GlobalUnlock(block.0) };
        Ok(block)
    }

    /// Hands the block on as the content of a medium. Whoever gets the
    /// medium frees the block by releasing the medium.
    pub(super) fn into_medium(self) -> STGMEDIUM {
        let block = self.0;
        std::mem::forget(self);
        STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: block },
            pUnkForRelease: std::mem::ManuallyDrop::new(None),
        }
    }
}

impl Drop for Global {
    fn drop(&mut self) {
        // SAFETY: the block came from GlobalAlloc, is not locked, and was
        // not handed on, or this value would have been forgotten.
        let _ = unsafe { GlobalFree(self.0) };
    }
}

/// A medium received from a data object, released when this value is
/// dropped.
pub(super) struct Medium(STGMEDIUM);

impl Medium {
    pub(super) const fn new(medium: STGMEDIUM) -> Self {
        Self(medium)
    }

    /// The global memory block in the medium, when that is what it holds.
    pub(super) fn global(&self) -> Option<HGLOBAL> {
        if self.0.tymed != TYMED_HGLOBAL.0 as u32 {
            return None;
        }
        // SAFETY: the tag checked above says the union holds a block.
        let block = unsafe { self.0.u.hGlobal };
        (!block.is_invalid()).then_some(block)
    }

    /// The medium itself, to pass on without giving it away.
    #[cfg(test)]
    pub(super) const fn raw(&self) -> &STGMEDIUM {
        &self.0
    }

    /// Runs `read` on the bytes of the block in the medium.
    pub(super) fn with_bytes<T>(&self, read: impl FnOnce(&[u8]) -> T) -> Option<T> {
        // SAFETY: the block belongs to this medium, which stays alive and
        // unchanged for the whole call.
        unsafe { with_bytes(self.global()?, read) }
    }
}

impl Drop for Medium {
    fn drop(&mut self) {
        // SAFETY: the medium came from a data object, which hands its
        // ownership to the caller, and it is released only here.
        unsafe { ReleaseStgMedium(&mut self.0) };
    }
}

/// Runs `read` on the bytes of a global memory block. Gives nothing when
/// the block cannot be locked.
///
/// # Safety
///
/// `block` must be a live global memory block that nobody frees or
/// resizes during the call.
pub(super) unsafe fn with_bytes<T>(block: HGLOBAL, read: impl FnOnce(&[u8]) -> T) -> Option<T> {
    // SAFETY: the caller promises a live block. Locking pins it in place.
    let start = unsafe { GlobalLock(block) }.cast::<u8>();
    if start.is_null() {
        return None;
    }
    // SAFETY: the block is live, so its size can be asked.
    let size = unsafe { GlobalSize(block) };
    // SAFETY: a locked block is readable for its whole size, and the
    // caller promises it stays as it is until the unlock below.
    let value = read(unsafe { std::slice::from_raw_parts(start, size) });
    // SAFETY: balances the lock above; see `Global::holding` for why the
    // result says nothing.
    let _ = unsafe { GlobalUnlock(block) };
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes_of(block: &Global) -> Vec<u8> {
        // SAFETY: the block is owned by `block` and alive.
        unsafe { with_bytes(block.0, <[u8]>::to_vec) }.unwrap()
    }

    #[test]
    fn a_block_holds_what_was_put_in() {
        let block = Global::holding(b"hello").unwrap();
        // Windows may round the size of a block up.
        assert_eq!(&bytes_of(&block)[..5], b"hello");
    }

    #[test]
    fn an_empty_block_is_still_a_block() {
        let block = Global::holding(b"").unwrap();
        assert!(!bytes_of(&block).is_empty());
    }

    #[test]
    fn a_medium_gives_its_block_and_frees_it_when_dropped() {
        let medium = Medium::new(Global::holding(b"abc").unwrap().into_medium());
        assert!(medium.global().is_some());
        let start = medium.with_bytes(|bytes| bytes[..3].to_vec());
        assert_eq!(start.unwrap(), b"abc");
    }

    #[test]
    fn a_medium_of_another_kind_gives_no_block() {
        let medium = Medium::new(STGMEDIUM::default());
        assert!(medium.global().is_none());
        assert_eq!(medium.with_bytes(<[u8]>::len), None);
    }
}
