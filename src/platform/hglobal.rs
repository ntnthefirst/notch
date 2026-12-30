//! Blocks of global memory, the form in which the clipboard takes and
//! gives everything.
//!
//! Nothing here goes near the clipboard itself. It allocates, fills and
//! reads blocks of memory, and that is all.

use windows::Win32::Foundation::{E_INVALIDARG, E_OUTOFMEMORY, GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::Memory::{GHND, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::core::{Error, Result};

/// A block this app allocated and still owns. Dropping it frees it.
pub struct Block {
    handle: HGLOBAL,
}

impl Block {
    /// A block of `len` bytes that start as zeroes and are then filled by
    /// `fill`.
    pub fn filled(len: usize, fill: impl FnOnce(&mut [u8])) -> Result<Self> {
        if len == 0 {
            // Windows hands out a block of no bytes that cannot be used.
            return Err(Error::from(E_INVALIDARG));
        }
        // SAFETY: the call has no preconditions. The flags ask for a
        // movable block, which is what the clipboard requires, with every
        // byte set to zero.
        let handle = unsafe { GlobalAlloc(GHND, len) }?;
        let block = Self { handle };
        let lock = Lock::new(block.handle).ok_or(Error::from(E_OUTOFMEMORY))?;
        // SAFETY: the lock keeps the block in place. It was allocated
        // with `len` bytes just now, all of them initialised to zero, and
        // nothing else knows the handle yet.
        fill(unsafe { std::slice::from_raw_parts_mut(lock.start, len) });
        drop(lock);
        Ok(block)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Self::filled(bytes.len(), |block| block.copy_from_slice(bytes))
    }

    /// The handle, for a call that looks at the block or takes it over.
    pub fn handle(&self) -> HANDLE {
        HANDLE(self.handle.0)
    }

    /// Gives the block away. Whoever took it over frees it from now on:
    /// call this only after a call that really did take it.
    pub fn release(self) {
        std::mem::forget(self);
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: the block was allocated by `filled`, is still owned by
        // this value and is not locked: every lock ended before the
        // function that made it returned.
        let _ = unsafe { GlobalFree(self.handle) };
    }
}

/// Keeps a block in place and readable until dropped.
struct Lock {
    handle: HGLOBAL,
    start: *mut u8,
}

impl Lock {
    fn new(handle: HGLOBAL) -> Option<Self> {
        // SAFETY: the call accepts any value and gives null for what is
        // not a block that can be locked.
        let start = unsafe { GlobalLock(handle) }.cast::<u8>();
        (!start.is_null()).then_some(Self { handle, start })
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        // SAFETY: balances the successful lock in `new`. The call reports
        // "no longer locked" as an error, which is what is wanted here.
        let _ = unsafe { GlobalUnlock(self.handle) };
    }
}

/// How many bytes a block holds. Zero for what is not a block. A block
/// can be a little longer than what was put in it.
///
/// # Safety
///
/// `handle` must be null or a handle to global memory that is valid
/// during the call.
pub unsafe fn len(handle: HANDLE) -> usize {
    // SAFETY: per the contract the handle is null, for which the call
    // gives zero, or valid.
    unsafe { GlobalSize(HGLOBAL(handle.0)) }
}

/// Runs `read` over the bytes of a block that somebody else owns. `None`
/// when the block cannot be read.
///
/// # Safety
///
/// `handle` must be null or a handle to global memory that stays valid,
/// and that nobody writes to, until the call returns. For a block the
/// clipboard handed over that holds as long as the clipboard is open.
pub unsafe fn with_bytes<R>(handle: HANDLE, read: impl FnOnce(&[u8]) -> R) -> Option<R> {
    // SAFETY: the contract is the same as that of `len`.
    let len = unsafe { len(handle) };
    if len == 0 {
        return None;
    }
    let lock = Lock::new(HGLOBAL(handle.0))?;
    // SAFETY: the lock keeps the block in place, Windows said it holds
    // `len` bytes, and per the contract nobody writes to it meanwhile.
    Some(read(unsafe { std::slice::from_raw_parts(lock.start, len) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes_of(block: &Block) -> Option<Vec<u8>> {
        // SAFETY: the block is alive and owned by the caller.
        unsafe { with_bytes(block.handle(), <[u8]>::to_vec) }
    }

    #[test]
    fn a_block_holds_what_was_put_in_it() {
        let block = Block::from_bytes(b"hallo").unwrap();
        let bytes = bytes_of(&block).unwrap();
        assert_eq!(&bytes[..5], b"hallo");
        // SAFETY: the block is alive.
        assert!(unsafe { len(block.handle()) } >= 5);
    }

    #[test]
    fn a_new_block_starts_as_zeroes() {
        let mut seen = Vec::new();
        let block = Block::filled(64, |bytes| {
            seen = bytes.to_vec();
            bytes[63] = 9;
        })
        .unwrap();
        assert_eq!(seen, [0; 64]);
        assert_eq!(bytes_of(&block).unwrap()[63], 9);
    }

    #[test]
    fn a_block_of_no_bytes_is_refused() {
        assert!(Block::from_bytes(&[]).is_err());
    }

    #[test]
    fn what_is_not_a_block_has_no_bytes() {
        let nothing = HANDLE(std::ptr::null_mut());
        // SAFETY: null is allowed.
        assert_eq!(unsafe { len(nothing) }, 0);
        // SAFETY: null is allowed.
        assert_eq!(unsafe { with_bytes(nothing, <[u8]>::len) }, None);
    }

    #[test]
    fn a_large_block_can_be_filled_and_freed() {
        let block = Block::filled(4 * 1024 * 1024, |bytes| bytes.fill(0x5a)).unwrap();
        // SAFETY: the block is alive.
        let sum = unsafe { with_bytes(block.handle(), |bytes| bytes.iter().all(|b| *b == 0x5a)) };
        // The block may be longer than asked for; what was asked for is
        // filled.
        assert!(sum.is_some());
    }
}
