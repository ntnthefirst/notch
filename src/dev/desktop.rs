//! A desktop of our own, which is never shown.
//!
//! Windows keeps windows per desktop, and only the desktop a user is
//! switched to reaches the screen. Windows created on a desktop made here
//! are real and take messages, but nobody sees them, and they cannot take
//! focus or input from the desktop the user works on. This module never
//! switches desktops, and opens its desktops without the right to.

use std::io;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, DESKTOP_CREATEMENU, DESKTOP_CREATEWINDOW,
    DESKTOP_ENUMERATE, DESKTOP_HOOKCONTROL, DESKTOP_READ_CONTROL, DESKTOP_READOBJECTS,
    DESKTOP_WRITEOBJECTS, GetProcessWindowStation, GetThreadDesktop, GetUserObjectInformationW,
    HDESK, SetThreadDesktop, UOI_NAME,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::core::{HSTRING, PCWSTR};

/// Every harness desktop has a name that starts with this. A test profile
/// only runs on a desktop that carries it.
pub const HARNESS_PREFIX: &str = "NotchTest-";

/// For desktops that are hidden just the same, but that a test profile
/// must not accept: the way to test that refusal without ever using the
/// desktop the user is looking at.
const UNMARKED_PREFIX: &str = "NotchPlain-";

/// Everything a harness does on its desktop, and nothing more. Leaving out
/// `DESKTOP_SWITCHDESKTOP` means this handle cannot bring the desktop on
/// screen, whatever code gets hold of it.
const ACCESS: u32 = DESKTOP_CREATEWINDOW.0
    | DESKTOP_CREATEMENU.0
    | DESKTOP_HOOKCONTROL.0
    | DESKTOP_READOBJECTS.0
    | DESKTOP_WRITEOBJECTS.0
    | DESKTOP_ENUMERATE.0
    | DESKTOP_READ_CONTROL.0;

/// Names of desktops and window stations are short; this is room to spare.
const NAME_CAPACITY: usize = 256;

static CREATED: AtomicU32 = AtomicU32::new(0);

/// Whether a desktop with this name was made by the harness.
pub fn is_harness_name(name: &str) -> bool {
    name.starts_with(HARNESS_PREFIX)
}

/// The name of the desktop the calling thread is attached to.
pub fn current_thread_desktop_name() -> io::Result<String> {
    // SAFETY: both calls have no preconditions. The handle belongs to the
    // system and is only read from; it must not be closed.
    let desktop = unsafe { GetThreadDesktop(GetCurrentThreadId()) }?;
    object_name(HANDLE(desktop.0))
}

/// The name of a desktop or window station.
fn object_name(object: HANDLE) -> io::Result<String> {
    let mut buffer = [0_u16; NAME_CAPACITY];
    let mut needed = 0_u32;
    // SAFETY: the buffer is valid for writes of the byte length passed
    // along with it, and `needed` is valid for a write.
    unsafe {
        GetUserObjectInformationW(
            object,
            UOI_NAME,
            Some(buffer.as_mut_ptr().cast()),
            size_of_val(&buffer) as u32,
            Some(&mut needed),
        )
    }?;
    let length = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    Ok(String::from_utf16_lossy(&buffer[..length]))
}

/// A hidden desktop, closed again when this value is dropped.
#[derive(Debug)]
pub struct IsolatedDesktop {
    handle: Handle,
    name: String,
    station: String,
}

#[derive(Debug)]
struct Handle(HDESK);

// SAFETY: a desktop handle is a kernel handle that belongs to the process,
// not to a thread, and the calls made on it here are thread-safe.
unsafe impl Send for Handle {}
// SAFETY: as above; sharing the handle between threads is how a thread is
// attached to the desktop in the first place.
unsafe impl Sync for Handle {}

impl IsolatedDesktop {
    /// Creates a harness desktop with a name of its own.
    pub fn create() -> io::Result<Self> {
        Self::create_named(HARNESS_PREFIX)
    }

