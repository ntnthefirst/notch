//! Changing a settings file that belongs to another program.
//!
//! The rules are the same for every file: read it with a size limit, keep
//! a copy of exactly what was read under a name that was free, make sure
//! nobody changed the file in the meantime, and only then replace it in
//! one step. A file is never deleted and a backup never overwritten.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::storage;
use crate::theme::ai as limits;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FileError {
    /// The file cannot be read, is too large, or is not what it should be.
    Unreadable,
    /// The file changed between reading and writing.
    Changed,
    /// The backup or the new content could not be written.
    Write,
}

/// A file as it was when this process read it.
#[derive(Debug)]
pub(super) struct Original {
    /// The file itself: where `path` led after following links.
    path: PathBuf,
    /// Nothing when there is no such file yet.
    bytes: Option<Vec<u8>>,
}

impl Original {
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn bytes(&self) -> Option<&[u8]> {
        self.bytes.as_deref()
    }
}

pub(super) fn read(path: &Path) -> Result<Original, FileError> {
    // Replacing a link would put a plain file in its place; the file it
    // points at is the one to change.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let bytes = read_limited(&path).map_err(|_| FileError::Unreadable)?;
    Ok(Original { path, bytes })
}

fn read_limited(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(limits::LINK_FILE_MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limits::LINK_FILE_MAX_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Some(bytes))
}

/// Puts `content` in place of what was read, after a backup. Nothing is
/// written when the file is no longer what was read.
pub(super) fn replace(original: &Original, content: &[u8], now_unix: u64) -> Result<(), FileError> {
    let backup = match &original.bytes {
        Some(bytes) => Some(back_up(&original.path, bytes, now_unix)?),
        None => None,
    };
    let unchanged = read_limited(&original.path).is_ok_and(|now| now == original.bytes);
    if !unchanged {
        // The copy is of a state nobody needs back; it is our own file.
        if let Some(backup) = backup {
            let _ = fs::remove_file(backup);
        }
        return Err(FileError::Changed);
    }
    storage::replace_file(&original.path, content).map_err(|_| FileError::Write)
}

/// Writes `bytes` beside `path` under a name with the time in it.
fn back_up(path: &Path, bytes: &[u8], now_unix: u64) -> Result<PathBuf, FileError> {
    let name = path.file_name().ok_or(FileError::Write)?;
    let stamp = stamp(now_unix);
    for attempt in 1..=limits::LINK_BACKUPS_PER_SECOND {
        let mut backup = name.to_os_string();
        backup.push(format!(".notch-backup-{stamp}"));
        if attempt > 1 {
            backup.push(format!("-{attempt}"));
        }
        let backup = path.with_file_name(backup);
        // Only a name that is free: an earlier backup is never replaced.
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&backup)
        {
            Ok(mut file) => {
                return file
                    .write_all(bytes)
                    .and_then(|()| file.sync_all())
                    .map(|()| backup)
                    .map_err(|_| FileError::Write);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(FileError::Write),
        }
    }
    Err(FileError::Write)
}

/// `YYYYMMDD-HHMMSS` in UTC for a time in seconds since 1970.
fn stamp(unix: u64) -> String {
    let (days, rest) = (unix / 86_400, unix % 86_400);
    // Days to a date, after Howard Hinnant's `civil_from_days`. Years run
    // from March here, so that the leap day comes last.
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::testing::TestDir;

    const NOON: u64 = 1_798_632_000;

    #[test]
    fn the_stamp_is_the_utc_date_and_time() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(951_782_399), "20000228-235959");
        assert_eq!(stamp(951_782_400), "20000229-000000");
        assert_eq!(stamp(951_868_800), "20000301-000000");
        assert_eq!(stamp(1_735_689_599), "20241231-235959");
        assert_eq!(stamp(NOON), "20261230-120000");
        assert_eq!(stamp(4_107_542_400), "21000301-000000");
    }

    #[test]
    fn a_file_is_replaced_after_a_copy_of_what_it_was() {
        let dir = TestDir::new("link-file-replace");
        let path = dir.path().join("settings.json");
        fs::write(&path, b"old").unwrap();
        let original = read(&path).unwrap();
        assert_eq!(original.bytes(), Some(&b"old"[..]));
        replace(&original, b"new", NOON).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert_eq!(
            dir.file_names(),
            [
                "settings.json",
                "settings.json.notch-backup-20261230-120000"
            ]
        );
        let backup = dir
            .path()
            .join("settings.json.notch-backup-20261230-120000");
        assert_eq!(fs::read(backup).unwrap(), b"old");
    }

    #[test]
    fn backups_in_the_same_second_get_names_of_their_own() {
        let dir = TestDir::new("link-file-backups");
        let path = dir.path().join("config.toml");
        for content in ["one", "two", "three"] {
            let original = read(&path).unwrap();
            replace(&original, content.as_bytes(), NOON).unwrap();
        }
        assert_eq!(
            dir.file_names(),
            [
                "config.toml",
                "config.toml.notch-backup-20261230-120000",
                "config.toml.notch-backup-20261230-120000-2",
            ]
        );
        let second = dir
            .path()
            .join("config.toml.notch-backup-20261230-120000-2");
        assert_eq!(fs::read(second).unwrap(), b"two");
    }

    #[test]
    fn a_file_that_did_not_exist_is_made_without_a_backup() {
        let dir = TestDir::new("link-file-new");
        let path = dir.path().join("config.toml");
        let original = read(&path).unwrap();
        assert_eq!(original.bytes(), None);
        replace(&original, b"fresh", NOON).unwrap();
        assert_eq!(dir.file_names(), ["config.toml"]);
    }

    #[test]
    fn a_file_that_changed_in_between_is_left_as_it_is() {
        let dir = TestDir::new("link-file-changed");
        let path = dir.path().join("settings.json");
        fs::write(&path, b"old").unwrap();
        let original = read(&path).unwrap();
        fs::write(&path, b"theirs").unwrap();
        assert_eq!(replace(&original, b"ours", NOON), Err(FileError::Changed));
        assert_eq!(fs::read(&path).unwrap(), b"theirs");
        assert_eq!(dir.file_names(), ["settings.json"]);

        // The same when the file appears or disappears in between.
        let missing = dir.path().join("later.json");
        let original = read(&missing).unwrap();
        fs::write(&missing, b"theirs").unwrap();
        assert_eq!(replace(&original, b"ours", NOON), Err(FileError::Changed));
        assert_eq!(fs::read(&missing).unwrap(), b"theirs");
    }

    #[test]
    fn a_file_that_is_too_large_is_not_read() {
        let dir = TestDir::new("link-file-large");
        let path = dir.path().join("huge.json");
        let file = File::create(&path).unwrap();
        file.set_len(limits::LINK_FILE_MAX_BYTES + 1).unwrap();
        drop(file);
        assert_eq!(read(&path).unwrap_err(), FileError::Unreadable);
        // A folder where a file should be is not readable either.
        assert_eq!(read(dir.path()).unwrap_err(), FileError::Unreadable);
    }
}
