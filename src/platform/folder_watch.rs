//! What changes in one folder, as Windows reports it. Nothing is looked up
//! in between: the thread that waits sleeps until there is something.

use std::ffi::{OsString, c_void};
use std::mem::size_of;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ACTION, FILE_ACTION_ADDED, FILE_ACTION_MODIFIED, FILE_ACTION_REMOVED,
    FILE_ACTION_RENAMED_NEW_NAME, FILE_ACTION_RENAMED_OLD_NAME, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING, ReadDirectoryChangesW,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::core::{HSTRING, Result};

use super::event::{Event, Woken, wait_any};

/// Room for the reports between two waits, in units of four bytes, which
/// they are aligned to: a few hundred names.
const BUFFER: usize = 8 * 1024;
/// The bytes of a report before the name in it.
const HEAD: usize = 3 * size_of::<u32>();

/// What happened to a name in the folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Added,
    Removed,
    Modified,
    /// The name a file had. The report after it has the name it got.
    RenamedFrom,
    RenamedTo,
}

/// One report. The name can be private, so it is not in the debug output.
#[derive(Clone, PartialEq, Eq)]
pub struct Report {
    pub what: What,
    pub name: OsString,
}

impl std::fmt::Debug for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Report")
            .field("what", &self.what)
            .finish_non_exhaustive()
    }
}

/// What ended a wait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waited {
    /// In the order they happened. Empty when there were more than fit:
    /// then Windows does not say which.
    Reports(Vec<Report>),
    Stopped,
    TimedOut,
}

/// One folder that is watched, without the folders in it.
pub struct FolderWatch {
    folder: OwnedHandle,
    news: Event,
    /// Windows writes in both while a request is out, so they stay where
    /// they are until it has ended.
    buffer: Box<[u32; BUFFER]>,
    request: Box<OVERLAPPED>,
    asked: bool,
}

// SAFETY: the handles and the two buffers belong to this value alone, and
// Windows ties none of them to a thread.
unsafe impl Send for FolderWatch {}

impl FolderWatch {
    /// Starts watching: what happens from now on is reported. The thread
    /// that calls this has to outlive the first wait, because Windows drops
    /// what a thread asked for when it ends.
    pub fn open(folder: &Path) -> Result<Self> {
        // SAFETY: the path is a null-terminated string that outlives the
        // call. The handle that comes back is owned by the value below.
        let handle = unsafe {
            CreateFileW(
                &HSTRING::from(folder),
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                None,
            )
        }?;
        // SAFETY: the handle was just returned to us and nothing else owns
        // it.
        let folder = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        let mut watch = Self {
            folder,
            news: Event::new()?,
            buffer: Box::new([0; BUFFER]),
            request: Box::default(),
            asked: false,
        };
        watch.ask()?;
        Ok(watch)
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.folder.as_raw_handle())
    }

    /// Asks Windows for the next reports.
    fn ask(&mut self) -> Result<()> {
        *self.request = OVERLAPPED {
            hEvent: self.news.raw(),
            ..OVERLAPPED::default()
        };
        // SAFETY: the buffer, the request and its event are owned by this
        // value and outlive the request: `drop` ends it and waits for that.
        // The buffer is aligned to four bytes and as long as is said.
        unsafe {
            ReadDirectoryChangesW(
                self.handle(),
                self.buffer.as_mut_ptr().cast::<c_void>(),
                (BUFFER * size_of::<u32>()) as u32,
                false,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_SIZE
                    | FILE_NOTIFY_CHANGE_LAST_WRITE,
                None,
                Some(&mut *self.request),
                None,
            )
        }?;
        self.asked = true;
        Ok(())
    }

    /// Sleeps until something changed, `stop` was set or the time is up;
    /// without a time for as long as it takes. An error means the folder
    /// is gone or can no longer be watched.
    pub fn wait(&mut self, stop: &Event, timeout_ms: Option<u32>) -> Result<Waited> {
        if !self.asked {
            self.ask()?;
        }
        match wait_any(&[stop, &self.news], timeout_ms)? {
            Woken::TimedOut => return Ok(Waited::TimedOut),
            Woken::By(0) => return Ok(Waited::Stopped),
            Woken::By(_) => {}
        }
        self.asked = false;
        let mut written = 0;
        // SAFETY: the request was made on this handle and has ended.
        unsafe { GetOverlappedResult(self.handle(), &*self.request, &mut written, false) }?;
        let units = (written as usize).div_ceil(size_of::<u32>()).min(BUFFER);
        let bytes: Vec<u8> = self.buffer[..units]
            .iter()
            .flat_map(|unit| unit.to_ne_bytes())
            .collect();
        let reports = read(&bytes[..bytes.len().min(written as usize)]);
        // Asked at once: what happens while the reports are looked at is
        // kept by Windows, and an error comes back with the next wait.
        let _ = self.ask();
        Ok(Waited::Reports(reports))
    }
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        if !self.asked {
            return;
        }
        let mut written = 0;
        // SAFETY: the request was made on this handle. Waiting for its end
        // is what makes it safe to free what Windows writes in.
        unsafe {
            let _ = CancelIoEx(self.handle(), Some(&*self.request));
            let _ = GetOverlappedResult(self.handle(), &*self.request, &mut written, true);
        }
    }
}

