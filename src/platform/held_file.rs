//! A new file that nobody else can change, move or remove for as long as it
//! is held: what was checked in it is what is there. It gets its final name
//! while it is held, by its handle and not by its path, and it is gone when
//! it is let go of without one.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows::Win32::Foundation::{BOOLEAN, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    DELETE, FILE_DISPOSITION_INFO, FILE_INFO_BY_HANDLE_CLASS, FILE_RENAME_INFO, FILE_SHARE_READ,
    FileDispositionInfo, FileRenameInfo, SetFileInformationByHandle,
};

use super::files::long_form;

#[derive(Debug)]
pub struct HeldFile {
    file: File,
    /// It has its final name and stays.
    stays: bool,
}

impl HeldFile {
    /// Makes the file. Fails with `AlreadyExists` when the name is taken.
    pub fn create(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .access_mode(GENERIC_READ.0 | GENERIC_WRITE.0 | DELETE.0)
            .share_mode(FILE_SHARE_READ.0)
            .open(path)?;
        Ok(Self { file, stays: false })
    }

    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file.write_all(bytes)
    }

    /// Has Windows put everything on the disk, and goes back to the start
    /// to read it from there.
    pub fn read_back(&mut self) -> io::Result<&mut impl Read> {
        self.file.sync_all()?;
        self.file.seek(SeekFrom::Start(0))?;
        Ok(&mut self.file)
    }

    /// Gives the file its final name, on the same disk, and lets go of it.
    /// Another file is never replaced. When it fails the file is gone.
    pub fn settle(mut self, to: &Path) -> io::Result<()> {
        let name: Vec<u16> = long_form(to)?.as_os_str().encode_wide().collect();
        let bytes = size_of::<FILE_RENAME_INFO>() + size_of_val(&name[..]);
        // In whole words, so that the structure in it is aligned.
        let mut buffer = vec![0_u64; bytes.div_ceil(size_of::<u64>())];
        let info = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        // SAFETY: the buffer is large enough for the structure and the
        // name behind it, aligned for both, and filled with zeros, which
        // is a valid structure: replace nothing, and no root folder.
        unsafe {
            (*info).FileNameLength = size_of_val(&name[..]) as u32;
            let place = (&raw mut (*info).FileName).cast::<u16>();
            place.copy_from_nonoverlapping(name.as_ptr(), name.len());
        }
        self.set(FileRenameInfo, info.cast_const().cast(), bytes)?;
        self.stays = true;
        Ok(())
    }

    fn set(
        &self,
        what: FILE_INFO_BY_HANDLE_CLASS,
        info: *const core::ffi::c_void,
        bytes: usize,
    ) -> io::Result<()> {
        let file = HANDLE(self.file.as_raw_handle());
        // SAFETY: the file is open with the right to delete it, which
        // covers a new name as well, and the caller passes the structure
        // that belongs to `what`, with its size.
        unsafe { SetFileInformationByHandle(file, what, info, bytes as u32) }
            .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xFFFF))
    }
}

impl Drop for HeldFile {
    fn drop(&mut self) {
        if self.stays {
            return;
        }
        let gone = FILE_DISPOSITION_INFO {
            DeleteFile: BOOLEAN(1),
        };
        // By its handle, so it is this file whatever the path leads to by
        // now. When Windows refuses, an unfinished file stays behind.
        let size = size_of::<FILE_DISPOSITION_INFO>();
        let _ = self.set(FileDispositionInfo, (&raw const gone).cast(), size);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::platform::scratch::Scratch;

    #[test]
    fn a_file_keeps_what_was_written_and_gets_its_name() {
        let folder = Scratch::new("held");
        let (new, last) = (folder.path().join("a.new"), folder.path().join("b.exe"));
        let mut held = HeldFile::create(&new).unwrap();
        held.write(b"one ").unwrap();
        held.write(b"two").unwrap();
        let mut text = String::new();
        held.read_back().unwrap().read_to_string(&mut text).unwrap();
        assert_eq!(text, "one two");
        held.settle(&last).unwrap();
        assert!(!new.exists());
        assert_eq!(fs::read(&last).unwrap(), b"one two");
    }

    #[test]
    fn nobody_else_can_change_move_or_remove_it() {
        let folder = Scratch::new("held-alone");
        let new = folder.path().join("a.new");
        let mut held = HeldFile::create(&new).unwrap();
        held.write(b"checked").unwrap();
        assert!(fs::write(&new, b"other").is_err());
        assert!(OpenOptions::new().append(true).open(&new).is_err());
        assert!(fs::remove_file(&new).is_err());
        assert!(fs::rename(&new, folder.path().join("moved")).is_err());
        held.settle(&folder.path().join("b")).unwrap();
        assert_eq!(fs::read(folder.path().join("b")).unwrap(), b"checked");
    }

    #[test]
    fn a_file_that_is_let_go_of_is_gone() {
        let folder = Scratch::new("held-dropped");
        let new = folder.path().join("a.new");
        let mut held = HeldFile::create(&new).unwrap();
        held.write(b"half").unwrap();
        drop(held);
        assert!(!new.exists());
    }

    #[test]
    fn a_taken_name_is_left_alone() {
        let folder = Scratch::new("held-taken");
        let (new, taken) = (folder.path().join("a.new"), folder.path().join("taken"));
        fs::write(&taken, b"precious").unwrap();
        let error = HeldFile::create(&taken).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        let held = HeldFile::create(&new).unwrap();
        assert!(held.settle(&taken).is_err());
        assert_eq!(fs::read(&taken).unwrap(), b"precious");
        assert!(!new.exists());
    }
}
