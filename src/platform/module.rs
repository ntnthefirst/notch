//! A program file as Windows has it loaded: the place where resources
//! such as icons are read from.

#[cfg(feature = "dev")]
use std::os::windows::ffi::OsStrExt;
#[cfg(feature = "dev")]
use std::path::Path;

use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(feature = "dev")]
use windows::Win32::System::LibraryLoader::{
    FindResourceW, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW,
    LoadResource, LockResource, SizeofResource,
};
#[cfg(feature = "dev")]
use windows::core::PCWSTR;
use windows::core::Result;

/// A loaded program file.
pub struct Module {
    handle: HMODULE,
    /// Whether this value loaded the file, and so has to let go of it.
    opened: bool,
}

impl Module {
    /// The program that is running.
    pub fn current() -> Result<Self> {
        // SAFETY: without a name the call has no preconditions. It gives
        // the handle of the program itself, which stays valid until the
        // process ends.
        let handle = unsafe { GetModuleHandleW(None) }?;
        Ok(Self {
            handle,
            opened: false,
        })
    }

    /// A program file opened for its resources only: none of its code is
    /// loaded or run. For tests that inspect a built program.
    #[cfg(feature = "dev")]
    pub fn open_resources(path: &Path) -> Result<Self> {
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let flags = LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE;
        // SAFETY: `path` ends with a zero and outlives the call.
        let handle = unsafe { LoadLibraryExW(PCWSTR(path.as_ptr()), None, flags) }?;
        Ok(Self {
            handle,
            opened: true,
        })
    }

    /// The bytes of the resource of `kind` with number `id`, or `None`
    /// when the file has no such resource.
    #[cfg(feature = "dev")]
    pub fn resource(&self, kind: u16, id: u16) -> Option<&[u8]> {
        // SAFETY: the handle is valid for as long as `self` lives. A
        // resource is part of the loaded file and stays in memory, without
        // changing, for just as long, which is the lifetime of the slice.
        // Its start and length come from the same resource.
        unsafe {
            let found = FindResourceW(self.handle, number(id), number(kind));
            if found.is_invalid() {
                return None;
            }
            let length = SizeofResource(self.handle, found) as usize;
            let loaded = LoadResource(self.handle, found).ok()?;
            let start = LockResource(loaded).cast::<u8>();
            (!start.is_null()).then(|| std::slice::from_raw_parts(start, length))
        }
    }

    pub(crate) fn raw(&self) -> HMODULE {
        self.handle
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        if self.opened {
            // SAFETY: balances the load in `open_resources`. The handle is
            // not used after this.
            let _ = unsafe { FreeLibrary(self.handle) };
        }
    }
}

/// A resource number in the form the resource calls take in place of a
/// name: a pointer whose value is the number.
#[cfg(feature = "dev")]
fn number(value: u16) -> PCWSTR {
    PCWSTR(usize::from(value) as *const u16)
}