const fn what(action: FILE_ACTION) -> Option<What> {
    match action {
        FILE_ACTION_ADDED => Some(What::Added),
        FILE_ACTION_REMOVED => Some(What::Removed),
        FILE_ACTION_MODIFIED => Some(What::Modified),
        FILE_ACTION_RENAMED_OLD_NAME => Some(What::RenamedFrom),
        FILE_ACTION_RENAMED_NEW_NAME => Some(What::RenamedTo),
        _ => None,
    }
}

/// Reads the reports out of the bytes Windows wrote: each says how far the
/// next one is, what happened and the name. Whatever does not fit in the
/// bytes ends the list.
fn read(bytes: &[u8]) -> Vec<Report> {
    let mut reports = Vec::new();
    let mut rest = bytes;
    loop {
        let number = |at: usize| {
            let four = rest.get(at..at + size_of::<u32>())?;
            Some(u32::from_ne_bytes(four.try_into().ok()?))
        };
        let (Some(next), Some(action), Some(length)) = (number(0), number(4), number(8)) else {
            return reports;
        };
        let Some(name) = rest.get(HEAD..HEAD.saturating_add(length as usize)) else {
            return reports;
        };
        let wide: Vec<u16> = name
            .chunks_exact(2)
            .map(|pair| u16::from_ne_bytes([pair[0], pair[1]]))
            .collect();
        if let Some(what) = what(FILE_ACTION(action)) {
            let name = OsString::from_wide(&wide);
            reports.push(Report { what, name });
        }
        rest = match rest.get(next as usize..) {
            Some(after) if next > 0 => after,
            _ => return reports,
        };
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::scratch::Scratch;
    use super::*;

    const PATIENCE_MS: Option<u32> = Some(10_000);

    fn report(what: What, name: &str) -> Report {
        Report {
            what,
            name: name.into(),
        }
    }

    /// Waits until `last` has been reported and returns everything.
    fn until(watch: &mut FolderWatch, last: &Report) -> Vec<Report> {
        let stop = Event::new().unwrap();
        let mut all = Vec::new();
        while !all.contains(last) {
            match watch.wait(&stop, PATIENCE_MS).unwrap() {
                Waited::Reports(reports) => all.extend(reports),
                other => panic!("{other:?}"),
            }
        }
        all
    }

    #[test]
    fn a_file_that_comes_and_gets_another_name_is_reported_in_order() {
        let folder = Scratch::new("watch-order");
        fs::write(folder.path().join("old.txt"), "x").unwrap();
        let mut watch = FolderWatch::open(folder.path()).unwrap();
        let part = folder.path().join("caf\u{e9}.pdf.crdownload");
        fs::write(&part, "x").unwrap();
        fs::rename(&part, folder.path().join("caf\u{e9}.pdf")).unwrap();
        let mut all = until(&mut watch, &report(What::RenamedTo, "caf\u{e9}.pdf"));
        all.retain(|report| report.what != What::Modified);
        assert_eq!(
            all,
            [
                report(What::Added, "caf\u{e9}.pdf.crdownload"),
                report(What::RenamedFrom, "caf\u{e9}.pdf.crdownload"),
                report(What::RenamedTo, "caf\u{e9}.pdf"),
            ]
        );
        fs::remove_file(folder.path().join("caf\u{e9}.pdf")).unwrap();
        until(&mut watch, &report(What::Removed, "caf\u{e9}.pdf"));
        assert!(!format!("{all:?}").contains("caf"));
    }

    #[test]
    fn a_quiet_folder_keeps_the_thread_asleep_until_it_is_stopped() {
        let folder = Scratch::new("watch-quiet");
        let mut watch = FolderWatch::open(folder.path()).unwrap();
        let stop = Event::new().unwrap();
        assert_eq!(watch.wait(&stop, Some(0)).unwrap(), Waited::TimedOut);
        stop.set().unwrap();
        assert_eq!(watch.wait(&stop, None).unwrap(), Waited::Stopped);
        // The folder is free again once nothing watches it.
        drop(watch);
        fs::remove_dir(folder.path()).unwrap();
        assert!(FolderWatch::open(folder.path()).is_err());
    }

    #[test]
    fn bytes_that_make_no_sense_end_the_list() {
        assert_eq!(read(&[]), []);
        assert_eq!(read(&[1, 2, 3]), []);
        let bytes = |numbers: [u32; 3], name: &str| {
            let mut bytes: Vec<u8> = numbers.iter().flat_map(|n| n.to_ne_bytes()).collect();
            bytes.extend(name.encode_utf16().flat_map(u16::to_ne_bytes));
            bytes
        };
        // The name is longer than what there is.
        assert_eq!(read(&bytes([0, 1, 40], "ab")), []);
        // The next one lies beyond the end.
        let one = [report(What::Added, "ab")];
        assert_eq!(read(&bytes([400, 1, 4], "ab")), one);
        // An action this Windows adds later is skipped.
        assert_eq!(read(&bytes([0, 9, 4], "ab")), []);
    }
}
