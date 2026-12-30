//! The apps inside packages, found by the family name of the package.
//!
//! A packaged app is known to the shell by the family name of its
//! package, `!`, and the id of the app inside the package. Who only knows
//! the family asks here which apps there are. Documented calls that only
//! read what is installed for the current user.

use std::ptr;

use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows::Win32::Storage::Packaging::Appx::{
    _PACKAGE_INFO_REFERENCE, ClosePackageInfo, GetPackageApplicationIds,
    GetPackagesByPackageFamily, OpenPackageInfoByFullName,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// Most packages of one family that are looked at. A family has one
/// package per version that is installed, and that is nearly always one.
const PACKAGES_MAX: u32 = 8;
/// Most apps of one package that are looked at.
const APPS_MAX: u32 = 16;
/// Longest answer, in characters or bytes, that is accepted from the
/// calls that list packages and apps. Far more than any real answer.
const ANSWER_MAX: u32 = 64 * 1024;

/// The app user model ids of the apps in the packages of a family that
/// are installed for the current user. Empty when there are none, or on
/// any error.
pub fn app_ids(family: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for package in packages_of(family) {
        ids.extend(apps_of(&package));
    }
    ids
}

/// The full names of the packages of a family, as wide strings that end
/// with a zero.
fn packages_of(family: &str) -> Vec<Vec<u16>> {
    let family = HSTRING::from(family);
    let (mut count, mut length) = (0_u32, 0_u32);
    // SAFETY: with no buffers and zero lengths the call only reports how
    // many packages there are and how much room their names take.
    let sized = unsafe {
        GetPackagesByPackageFamily(&family, &mut count, None, &mut length, PWSTR::null())
    };
    let fits = (1..=PACKAGES_MAX).contains(&count) && (1..=ANSWER_MAX).contains(&length);
    if sized != ERROR_INSUFFICIENT_BUFFER || !fits {
        return Vec::new();
    }
    let mut names = vec![PWSTR::null(); count as usize];
    let mut text = vec![0_u16; length as usize];
    // SAFETY: `names` has room for `count` pointers and `text` for
    // `length` characters, which are the sizes passed along.
    let filled = unsafe {
        GetPackagesByPackageFamily(
            &family,
            &mut count,
            Some(names.as_mut_ptr()),
            &mut length,
            PWSTR(text.as_mut_ptr()),
        )
    };
    if filled != ERROR_SUCCESS {
        return Vec::new();
    }
    let with_zero = |name: &PWSTR| -> Vec<u16> {
        // SAFETY: the name points into `text`, which is alive and holds a
        // string that ends with a zero for every name that was written.
        let characters = unsafe { name.as_wide() };
        characters.iter().copied().chain([0]).collect()
    };
    names
        .iter()
        .take(count as usize)
        .filter(|name| !name.is_null())
        .map(with_zero)
        .collect()
}

/// The ids of the apps in one package. `package` ends with a zero.
fn apps_of(package: &[u16]) -> Vec<String> {
    let mut reference: *mut _PACKAGE_INFO_REFERENCE = ptr::null_mut();
    // SAFETY: `package` ends with a zero and outlives the call, and
    // `reference` is valid for the write.
    let opened = unsafe { OpenPackageInfoByFullName(PCWSTR(package.as_ptr()), 0, &mut reference) };
    if opened != ERROR_SUCCESS || reference.is_null() {
        return Vec::new();
    }
    let ids = app_ids_in(reference);
    // SAFETY: the reference was opened above and is not used after this.
    let _ = unsafe { ClosePackageInfo(reference) };
    ids
}

fn app_ids_in(reference: *const _PACKAGE_INFO_REFERENCE) -> Vec<String> {
    let (mut bytes, mut count) = (0_u32, 0_u32);
    // SAFETY: the reference is open. With no buffer the call only reports
    // the room the answer takes.
    let sized = unsafe { GetPackageApplicationIds(reference, &mut bytes, None, Some(&mut count)) };
    if sized != ERROR_INSUFFICIENT_BUFFER || !(1..=ANSWER_MAX).contains(&bytes) {
        return Vec::new();
    }
    // The answer starts with one pointer per app, so the buffer has to be
    // aligned as pointers are.
    let mut buffer = vec![0_usize; (bytes as usize).div_ceil(size_of::<usize>())];
    // SAFETY: the buffer holds at least `bytes` bytes, the size passed.
    let filled = unsafe {
        GetPackageApplicationIds(
            reference,
            &mut bytes,
            Some(buffer.as_mut_ptr().cast::<u8>()),
            Some(&mut count),
        )
    };
    if filled != ERROR_SUCCESS {
        return Vec::new();
    }
    let listed = (count.min(APPS_MAX) as usize).min(buffer.len());
    ids_in(&buffer, listed)
}

/// Reads the answer of `GetPackageApplicationIds`: `listed` addresses,
/// each of a string that lies further on in the same buffer and ends with
/// a zero. Nothing outside the buffer is ever read, whatever the
/// addresses say.
fn ids_in(buffer: &[usize], listed: usize) -> Vec<String> {
    let base = buffer.as_ptr() as usize;
    let units: Vec<u16> = buffer
        .iter()
        .flat_map(|word| word.to_ne_bytes())
        .collect::<Vec<u8>>()
        .chunks_exact(size_of::<u16>())
        .map(|pair| u16::from_ne_bytes([pair[0], pair[1]]))
        .collect();
    let text_at = |address: &usize| {
        let offset = address.checked_sub(base)?;
        let text = units.get(offset / size_of::<u16>()..)?;
        let end = text.iter().position(|unit| *unit == 0)?;
        String::from_utf16(&text[..end]).ok()
    };
    buffer.iter().take(listed).filter_map(text_at).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_that_is_not_installed_has_no_apps() {
        assert!(app_ids("Notch.UnitTest.NoSuchFamily_8wekyb3d8bbwe").is_empty());
        assert!(app_ids("").is_empty());
        assert!(app_ids("not a family name").is_empty());
    }

    /// An answer as Windows writes it: the addresses, then the strings.
    fn answer(ids: &[&str]) -> Vec<usize> {
        let word = size_of::<usize>();
        let mut text: Vec<u16> = Vec::new();
        let mut offsets = Vec::new();
        for id in ids {
            offsets.push(ids.len() * word + text.len() * size_of::<u16>());
            text.extend(id.encode_utf16().chain([0]));
        }
        let bytes: Vec<u8> = text.iter().flat_map(|unit| unit.to_ne_bytes()).collect();
        let mut buffer = vec![0_usize; ids.len() + bytes.len().div_ceil(word)];
        for (index, chunk) in bytes.chunks(word).enumerate() {
            let mut whole = [0_u8; size_of::<usize>()];
            whole[..chunk.len()].copy_from_slice(chunk);
            buffer[ids.len() + index] = usize::from_ne_bytes(whole);
        }
        let base = buffer.as_ptr() as usize;
        for (slot, offset) in offsets.iter().enumerate() {
            buffer[slot] = base + offset;
        }
        buffer
    }

    #[test]
    fn the_ids_are_read_from_the_answer() {
        let ids = ["Maker.App_abc123!App", "Maker.App_abc123!Other", "\u{e9}!x"];
        let buffer = answer(&ids);
        assert_eq!(ids_in(&buffer, 3), ids);
        assert_eq!(ids_in(&buffer, 2), ids[..2]);
        assert!(ids_in(&buffer, 0).is_empty());
    }

    #[test]
    fn addresses_outside_the_answer_are_left_out() {
        let mut buffer = answer(&["Maker.App_abc123!App", "Maker.App_abc123!Other"]);
        let base = buffer.as_ptr() as usize;
        // Nothing, before the buffer, and past its end.
        for wrong in [0, base - 64, base + buffer.len() * size_of::<usize>()] {
            buffer[0] = wrong;
            assert_eq!(ids_in(&buffer, 2), ["Maker.App_abc123!Other"]);
        }
        assert!(ids_in(&[], 4).is_empty());
    }

    #[test]
    fn a_string_that_never_ends_is_left_out() {
        // No zero anywhere after the address.
        let mut buffer = vec![usize::MAX; 4];
        buffer[0] = buffer.as_ptr() as usize + size_of::<usize>();
        assert!(ids_in(&buffer, 1).is_empty());
    }

    /// Tolerant about what this PC has installed: it only reports how
    /// many apps it found. The calculator comes as a package with most
    /// versions of Windows.
    #[test]
    fn the_apps_of_a_family_carry_the_family_in_their_id() {
        let family = "Microsoft.WindowsCalculator_8wekyb3d8bbwe";
        let ids = app_ids(family);
        println!(
            "app packages: apps in the calculator package: {}",
            ids.len()
        );
        for id in &ids {
            let (in_family, app) = id.split_once('!').unwrap();
            assert_eq!(in_family, family);
            assert!(!app.is_empty());
        }
    }
}
