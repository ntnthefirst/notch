//! Hidden helper processes that cannot outlive the code that started them.
//!
//! A child starts without a console window, at below-normal priority, and
//! inside a job object that Windows empties when its last handle closes.
//! That handle lives in [`Child`], so the process is gone when the `Child`
//! is dropped, also when a test panics, and also when this process dies.

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use windows::Win32::Foundation::{
    BOOL, HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_LIMIT_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW, CREATE_SUSPENDED, CreateProcessW,
    GetExitCodeProcess, INFINITE, PROCESS_INFORMATION, ResumeThread, STARTF_USESTDHANDLES,
    STARTUPINFOW, TerminateProcess, WaitForSingleObject,
};
use windows::core::{PCWSTR, PWSTR};

use super::cmdline;
use super::desktop::IsolatedDesktop;

/// Exit code of a child that was stopped instead of ending by itself.
pub const EXIT_STOPPED: u32 = 1;

/// How long a stopped process may take to disappear. Stopping is immediate
/// for the process; this only covers Windows tearing it down.
const STOP_GRACE: Duration = Duration::from_secs(5);

/// Held while a launch has an inheritable handle open. A process started
/// in that moment by another launch would inherit the handle as well.
static LAUNCHING: Mutex<()> = Mutex::new(());

/// A program to start hidden.
#[derive(Clone, Debug)]
pub struct Launch {
    program: PathBuf,
    args: Vec<OsString>,
    desktop: Option<String>,
    output: Option<PathBuf>,
}

impl Launch {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            desktop: None,
            output: None,
        }
    }

    /// Adds one argument. It reaches the program exactly as given.
    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.args.push(arg.into());
        self
    }

    /// Starts the program on this desktop instead of the desktop of the
    /// calling process.
    pub fn on_desktop(mut self, desktop: &IsolatedDesktop) -> Self {
        self.desktop = Some(desktop.startup_name());
        self
    }

    /// Sends everything the program prints, errors included, to this file.
    /// The file is created, or emptied when it exists.
    pub fn output_to(mut self, file: impl Into<PathBuf>) -> Self {
        self.output = Some(file.into());
        self
    }

    pub fn start(&self) -> io::Result<Child> {
        // A child inherits how failures are shown. One that cannot even
        // load, say for a missing library, must fail in silence too.
        super::quiet_failures();
        let job = Job::new()?;
        let program = terminated(self.program.as_os_str().encode_wide().collect())?;
        let mut line = terminated(cmdline::command_line(self.program.as_os_str(), &self.args))?;
        let mut desktop = match &self.desktop {
            Some(name) => Some(terminated(name.encode_utf16().collect())?),
            None => None,
        };

        let (process, thread, id) = {
            let _exclusive = LAUNCHING.lock().unwrap_or_else(PoisonError::into_inner);
            let output = match &self.output {
                Some(path) => Some(inheritable_file(path)?),
                None => None,
            };
            create_suspended(&program, &mut line, desktop.as_deref_mut(), output.as_ref())?
        };

        // The process has not run yet. It only starts once it is in the
        // job, so nothing it does or starts can escape the job.
        if let Err(error) = job.adopt(&process).and_then(|()| resume(&thread)) {
            // SAFETY: the handle is to the process created just above. It
            // never ran, so ending it here cannot lose anything.
            let _ = unsafe { TerminateProcess(raw(&process), EXIT_STOPPED) };
            return Err(error);
        }
        Ok(Child { process, job, id })
    }
}

/// A null-terminated copy of `text` for Windows, which cannot take text
/// with a null inside it.
fn terminated(mut text: Vec<u16>) -> io::Result<Vec<u16>> {
    if text.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a program name or argument holds a null character",
        ));
    }
    text.push(0);
    Ok(text)
}

