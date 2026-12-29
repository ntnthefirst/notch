//! The IANA to Windows zone name mapping of ICU, which ships with Windows
//! as `icu.dll` since version 1903.
//!
//! The library is loaded on first use instead of being linked: it is only
//! needed once a calendar names an IANA zone, and the app must still start
//! on a system that lacks it.

use windows::Win32::Foundation::{HANDLE, HMODULE};
use windows::Win32::Globalization::{U_ZERO_ERROR, UErrorCode};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{Owned, s, w};

/// Room for the longest Windows zone name; they stay under 64 characters.
const NAME_CAPACITY: usize = 128;

/// `ucal_getWindowsTimeZoneID` as declared in ICU's `ucal.h`.
type GetWindowsTimeZoneId =
    unsafe extern "C" fn(*const u16, i32, *mut u16, i32, *mut UErrorCode) -> i32;

pub(super) struct Icu {
    get_windows_id: GetWindowsTimeZoneId,
    /// Keeps the library loaded for as long as the function can be called.
    _library: Owned<HMODULE>,
}

// SAFETY: a module handle is valid on every thread of the process, and ICU
// documents its functions as safe to call from several threads at once.
unsafe impl Send for Icu {}
// SAFETY: as above; the struct has no state of its own that could race.
unsafe impl Sync for Icu {}

impl Icu {
    /// Loads ICU, or returns `None` on a system without it.
    pub(super) fn load() -> Option<Self> {
        // SAFETY: the name is a null-terminated literal. Searching only the
        // system folder keeps a library of the same name elsewhere out.
        let library = unsafe {
            LoadLibraryExW(
                w!("icu.dll"),
                HANDLE::default(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        }
        .ok()?;
        // SAFETY: the handle was just returned to us and nothing else owns
        // it.
        let library = unsafe { Owned::new(library) };
        // SAFETY: `library` is a loaded module and the name is a
        // null-terminated literal.
        let function = unsafe { GetProcAddress(*library, s!("ucal_getWindowsTimeZoneID")) }?;
        // SAFETY: ICU exports this name with exactly the signature of
        // `GetWindowsTimeZoneId`, and on every Windows target a C function
        // pointer has the size and layout of the one `GetProcAddress`
        // returns.
        let get_windows_id = unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, GetWindowsTimeZoneId>(
                function,
            )
        };
        Some(Self {
            get_windows_id,
            _library: library,
        })
    }

    /// The Windows name for an IANA zone, or `None` when ICU knows none.
    pub(super) fn windows_name(&self, iana: &str) -> Option<String> {
        let id: Vec<u16> = iana.encode_utf16().collect();
        let id_length = i32::try_from(id.len()).ok()?;
        let mut name = [0_u16; NAME_CAPACITY];
        let mut status = U_ZERO_ERROR;
        // SAFETY: `id` and `name` are valid for the lengths passed along,
        // `status` is valid for writes, and the library is still loaded
        // because `self` owns it.
        let written = unsafe {
            (self.get_windows_id)(
                id.as_ptr(),
                id_length,
                name.as_mut_ptr(),
                NAME_CAPACITY as i32,
                &mut status,
            )
        };
        // ICU reports failures as positive codes and warnings as negative.
        if status.0 > U_ZERO_ERROR.0 {
            return None;
        }
        let length = usize::try_from(written)
            .ok()
            .filter(|length| (1..=NAME_CAPACITY).contains(length))?;
        Some(String::from_utf16_lossy(&name[..length]))
    }
}
