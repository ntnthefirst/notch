//! Replacing a file in one step.
//!
//! The new content goes into a temporary file beside the target, is flushed
//! to disk, and is then renamed over the target. Windows performs that
//! rename as one operation, so nobody ever sees half a file.

use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// How many temporary names are tried before giving up. A name is only
/// taken when an earlier run with the same process id crashed mid-write.
const TEMP_ATTEMPTS: u32 = 16;

/// Tells the temporary files of one process apart.
static SEQUENCE: AtomicU32 = AtomicU32::new(0);

pub(super) fn write(target: &Path, bytes: &[u8]) -> io::Result<()> {
    write_with(target, bytes, || SEQUENCE.fetch_add(1, Ordering::Relaxed))
}

fn write_with(target: &Path, bytes: &[u8], sequence: impl FnMut() -> u32) -> io::Result<()> {
    let (temp, mut file) = create_temp(target, sequence)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    // Windows will not rename a file that is still open for writing.
    drop(file);
    let replaced = written.and_then(|()| fs::rename(&temp, target));
    if replaced.is_err() {
        // The temporary file is our own partial output; the target has not
        // been touched.
        let _ = fs::remove_file(&temp);
    }
    replaced
}

/// Creates a temporary file beside `target` under a name nobody has taken.
/// An existing file is never opened, so it cannot be overwritten.
fn create_temp(target: &Path, mut sequence: impl FnMut() -> u32) -> io::Result<(PathBuf, File)> {
    for _ in 0..TEMP_ATTEMPTS {
        let temp = temp_path(target, sequence());
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => return Ok((temp, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn temp_path(target: &Path, sequence: u32) -> PathBuf {
    let mut name = target
        .file_name()
        .map(OsStr::to_os_string)
        .unwrap_or_default();
    name.push(format!(".tmp-{:x}-{sequence:x}", std::process::id()));
    target.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::testing::TestDir;

    #[test]
    fn the_temporary_file_sits_beside_the_target() {
        let temp = temp_path(Path::new("data/settings.json"), 0x2a);
        let expected = format!("settings.json.tmp-{:x}-2a", std::process::id());
        assert_eq!(temp, Path::new("data").join(expected));
    }

    #[test]
    fn a_taken_temporary_name_is_skipped_and_left_alone() {
        let dir = TestDir::new("atomic-taken");
        let target = dir.path().join("file.json");
        fs::write(temp_path(&target, 7), "someone else's").unwrap();

        let mut numbers = [7, 7, 8].into_iter();
        let (temp, file) = create_temp(&target, || numbers.next().unwrap()).unwrap();
        drop(file);
        assert_eq!(temp, temp_path(&target, 8));
        assert_eq!(fs::read(temp_path(&target, 7)).unwrap(), b"someone else's");
    }

    #[test]
    fn it_gives_up_when_every_name_is_taken() {
        let dir = TestDir::new("atomic-full");
        let target = dir.path().join("file.json");
        fs::write(temp_path(&target, 1), "taken").unwrap();

        let error = write_with(&target, b"new", || 1).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert!(!target.exists());
        assert_eq!(fs::read(temp_path(&target, 1)).unwrap(), b"taken");
    }

    #[test]
    fn a_failed_replace_removes_only_its_own_temporary_file() {
        let dir = TestDir::new("atomic-failed");
        // A folder where the file should be: the rename cannot succeed.
        let target = dir.path().join("file.json");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("inside.txt"), "keep me").unwrap();

        assert!(write_with(&target, b"new", || 3).is_err());
        assert!(!temp_path(&target, 3).exists());
        assert_eq!(fs::read(target.join("inside.txt")).unwrap(), b"keep me");
    }

    #[test]
    fn the_target_is_replaced_and_nothing_is_left_beside_it() {
        let dir = TestDir::new("atomic-replace");
        let target = dir.path().join("file.json");
        write(&target, b"first").unwrap();
        write(&target, b"second, and longer").unwrap();
        write(&target, b"3").unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"3");
        assert_eq!(dir.file_names(), ["file.json"]);
    }
}
