//! Keys in the registry of the signed-in user: looking at what one holds,
//! making one, and removing one that is empty.
//!
//! Like [`super::registry_value`], which writes the values, every function
//! here works under `HKEY_CURRENT_USER`. A key is made one level at a
//! time, below a key that exists, so nothing is made on the way to it
//! without the caller knowing. A key is removed only while it holds no
//! value and no key: what another program put into it is never taken
//! along.

use windows::Win32::Foundation::{
    ERROR_BAD_PATHNAME, ERROR_DIR_NOT_EMPTY, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS,
    ERROR_SUCCESS, WIN32_ERROR,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_CREATE_SUB_KEY, KEY_QUERY_VALUE, KEY_READ, REG_CREATED_NEW_KEY,
    REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS, REG_SZ, RegCloseKey, RegCreateKeyExW,
    RegDeleteKeyW, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW, RegQueryInfoKeyW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

use super::registry_value;

/// A key name is at most 255 characters; one more for the end mark.
const KEY_NAME_UNITS: usize = 256;
/// A value name is at most 16,383 characters; one more for the end mark.
const VALUE_NAME_UNITS: usize = 16_384;

/// What a key holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contents {
    /// Every value by its name, the unnamed one under an empty name, with
    /// its text when text is what it holds.
    pub values: Vec<(String, Option<String>)>,
    /// The names of the keys directly below.
    pub subkeys: Vec<String>,
}

/// What the key holds, or nothing when there is no such key. An error
/// holds the Windows error code.
pub fn look(key: &str) -> Result<Option<Contents>, u32> {
    look_in(HKEY_CURRENT_USER, key)
}

/// Makes the key below its parent, which has to exist. Says whether the
/// key is new: `false` when it was there already, and is left as it was.
pub fn create(key: &str) -> Result<bool, u32> {
    create_in(HKEY_CURRENT_USER, key)
}

/// Removes a key that holds nothing. One that holds a value or a key is
/// refused, and one that is not there is fine.
pub fn remove_empty(key: &str) -> Result<(), u32> {
    remove_empty_in(HKEY_CURRENT_USER, key)
}

fn look_in(root: HKEY, key: &str) -> Result<Option<Contents>, u32> {
    let opened = match Opened::open(root, key, KEY_READ) {
        Ok(opened) => opened,
        Err(code) if code == ERROR_FILE_NOT_FOUND.0 => return Ok(None),
        Err(code) => return Err(code),
    };
    let mut values = Vec::new();
    for (name, kind) in opened.value_names()? {
        let is_text = kind == REG_SZ.0 || kind == REG_EXPAND_SZ.0;
        let text = if is_text {
            registry_value::read_text_in(opened.0, "", &name)?
        } else {
            None
        };
        values.push((name, text));
    }
    Ok(Some(Contents {
        values,
        subkeys: opened.subkey_names()?,
    }))
}

fn create_in(root: HKEY, key: &str) -> Result<bool, u32> {
    let (parent, name) = key.rsplit_once('\\').unwrap_or(("", key));
    if name.is_empty() {
        return Err(ERROR_BAD_PATHNAME.0);
    }
    // Opened and not created: a parent that is missing stays missing.
    let parent = Opened::open(root, parent, KEY_CREATE_SUB_KEY)?;
    let name = HSTRING::from(name);
    let mut made = HKEY::default();
    let mut disposition = REG_CREATED_NEW_KEY;
    // SAFETY: the parent is open until `parent` is dropped, the name is a
    // null-terminated string that outlives the call, and both outputs are
    // valid for the write.
    let result = unsafe {
        RegCreateKeyExW(
            parent.0,
            &name,
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_QUERY_VALUE,
            None,
            &mut made,
            Some(&mut disposition),
        )
    };
    check(result)?;
    drop(Opened(made));
    Ok(disposition == REG_CREATED_NEW_KEY)
}

fn remove_empty_in(root: HKEY, key: &str) -> Result<(), u32> {
    let opened = match Opened::open(root, key, KEY_QUERY_VALUE) {
        Ok(opened) => opened,
        Err(code) if code == ERROR_FILE_NOT_FOUND.0 => return Ok(()),
        Err(code) => return Err(code),
    };
    let (subkeys, values) = opened.counts()?;
    drop(opened);
    if subkeys > 0 || values > 0 {
        return Err(ERROR_DIR_NOT_EMPTY.0);
    }
    let key = HSTRING::from(key);
    // SAFETY: the name is a null-terminated string that outlives the call.
    // Windows itself refuses a key that still has keys below it.
    let removed = unsafe { RegDeleteKeyW(root, &key) };
    if removed == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    check(removed)
}

fn check(result: WIN32_ERROR) -> Result<(), u32> {
    if result == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(result.0)
    }
}

/// An open key, closed again on drop.
struct Opened(HKEY);

impl Opened {
    /// Opens a key that exists, with these rights and no others. An empty
    /// path is the root itself.
    fn open(root: HKEY, key: &str, rights: REG_SAM_FLAGS) -> Result<Self, u32> {
        let key = HSTRING::from(key);
        let mut opened = HKEY::default();
        // SAFETY: the name is a null-terminated string that outlives the
        // call, and `opened` is valid for the write.
        check(unsafe { RegOpenKeyExW(root, &key, 0, rights, &mut opened) })?;
        Ok(Self(opened))
    }

    /// How many keys and how many values this key holds.
    fn counts(&self) -> Result<(u32, u32), u32> {
        let (mut subkeys, mut values) = (0_u32, 0_u32);
        // SAFETY: the key is open, the two counters are valid for the
        // write, and every other output may be absent.
        let result = unsafe {
            RegQueryInfoKeyW(
                self.0,
                PWSTR::null(),
                None,
                None,
                Some(&mut subkeys),
                None,
                None,
                Some(&mut values),
                None,
                None,
                None,
                None,
            )
        };
        check(result)?;
        Ok((subkeys, values))
    }

    /// The name and the type of every value.
    fn value_names(&self) -> Result<Vec<(String, u32)>, u32> {
        let mut name = vec![0_u16; VALUE_NAME_UNITS];
        let mut found = Vec::new();
        for index in 0.. {
            let mut length = name.len() as u32;
            let mut kind = 0_u32;
            // SAFETY: the key is open, `name` holds `length` units, `kind`
            // is valid for the write, and without a buffer for it the
            // content of the value is not read.
            let result = unsafe {
                RegEnumValueW(
                    self.0,
                    index,
                    PWSTR(name.as_mut_ptr()),
                    &mut length,
                    None,
                    Some(&mut kind),
                    None,
                    None,
                )
            };
            if result == ERROR_NO_MORE_ITEMS {
                break;
            }
            check(result)?;
            found.push((text_of(&name, length), kind));
        }
        Ok(found)
    }

    /// The names of the keys directly below this one.
    fn subkey_names(&self) -> Result<Vec<String>, u32> {
        let mut name = [0_u16; KEY_NAME_UNITS];
        let mut found = Vec::new();
        for index in 0.. {
            let mut length = name.len() as u32;
            // SAFETY: the key is open, `name` holds `length` units, and
            // the outputs that are not asked for may be absent.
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
            check(result)?;
            found.push(text_of(&name, length));
        }
        Ok(found)
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: the handle came from RegOpenKeyExW or RegCreateKeyExW
        // and is closed only here.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn text_of(units: &[u16], length: u32) -> String {
    String::from_utf16_lossy(units.get(..length as usize).unwrap_or(units))
}

#[cfg(test)]
mod tests;
