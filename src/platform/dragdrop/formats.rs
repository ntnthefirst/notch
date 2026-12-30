//! The two formats the panel exchanges, files and plain text, as the
//! bytes that travel in a global memory block.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HGLOBAL;
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{CF_HDROP, CF_UNICODETEXT, CLIPBOARD_FORMAT};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

use crate::theme::shelf::{DROP_MAX_FILES, DROP_MAX_TEXT_UNITS};

/// A list of files, as Explorer passes it around.
pub(super) const FILES: CLIPBOARD_FORMAT = CF_HDROP;
/// Text as null-terminated UTF-16.
pub(super) const TEXT: CLIPBOARD_FORMAT = CF_UNICODETEXT;

/// Bytes of the header in front of a list of files: the offset of the
/// list, a point, and two flags, four bytes each.
const LIST_HEADER_BYTES: u32 = 20;
/// Passed as the index, this asks for the number of files instead.
const COUNT_FILES: u32 = u32::MAX;

/// How to ask a data object for `format` in a global memory block.
pub(super) const fn in_memory(format: CLIPBOARD_FORMAT) -> FORMATETC {
    FORMATETC {
        cfFormat: format.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        // All of the content, not one page of it.
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

/// The bytes of a list of files: the header, then every path as
/// null-terminated UTF-16, then one more null. Gives nothing when no
/// path can be listed.
pub(super) fn file_list(paths: &[PathBuf]) -> Option<Vec<u8>> {
    let mut list = Vec::new();
    // The offset of the paths, the point of the drop (unused), whether
    // that point is outside the client area (no), and whether the paths
    // are wide (yes).
    for field in [LIST_HEADER_BYTES, 0, 0, 0, 1] {
        list.extend_from_slice(&field.to_le_bytes());
    }
    let mut listed = 0;
    for path in paths.iter().filter(|path| can_be_listed(path)) {
        let units = path.as_os_str().encode_wide().chain([0]);
        list.extend(units.flat_map(u16::to_le_bytes));
        listed += 1;
    }
    list.extend_from_slice(&0_u16.to_le_bytes());
    (listed > 0).then_some(list)
}

/// A null inside a path would cut it short for the receiver, and an
/// empty path would end the list. A path that is not whole would be read
/// from wherever the receiver happens to run.
fn can_be_listed(path: &Path) -> bool {
    path.is_absolute() && !path.as_os_str().encode_wide().any(|unit| unit == 0)
}

/// The paths in a list of files. Gives nothing for a list that is empty,
/// longer than the app takes in one go, or holds anything but whole
/// paths.
///
/// # Safety
///
/// `list` must be a live global memory block that holds a list of files,
/// as a data object hands out for [`FILES`].
pub(super) unsafe fn files_in(list: HGLOBAL) -> Option<Vec<PathBuf>> {
    let list = HDROP(list.0);
    // SAFETY: the caller promises a live list of files. Without a buffer
    // the call only counts.
    let count = unsafe { DragQueryFileW(list, COUNT_FILES, None) } as usize;
    if count == 0 || count > DROP_MAX_FILES {
        return None;
    }
    let mut paths = Vec::with_capacity(count);
    for index in 0..count as u32 {
        // SAFETY: as above; without a buffer the call gives the length
        // of this path, not counting its null.
        let length = unsafe { DragQueryFileW(list, index, None) } as usize;
        let mut buffer = vec![0_u16; length + 1];
        // SAFETY: as above; the buffer is writable for the length that
        // goes along with it.
        let copied = unsafe { DragQueryFileW(list, index, Some(&mut buffer)) } as usize;
        let path = PathBuf::from(OsString::from_wide(&buffer[..copied.min(length)]));
        if !path.is_absolute() {
            return None;
        }
        paths.push(path);
    }
    Some(paths)
}

/// The text in a block of null-terminated UTF-16. Gives nothing for text
/// that is empty or longer than a note may be; text that is not valid
/// UTF-16 is repaired, not refused.
pub(super) fn text_in(bytes: &[u8]) -> Option<String> {
    let units = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0);
    // One unit more than allowed is enough to know it is too long.
    let units: Vec<u16> = units.take(DROP_MAX_TEXT_UNITS + 1).collect();
    if units.is_empty() || units.len() > DROP_MAX_TEXT_UNITS {
        return None;
    }
    Some(String::from_utf16_lossy(&units))
}

/// The bytes of a text as null-terminated UTF-16.
#[cfg(test)]
pub(super) fn text_bytes(text: &str) -> Vec<u8> {
    let units = text.encode_utf16().chain([0]);
    units.flat_map(u16::to_le_bytes).collect()
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Shell::DROPFILES;

    use super::super::memory::Global;
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    /// Reads a list back the way a receiving program does.
    fn read_back(list: &[u8]) -> Option<Vec<PathBuf>> {
        let medium =
            super::super::memory::Medium::new(Global::holding(list).unwrap().into_medium());
        // SAFETY: the medium holds the list built by the test and lives
        // until the end of this function.
        unsafe { files_in(medium.global().unwrap()) }
    }

    #[test]
    fn the_header_is_the_one_windows_defines() {
        assert_eq!(size_of::<DROPFILES>(), LIST_HEADER_BYTES as usize);
        let list = file_list(&paths(&["C:\\a"])).unwrap();
        let field = |index: usize| {
            let bytes = &list[index * 4..index * 4 + 4];
            u32::from_le_bytes(bytes.try_into().unwrap())
        };
        // pFiles, pt.x, pt.y, fNC, fWide.
        assert_eq!(
            [field(0), field(1), field(2), field(3), field(4)],
            [20, 0, 0, 0, 1]
        );
        // "C:\a", its null, and the null that ends the list.
        assert_eq!(list.len(), 20 + 5 * 2 + 2);
        assert_eq!(
            &list[20..],
            [b'C', 0, b':', 0, b'\\', 0, b'a', 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn a_list_reads_back_as_the_same_paths() {
        let files = paths(&[
            "C:\\Users\\someone\\Pictures\\caf\u{e9} \u{65e5}\u{672c}.png",
            "D:\\a b\\c.pdf",
            "\\\\server\\share\\folder",
        ]);
        let list = file_list(&files).unwrap();
        assert_eq!(read_back(&list), Some(files));
    }

    #[test]
    fn paths_that_cannot_be_listed_are_left_out() {
        let with_null = PathBuf::from(OsString::from_wide(&[
            u16::from(b'C'),
            u16::from(b':'),
            u16::from(b'\\'),
            0,
            u16::from(b'x'),
        ]));
        let files = vec![PathBuf::from("relative.txt"), with_null, PathBuf::new()];
        assert_eq!(file_list(&files), None);
        assert_eq!(file_list(&[]), None);

        let mut some = files;
        some.push(PathBuf::from("C:\\kept.txt"));
        let list = file_list(&some).unwrap();
        assert_eq!(read_back(&list), Some(paths(&["C:\\kept.txt"])));
    }

    #[test]
    fn a_list_without_whole_paths_is_not_read() {
        // An empty list: the header and the closing null only.
        let mut empty = file_list(&paths(&["C:\\a"])).unwrap();
        empty.truncate(20);
        empty.extend([0, 0]);
        assert_eq!(read_back(&empty), None);

        // A list that names a file without saying where it is.
        let mut relative = file_list(&paths(&["C:\\a"])).unwrap();
        relative.truncate(20);
        relative.extend(text_bytes("a.txt"));
        relative.extend([0, 0]);
        assert_eq!(read_back(&relative), None);
    }

    #[test]
    fn a_list_longer_than_one_drop_may_be_is_not_read() {
        let name = |number: usize| PathBuf::from(format!("C:\\{number}"));
        let most: Vec<PathBuf> = (0..DROP_MAX_FILES).map(name).collect();
        assert_eq!(
            read_back(&file_list(&most).unwrap()).map(|read| read.len()),
            Some(DROP_MAX_FILES)
        );
        let too_many: Vec<PathBuf> = (0..=DROP_MAX_FILES).map(name).collect();
        assert_eq!(read_back(&file_list(&too_many).unwrap()), None);
    }

    #[test]
    fn text_ends_at_its_null() {
        assert_eq!(
            text_in(&text_bytes("caf\u{e9} \u{1f600}")).as_deref(),
            Some("caf\u{e9} \u{1f600}")
        );
        let mut padded = text_bytes("note");
        padded.extend(text_bytes("left over in the block"));
        assert_eq!(text_in(&padded).as_deref(), Some("note"));
        // No null at all: the block ends the text. An odd last byte is
        // not half a character.
        assert_eq!(text_in(&[b'a', 0, b'b', 0, b'c']).as_deref(), Some("ab"));
    }

    #[test]
    fn empty_text_is_nothing() {
        assert_eq!(text_in(&[]), None);
        assert_eq!(text_in(&[0, 0]), None);
        assert_eq!(text_in(&text_bytes("")), None);
    }

    #[test]
    fn text_that_is_too_long_is_refused_whole() {
        let longest = "a".repeat(DROP_MAX_TEXT_UNITS);
        assert_eq!(
            text_in(&text_bytes(&longest)).map(|text| text.len()),
            Some(DROP_MAX_TEXT_UNITS)
        );
        let too_long = "a".repeat(DROP_MAX_TEXT_UNITS + 1);
        assert_eq!(text_in(&text_bytes(&too_long)), None);
    }

    #[test]
    fn broken_utf16_is_repaired() {
        // A lone surrogate between two letters.
        let bytes = [b'a', 0, 0x00, 0xD8, b'b', 0, 0, 0];
        assert_eq!(text_in(&bytes).as_deref(), Some("a\u{fffd}b"));
    }
}
