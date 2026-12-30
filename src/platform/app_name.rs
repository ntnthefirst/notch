//! What Windows calls a program that is known by the name of its file: the
//! description in the file that is registered under that name.

use std::ffi::c_void;

use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::registry_value::{read_machine_text, read_text};

const APP_PATHS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";

/// The name of the program whose file is `stem` and `.exe`, when it was
/// registered and says what it is. Only reads.
pub fn of(stem: &str) -> Option<String> {
    if stem.contains(['\\', '/']) {
        return None;
    }
    let key = format!(r"{APP_PATHS}\{stem}.exe");
    let own = read_text(&key, "").ok().flatten();
    let path = own.or_else(|| read_machine_text(&key, ""))?;
    description(path.trim_matches('"'))
}

/// The description in the version resource of the file at `path`.
fn description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: the path is a null-terminated string that outlives the call.
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return None;
    }
    let mut block = vec![0_u8; size as usize];
    // SAFETY: the buffer is as large as the size handed over.
    unsafe { GetFileVersionInfoW(&path, 0, size, block.as_mut_ptr().cast()) }.ok()?;
    let languages = value(&block, w!(r"\VarFileInfo\Translation"), 1)?;
    let [a, b, c, d, ..] = *languages else {
        return None;
    };
    let language = u16::from_le_bytes([a, b]);
    let page = u16::from_le_bytes([c, d]);
    let name = HSTRING::from(format!(
        r"\StringFileInfo\{language:04x}{page:04x}\FileDescription"
    ));
    let text = value(&block, PCWSTR(name.as_ptr()), 2)?;
    let units: Vec<u16> = text
        .chunks_exact(2)
        .map(|two| u16::from_le_bytes([two[0], two[1]]))
        .take_while(|&unit| unit != 0)
        .collect();
    let said = String::from_utf16(&units).ok()?.trim().to_owned();
    (!said.is_empty()).then_some(said)
}

/// One value of a version resource, `unit` bytes to each of the length
/// that Windows reports.
fn value(block: &[u8], name: PCWSTR, unit: usize) -> Option<&[u8]> {
    let mut start: *mut c_void = std::ptr::null_mut();
    let mut length = 0_u32;
    // SAFETY: `block` was filled by GetFileVersionInfoW, the name is
    // null-terminated, and both results are written to locals.
    let found = unsafe { VerQueryValueW(block.as_ptr().cast(), name, &mut start, &mut length) };
    if !found.as_bool() || start.is_null() {
        return None;
    }
    let offset = (start as usize).checked_sub(block.as_ptr() as usize)?;
    // The translation table reports bytes, text reports characters.
    let bytes = if unit == 1 { length } else { length * 2 } as usize;
    block.get(offset..(offset + bytes).min(block.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_of_windows_says_what_it_is() {
        let windows = std::env::var("SystemRoot").unwrap();
        let said = description(&format!(r"{windows}\System32\cmd.exe"));
        assert!(said.is_some_and(|name| !name.is_empty()));
        assert_eq!(
            description(&format!(r"{windows}\no-such-program.exe")),
            None
        );
    }

    #[test]
    fn a_path_is_not_a_program_name() {
        assert_eq!(of(r"..\code"), None);
    }
}
