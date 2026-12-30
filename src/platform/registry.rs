//! Reading the registry of the signed-in user.
//!
//! Nothing here can write: keys are opened for reading only, and no call
//! that creates, sets or deletes is used.

use std::ffi::c_void;

use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME,
    REG_NOTIFY_THREAD_AGNOSTIC, RRF_RT_REG_DWORD, RRF_RT_REG_QWORD, RegCloseKey, RegEnumKeyExW,
    RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW,
};
use windows::core::{HSTRING, PWSTR, Result};

use super::event::Event;

/// A key name is at most 255 characters; one more for the end mark.
const NAME_UNITS: usize = 256;

/// An open key. Closed when dropped.
#[derive(Debug)]
pub struct Key(HKEY);

// SAFETY: a registry handle belongs to the process, not to the thread that
// opened it, and every call on it is safe from any thread.
unsafe impl Send for Key {}

impl Key {
    /// Opens a key of the signed-in user, by its path below the root.
    pub fn open_user(path: &str) -> Result<Self> {
        Self::open(HKEY_CURRENT_USER, path)
    }

    /// Opens a key below this one.
    pub fn open_child(&self, path: &str) -> Result<Self> {
        Self::open(self.0, path)
    }

    fn open(parent: HKEY, path: &str) -> Result<Self> {
        let path = HSTRING::from(path);
        let mut key = HKEY::default();
        // SAFETY: `parent` is an open key or a predefined root, `path` is a
        // null-terminated string that outlives the call, and `key` is
        // valid for the write.
        unsafe { RegOpenKeyExW(parent, &path, 0, KEY_READ, &mut key) }.ok()?;
        Ok(Self(key))
    }

    /// The names of the keys directly below this one, at most `limit`.
    pub fn subkeys(&self, limit: usize) -> Vec<String> {
        let mut names = Vec::new();
        for index in 0..u32::try_from(limit).unwrap_or(u32::MAX) {
            let mut name = [0_u16; NAME_UNITS];
            let mut length = NAME_UNITS as u32;
            // SAFETY: the key is open, `name` holds `length` units, and
            // the unused outputs may be absent.
            let result = unsafe {
                RegEnumKeyExW(
                    self.0,
                    index,
                    PWSTR(name.as_mut_ptr()),
                    &mut length,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                )
            };
            if result == ERROR_NO_MORE_ITEMS {
                break;
            }
            // A name that does not fit cannot be a key name; skip it.
            if result == ERROR_SUCCESS {
                let units = name.get(..length as usize).unwrap_or(&name);
                names.push(String::from_utf16_lossy(units));
            }
        }
        names
    }

    /// The 64-bit number stored as `value` in the key `subkey` below this
    /// one. `None` when it is missing or is something else.
    pub fn qword(&self, subkey: &str, value: &str) -> Option<u64> {
        let subkey = HSTRING::from(subkey);
        let value = HSTRING::from(value);
        let mut number = 0_u64;
        let mut size = size_of::<u64>() as u32;
        let target: *mut u64 = &mut number;
        // SAFETY: the key is open, both names are null-terminated strings
        // that outlive the call, and `target` points to `size` writable
        // bytes. The type restriction makes anything but a 64-bit number
        // fail without writing.
        let result = unsafe {
            RegGetValueW(
                self.0,
                &subkey,
                &value,
                RRF_RT_REG_QWORD,
                None,
                Some(target.cast::<c_void>()),
                Some(&mut size),
            )
        };
        result.is_ok().then_some(number)
    }

    /// The 32-bit number stored as `value` in the key `subkey` below this
    /// one. `None` when it is missing or is something else.
    pub fn dword(&self, subkey: &str, value: &str) -> Option<u32> {
        let subkey = HSTRING::from(subkey);
        let value = HSTRING::from(value);
        let mut number = 0_u32;
        let mut size = size_of::<u32>() as u32;
        let target: *mut u32 = &mut number;
        // SAFETY: the key is open, both names are null-terminated strings
        // that outlive the call, and `target` points to `size` writable
        // bytes. The type restriction makes anything but a 32-bit number
        // fail without writing.
        let result = unsafe {
            RegGetValueW(
                self.0,
                &subkey,
                &value,
                RRF_RT_REG_DWORD,
                None,
                Some(target.cast::<c_void>()),
                Some(&mut size),
            )
        };
        result.is_ok().then_some(number)
    }

    /// Asks Windows to set `event` the next time anything in or below this
    /// key changes. It does so once; ask again after each time.
    pub fn notify_once(&self, event: &Event) -> Result<()> {
        // Not tied to the calling thread, so the request outlives it.
        let filter =
            REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_THREAD_AGNOSTIC;
        // SAFETY: the key is open and the event handle is live. Windows
        // keeps its own reference to the event for as long as it needs it.
        unsafe { RegNotifyChangeKeyValue(self.0, true, filter, event.raw(), true) }.ok()
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by `open` and is closed only here.
        // A failure to close leaves nothing to do.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::event::{Woken, wait_any};

    /// A key every Windows user has.
    const PRESENT: &str = r"Software\Microsoft\Windows\CurrentVersion";

    #[test]
    fn a_key_of_the_user_lists_its_subkeys() {
        let key = Key::open_user(PRESENT).unwrap();
        let names = key.subkeys(1_000);
        assert!(
            names
                .iter()
                .any(|name| name.eq_ignore_ascii_case("Explorer"))
        );
        assert!(names.iter().all(|name| !name.is_empty()));
        assert!(key.open_child("Explorer").is_ok());
    }

    #[test]
    fn listing_stops_at_the_limit() {
        let key = Key::open_user(PRESENT).unwrap();
        assert_eq!(key.subkeys(2).len(), 2);
        assert!(key.subkeys(0).is_empty());
    }

    #[test]
    fn a_missing_key_or_value_is_an_error_or_nothing() {
        assert!(Key::open_user(r"Software\Notch.NoSuchKey.UnitTest").is_err());
        let key = Key::open_user(PRESENT).unwrap();
        assert!(key.open_child("NoSuchKey.UnitTest").is_err());
        assert_eq!(key.qword("Explorer", "NoSuchValue.UnitTest"), None);
        assert_eq!(key.qword("NoSuchKey.UnitTest", "Anything"), None);
    }

    #[test]
    fn a_watched_key_sets_the_event_at_the_latest_when_it_is_closed() {
        let key = Key::open_user(PRESENT).unwrap();
        let event = Event::new().unwrap();
        key.notify_once(&event).unwrap();
        // Windows also sets the event when the key goes away, so this
        // does not depend on anything changing in the registry.
        drop(key);
        assert_eq!(wait_any(&[&event], Some(20_000)).unwrap(), Woken::By(0));
    }
}