    /// Creates a desktop that is just as hidden, but does not carry the
    /// harness name. A test profile refuses to run on it, as it would on
    /// the desktop of the user.
    pub fn create_unmarked() -> io::Result<Self> {
        Self::create_named(UNMARKED_PREFIX)
    }

    fn create_named(prefix: &str) -> io::Result<Self> {
        // SAFETY: the call has no preconditions. The handle belongs to the
        // system and is only read from; it must not be closed.
        let station = unsafe { GetProcessWindowStation() }?;
        let station = object_name(HANDLE(station.0))?;
        let name = unique_name(prefix);
        let wide = HSTRING::from(name.as_str());
        // SAFETY: `wide` is a null-terminated string that outlives the
        // call. The device and its mode must be null, and no security
        // attributes means the default: this user only, not inherited.
        let handle = unsafe {
            CreateDesktopW(
                &wide,
                PCWSTR::null(),
                None,
                DESKTOP_CONTROL_FLAGS(0),
                ACCESS,
                None,
            )
        }?;
        Ok(Self {
            handle: Handle(handle),
            name,
            station,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The name that starts a process on this desktop: window station,
    /// backslash, desktop.
    pub fn startup_name(&self) -> String {
        format!("{}\\{}", self.station, self.name)
    }

    /// Runs `work` on a new thread that is attached to this desktop, and
    /// returns what it returns. Windows the thread creates live on this
    /// desktop. A panic in `work` continues on the calling thread.
    pub fn run<T, F>(&self, work: F) -> io::Result<T>
    where
        F: FnOnce() -> T + Send,
        T: Send,
    {
        let handle = &self.handle;
        thread::scope(|scope| {
            let worker = thread::Builder::new()
                .name("notch-harness".to_owned())
                .spawn_scoped(scope, move || {
                    // SAFETY: the handle stays open for as long as the
                    // scope borrows `self`. The thread is new, so it has
                    // no windows or hooks that would tie it to the desktop
                    // it started on.
                    unsafe { SetThreadDesktop(handle.0) }?;
                    Ok(work())
                })?;
            match worker.join() {
                Ok(outcome) => outcome.map_err(|error: windows::core::Error| error.into()),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        })
    }
}

impl Drop for IsolatedDesktop {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateDesktopW and is closed only
        // here. Windows removes the desktop once nothing uses it any more;
        // a failure leaves nothing to clean up by hand.
        let _ = unsafe { CloseDesktop(self.handle.0) };
    }
}

/// A desktop name that no other desktop has: not in this process, not in
/// another test process running beside it, not left over from an earlier
/// run.
fn unique_name(prefix: &str) -> String {
    let process = std::process::id();
    let count = CREATED.fetch_add(1, Ordering::Relaxed);
    let moment = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    format!("{prefix}{process}-{count}-{moment:x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_with_the_prefix_are_harness_desktops() {
        assert!(is_harness_name("NotchTest-123-0-abc"));
        assert!(!is_harness_name("Default"));
        assert!(!is_harness_name("Winlogon"));
        assert!(!is_harness_name("notchtest-123"));
        assert!(!is_harness_name("XNotchTest-123"));
        assert!(!is_harness_name(""));
    }

    #[test]
    fn unmarked_names_are_not_harness_names() {
        assert!(!is_harness_name(&unique_name(UNMARKED_PREFIX)));
        assert!(is_harness_name(&unique_name(HARNESS_PREFIX)));
    }

    #[test]
    fn names_differ_from_one_call_to_the_next() {
        assert_ne!(unique_name(HARNESS_PREFIX), unique_name(HARNESS_PREFIX));
    }

    #[test]
    fn names_hold_no_backslash() {
        // A backslash would split the name into station and desktop.
        assert!(!unique_name(HARNESS_PREFIX).contains('\\'));
    }
}
