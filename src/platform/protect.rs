//! Keeps secrets sealed on disk. Windows encrypts them with a key that
//! belongs to the signed-in user (the data protection API), so what
//! [`seal`] gives can be saved in a plain file: another user of the PC, or
//! somebody who copies the file to another PC, cannot [`open`] it.
//!
//! A program that runs as the same user can ask Windows to open it too. The
//! extra bytes mixed into every seal keep it from opening by accident, as
//! part of another program's data; they are in the executable and stop
//! nobody who is out to get the secret.
//!
//! Neither call ever shows a window. What comes out of [`open`] is wiped
//! from memory when it is dropped, and so is a [`SecretLink`].

#[cfg(test)]
mod tests;

use std::fmt;
use std::ops::Deref;
use std::sync::atomic::{Ordering, compiler_fence};

use windows::Win32::Foundation::{ERROR_INVALID_DATA, HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::{Error, PCWSTR, Result};

/// Mixed into every seal, so only this app's seals open here.
const ENTROPY: &[u8] = b"notch/calendar/links/1";

/// The longest link that is kept.
pub const MAX_LINK_BYTES: usize = 2_048;

/// Encrypts `plain` for the signed-in user.
pub fn seal(plain: &[u8]) -> Result<Vec<u8>> {
    protect(plain, ENTROPY)
}

/// Decrypts what [`seal`] gave. Fails for anything else, and for a seal
/// of another user or another PC.
pub fn open(sealed: &[u8]) -> Result<Plain> {
    unprotect(sealed, ENTROPY)
}

fn protect(plain: &[u8], entropy: &[u8]) -> Result<Vec<u8>> {
    let input = blob(plain)?;
    let entropy = blob(entropy)?;
    let mut output = Output::default();
    // SAFETY: both blobs point at slices that outlive the call and are only
    // read; `output` is a valid place for the result, which the system
    // allocates and `Output` frees.
    unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output.0,
        )
    }?;
    Ok(output.bytes().to_vec())
}

fn unprotect(sealed: &[u8], entropy: &[u8]) -> Result<Plain> {
    let input = blob(sealed)?;
    let entropy = blob(entropy)?;
    let mut output = Output::default();
    // SAFETY: as in `protect`; no description is asked for.
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output.0,
        )
    }?;
    Ok(Plain(output.bytes().to_vec()))
}

/// A slice as the system wants it handed over.
fn blob(bytes: &[u8]) -> Result<CRYPT_INTEGER_BLOB> {
    let length = u32::try_from(bytes.len()).map_err(|_| Error::from(ERROR_INVALID_DATA))?;
    Ok(CRYPT_INTEGER_BLOB {
        cbData: length,
        // The calls only read through this pointer.
        pbData: bytes.as_ptr().cast_mut(),
    })
}

/// The memory the system hands a result out in. It is wiped and given back
/// when this goes out of scope, also when the call failed halfway.
#[derive(Default)]
struct Output(CRYPT_INTEGER_BLOB);

impl Output {
    fn bytes(&self) -> &[u8] {
        if self.0.pbData.is_null() {
            return &[];
        }
        // SAFETY: the system allocated `cbData` bytes at `pbData`, and they
        // stay there until `drop` frees them.
        unsafe { std::slice::from_raw_parts(self.0.pbData, self.0.cbData as usize) }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if self.0.pbData.is_null() {
            return;
        }
        // SAFETY: as in `bytes`, and nothing else refers to the memory.
        wipe(unsafe { std::slice::from_raw_parts_mut(self.0.pbData, self.0.cbData as usize) });
        // SAFETY: the memory came from the system's local heap, as the
        // calls document, and is freed once. Nothing can be done when
        // freeing fails.
        let _ = unsafe { LocalFree(HLOCAL(self.0.pbData.cast())) };
    }
}

/// Overwrites the items with zeros in a way the compiler may not skip, as
/// it would for memory that is about to be freed.
pub(crate) fn wipe<T: Copy + Default>(items: &mut [T]) {
    for item in items.iter_mut() {
        // SAFETY: `item` is a valid, exclusive reference to one item.
        unsafe { std::ptr::write_volatile(item, T::default()) };
    }
    compiler_fence(Ordering::SeqCst);
}

/// Bytes that were sealed, or are about to be, in the open. They are wiped
/// when this is dropped and never show up in debug output.
#[derive(Clone, PartialEq, Eq)]
pub struct Plain(Vec<u8>);

/// Takes over bytes that are a secret from here on.
impl From<Vec<u8>> for Plain {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl Deref for Plain {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

impl Drop for Plain {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

impl fmt::Debug for Plain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Plain(..)")
    }
}

/// The link of a calendar somebody subscribed to. Whoever has the link can
/// read the calendar, so it is never printed: not by `Debug`, not by
/// `Display`. On disk it only exists sealed.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretLink(String);

impl SecretLink {
    /// A link to fetch a calendar from, or `None` when it is not one the
    /// app will contact: only `https`, with a host, without a user name or
    /// password, in plain characters. `webcal://`, which calendar programs
    /// hand out, is read as `https://`.
    pub fn new(link: &str) -> Option<Self> {
        let link = link.trim();
        let rest = ["https://", "webcals://", "webcal://"]
            .iter()
            .find_map(|scheme| strip_prefix_ignore_case(link, scheme))?;
        let plain = |c: char| c.is_ascii_graphic() && !matches!(c, '\\' | '"' | '<' | '>');
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let fits = "https://".len() + rest.len() <= MAX_LINK_BYTES;
        if !fits || host.is_empty() || host.contains('@') || !rest.chars().all(plain) {
            return None;
        }
        Some(Self(format!("https://{rest}")))
    }

    /// The link itself, for the request that fetches the calendar. Not for
    /// anything a person or a log gets to see.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// The link, encrypted for the signed-in user.
    pub fn seal(&self) -> Result<Vec<u8>> {
        seal(self.0.as_bytes())
    }

    /// The link that [`SecretLink::seal`] encrypted.
    pub fn open(sealed: &[u8]) -> Result<Self> {
        let plain = open(sealed)?;
        std::str::from_utf8(&plain)
            .ok()
            .and_then(Self::new)
            .ok_or_else(|| Error::from(ERROR_INVALID_DATA))
    }
}

impl Drop for SecretLink {
    fn drop(&mut self) {
        // SAFETY: zeros are valid UTF-8, so the string stays a string for
        // the moment it still exists.
        wipe(unsafe { self.0.as_bytes_mut() });
    }
}

impl fmt::Debug for SecretLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretLink(..)")
    }
}

impl fmt::Display for SecretLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("https://...")
    }
}

/// What follows `prefix` in `text`, whatever the case of the prefix.
fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let start = text.get(..prefix.len())?;
    start
        .eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}