/// Creates or empties the file at `path`, with a handle that a child
/// process inherits.
fn inheritable_file(path: &Path) -> io::Result<File> {
    let file = File::create(path)?;
    // SAFETY: the handle is open, as `file` owns it.
    unsafe { SetHandleInformation(raw(&file), HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }?;
    Ok(file)
}

/// Starts the program with its main thread suspended. Returns the process,
/// that thread and the process id.
fn create_suspended(
    program: &[u16],
    line: &mut [u16],
    desktop: Option<&mut [u16]>,
    output: Option<&File>,
) -> io::Result<(OwnedHandle, OwnedHandle, u32)> {
    let mut startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    if let Some(desktop) = desktop {
        startup.lpDesktop = PWSTR(desktop.as_mut_ptr());
    }
    if let Some(file) = output {
        // Input stays empty: a hidden child has nobody to read from.
        startup.dwFlags |= STARTF_USESTDHANDLES;
        startup.hStdOutput = raw(file);
        startup.hStdError = raw(file);
    }
    let mut created = PROCESS_INFORMATION::default();
    // SAFETY: the program, the command line and the desktop name are
    // null-terminated buffers that outlive the call, and the last two are
    // writable as the call requires. The structures are valid for the
    // read and the write. Handles are inherited only when an output file
    // was made inheritable for exactly that.
    unsafe {
        CreateProcessW(
            PCWSTR(program.as_ptr()),
            PWSTR(line.as_mut_ptr()),
            None,
            None,
            BOOL::from(output.is_some()),
            CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS | CREATE_SUSPENDED,
            None,
            PCWSTR::null(),
            &startup,
            &mut created,
        )
    }?;
    // SAFETY: on success both handles are new and owned by nobody else.
    let handles = unsafe {
        (
            OwnedHandle::from_raw_handle(created.hProcess.0),
            OwnedHandle::from_raw_handle(created.hThread.0),
        )
    };
    Ok((handles.0, handles.1, created.dwProcessId))
}

fn resume(thread: &OwnedHandle) -> io::Result<()> {
    // SAFETY: the handle is open, as `thread` owns it.
    let previous = unsafe { ResumeThread(raw(thread)) };
    if previous == u32::MAX {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn raw(handle: &impl AsRawHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

/// Waits until the process has ended. Returns `false` when it is still
/// running after `timeout`.
fn wait_for_end(process: &OwnedHandle, timeout: Duration) -> io::Result<bool> {
    // Just below INFINITE, which would mean waiting without any limit.
    let millis = u32::try_from(timeout.as_millis()).map_or(INFINITE - 1, |ms| ms.min(INFINITE - 1));
    // SAFETY: the handle is open, as `process` owns it.
    let event = unsafe { WaitForSingleObject(raw(process), millis) };
    if event == WAIT_OBJECT_0 {
        Ok(true)
    } else if event == WAIT_TIMEOUT {
        Ok(false)
    } else {
        Err(io::Error::last_os_error())
    }
}

/// A job object that ends every process in it when its handle closes.
#[derive(Debug)]
struct Job(OwnedHandle);

impl Job {
    fn new() -> io::Result<Self> {
        // SAFETY: no attributes and no name: a private job that only this
        // handle refers to.
        let handle = unsafe { CreateJobObjectW(None, PCWSTR::null()) }?;
        // SAFETY: the handle is new and owned by nobody else.
        let job = Self(unsafe { OwnedHandle::from_raw_handle(handle.0) });
        let limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
            BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION {
                LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: `limits` is the structure this information class takes,
        // and it is valid for the length passed along with it.
        unsafe {
            SetInformationJobObject(
                raw(&job.0),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )
        }?;
        Ok(job)
    }

    fn adopt(&self, process: &OwnedHandle) -> io::Result<()> {
        // SAFETY: both handles are open, as their owners are borrowed.
        unsafe { AssignProcessToJobObject(raw(&self.0), raw(process)) }?;
        Ok(())
    }

    /// Ends every process in the job. These are only ever the child that
    /// was put in it and whatever that child started.
    fn stop_all(&self) {
        // SAFETY: the handle is open, as `self` owns it. A job that is
        // already empty makes this a harmless no-op.
        let _ = unsafe { TerminateJobObject(raw(&self.0), EXIT_STOPPED) };
    }
}

/// How a wait for a child ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The process ended by itself, with this exit code.
    Exited(u32),
    /// The process was still running when the time was up, and was stopped.
    TimedOut,
}

/// A running helper process. Dropping it stops the process.
#[derive(Debug)]
pub struct Child {
    process: OwnedHandle,
    job: Job,
    id: u32,
}

impl Child {
    /// The process id.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Waits for the process to end. When it has not ended after
    /// `timeout` it is stopped, together with anything it started.
    pub fn wait(&self, timeout: Duration) -> io::Result<Outcome> {
        if !wait_for_end(&self.process, timeout)? {
            self.stop();
            return Ok(Outcome::TimedOut);
        }
        let mut code = 0_u32;
        // SAFETY: the handle is open, as `self` owns it, and `code` is
        // valid for the write.
        unsafe { GetExitCodeProcess(raw(&self.process), &mut code) }?;
        Ok(Outcome::Exited(code))
    }

    /// A second pair of eyes on the process, which stays valid after this
    /// `Child` is gone.
    pub fn observer(&self) -> io::Result<Observer> {
        Ok(Observer {
            process: self.process.try_clone()?,
        })
    }

    fn stop(&self) {
        self.job.stop_all();
        // Stopping cannot fail for a process in our own job; the wait only
        // makes sure it is really gone before anyone looks.
        let _ = wait_for_end(&self.process, STOP_GRACE);
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Watches a process without owning it: it can only tell whether the
/// process still runs.
#[derive(Debug)]
pub struct Observer {
    process: OwnedHandle,
}

impl Observer {
    /// Whether the process has ended, waiting up to `timeout` for that.
    pub fn is_gone_within(&self, timeout: Duration) -> io::Result<bool> {
        wait_for_end(&self.process, timeout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_null_inside_an_argument_is_refused_before_anything_starts() {
        let error = Launch::new("no-such-program.exe")
            .arg("bad\0argument")
            .start()
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn a_program_that_does_not_exist_is_an_error() {
        let launch = Launch::new(r"C:\notch-no-such-folder\no-such-program.exe");
        assert!(launch.start().is_err());
    }

    #[test]
    fn terminated_text_ends_in_exactly_one_null() {
        assert_eq!(terminated(vec![65, 66]).unwrap(), [65, 66, 0]);
        assert!(terminated(vec![65, 0, 66]).is_err());
    }
}
