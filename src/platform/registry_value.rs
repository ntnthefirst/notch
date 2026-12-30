//! Single values in the registry.
//!
//! Every function that changes something works under `HKEY_CURRENT_USER`,
//! on one named value in a key that already exists. Nothing creates or
//! removes a key, and nothing touches a value other than the one that is
//! named. What holds for the whole PC can only be read.
//!
//! This is the one place that can write a value to the registry. Making
//! and removing keys is in [`super::registry_keys`]. Walking and watching
//! keys is in [`super::registry`], which only reads.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE,
    REG_ROUTINE_FLAGS, REG_SZ, RRF_NOEXPAND, RRF_RT_REG_DWORD, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    RegCloseKey, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows::core::HSTRING;

use crate::platform::wide::until_null;

/// Text of either kind, handed over as it is stored: a value that holds
/// `%NAME%` parts keeps them.
const TEXT: REG_ROUTINE_FLAGS =
    REG_ROUTINE_FLAGS(RRF_RT_REG_SZ.0 | RRF_RT_REG_EXPAND_SZ.0 | RRF_NOEXPAND.0);

/// How often a value is read again when it grew between asking for its
/// size and reading it.
const READ_ATTEMPTS: u32 = 3;

/// The text in a value of the signed-in user. `None` when the key or the
/// value is not there; an error holds the Windows error code.
pub fn read_text(key: &str, name: &str) -> Result<Option<String>, u32> {
    read_text_in(HKEY_CURRENT_USER, key, name)
}

/// The text in a value that holds for every user of this PC, such as
/// where a program was installed. `None` when it is not there or cannot
/// be read.
pub fn read_machine_text(key: &str, name: &str) -> Option<String> {
    read_text_in(HKEY_LOCAL_MACHINE, key, name).ok().flatten()
}

/// The text in a value of the registered classes: the programs behind
/// file types and automation names, the user's own before those of the
/// PC. `None` when it is not there or cannot be read.
pub fn read_class_text(key: &str, name: &str) -> Option<String> {
    read_text_in(HKEY_CLASSES_ROOT, key, name).ok().flatten()
}

/// The number in a value of the signed-in user. `None` when it is not
/// there, is not a number or cannot be read.
pub fn read_number(key: &str, name: &str) -> Option<u32> {
    read_number_in(HKEY_CURRENT_USER, key, name)
}

/// Stores text in a value of the signed-in user, replacing what the value
/// held. The key has to exist.
pub fn write_text(key: &str, name: &str, text: &str) -> Result<(), u32> {
    write_text_in(HKEY_CURRENT_USER, key, name, text)
}

/// Removes one value of the signed-in user. A value or a key that is not
/// there is fine: then there is nothing to remove.
pub fn remove_value(key: &str, name: &str) -> Result<(), u32> {
    remove_value_in(HKEY_CURRENT_USER, key, name)
}

/// The same below any open key: the text in the value `name` of `key`.
pub(super) fn read_text_in(root: HKEY, key: &str, name: &str) -> Result<Option<String>, u32> {
    let key = HSTRING::from(key);
    let name = HSTRING::from(name);
    for _ in 0..READ_ATTEMPTS {
        let mut bytes = 0_u32;
        // SAFETY: both names are null-terminated strings that outlive the
        // call. Without a buffer the call only writes the size it needs.
        let sized = unsafe { RegGetValueW(root, &key, &name, TEXT, None, None, Some(&mut bytes)) };
        if sized == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if sized != ERROR_SUCCESS {
            return Err(sized.0);
        }
        let mut text = vec![0_u16; (bytes as usize).div_ceil(size_of::<u16>())];
        let mut bytes = size_of_val(text.as_slice()) as u32;
        // SAFETY: as above, and the buffer is valid for writes of the
        // `bytes` bytes that the call is told it may use.
        let read = unsafe {
            RegGetValueW(
                root,
                &key,
                &name,
                TEXT,
                None,
                Some(text.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        };
        if read == ERROR_SUCCESS {
            return Ok(Some(until_null(&text)));
        }
        if read == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if read != ERROR_MORE_DATA {
            return Err(read.0);
        }
    }
    Err(ERROR_MORE_DATA.0)
}

fn read_number_in(root: HKEY, key: &str, name: &str) -> Option<u32> {
    let key = HSTRING::from(key);
    let name = HSTRING::from(name);
    let mut number = 0_u32;
    let mut bytes = size_of::<u32>() as u32;
    // SAFETY: both names are null-terminated strings that outlive the
    // call, and `number` is valid for a write of the `bytes` bytes that a
    // value of the one type asked for takes.
    let read = unsafe {
        RegGetValueW(
            root,
            &key,
            &name,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut number).cast()),
            Some(&mut bytes),
        )
    };
    (read == ERROR_SUCCESS).then_some(number)
}

pub(super) fn write_text_in(root: HKEY, key: &str, name: &str, text: &str) -> Result<(), u32> {
    let key = OpenKey::for_writing(root, key)?;
    let name = HSTRING::from(name);
    // Stored with its closing null, as Windows expects of text.
    let stored: Vec<u8> = text
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    // SAFETY: the key is open for writing until `key` is dropped, the name
    // is a null-terminated string and both outlive the call.
    let written = unsafe { RegSetValueExW(key.0, &name, 0, REG_SZ, Some(&stored)) };
    if written == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(written.0)
    }
}

pub(super) fn remove_value_in(root: HKEY, key: &str, name: &str) -> Result<(), u32> {
    let key = match OpenKey::for_writing(root, key) {
        Ok(key) => key,
        Err(code) if code == ERROR_FILE_NOT_FOUND.0 => return Ok(()),
        Err(code) => return Err(code),
    };
    let name = HSTRING::from(name);
    // SAFETY: the key is open for writing until `key` is dropped, and the
    // name is a null-terminated string that outlives the call.
    let removed = unsafe { RegDeleteValueW(key.0, &name) };
    if removed == ERROR_SUCCESS || removed == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(removed.0)
    }
}

/// A key that is open for changing its values, closed again on drop.
struct OpenKey(HKEY);

impl OpenKey {
    /// Opens a key that exists. The only right asked for is the one to set
    /// and delete values: not to create or delete keys.
    fn for_writing(root: HKEY, key: &str) -> Result<Self, u32> {
        let key = HSTRING::from(key);
        let mut opened = HKEY::default();
        // SAFETY: the name is a null-terminated string that outlives the
        // call, and `opened` is valid for the write.
        let result = unsafe { RegOpenKeyExW(root, &key, 0, KEY_SET_VALUE, &mut opened) };
        if result == ERROR_SUCCESS {
            Ok(Self(opened))
        } else {
            Err(result.0)
        }
    }
}

impl Drop for OpenKey {
    fn drop(&mut self) {
        // SAFETY: the handle came from RegOpenKeyExW and is closed only
        // here.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

#[cfg(test)]
pub(super) mod tests;
