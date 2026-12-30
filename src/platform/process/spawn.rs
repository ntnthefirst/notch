//! Starting a hidden child inside a job.

use std::mem::{size_of, size_of_val};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null_mut;
use std::time::Duration;

use windows::Win32::Foundation::{
    E_INVALIDARG, GENERIC_READ, HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, SetHandleInformation,
    WAIT_OBJECT_0,
};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT,
    CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
    GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, ResumeThread,
    STARTF_USESTDHANDLES, STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute,
    WaitForSingleObject,
};
use windows::core::{Error, HSTRING, PCWSTR, PWSTR, Result, w};

use super::{Command, quiet_failures, quote};
use crate::theme::convert::{PROCESS_KILL_WAIT, PROCESS_PIPE_BYTES};

/// Exit code of a child that was stopped instead of ending by itself.
const EXIT_STOPPED: u32 = 1;

/// A running child. Dropping it ends the child and everything the child
/// started, and so does the end of this process: the job that holds them
/// is emptied by Windows when its last handle closes.
#[derive(Debug)]
pub struct Child {
    pub(super) process: OwnedHandle,
    job: OwnedHandle,
}

impl Child {
    /// Whether the child has ended, waiting up to `wait` for that.
    pub(super) fn exited_within(&self, wait: Duration) -> bool {
        exited_within(&self.process, wait)
    }

    /// Ends the child and everything it started, and waits for it to be
    /// gone so the files it held are free again.
    pub(super) fn stop(&self) {
        // SAFETY: the job handle is valid for as long as `self` lives. A
        // job that is already empty makes this a harmless no-op.
        let _ = unsafe { TerminateJobObject(raw(&self.job), EXIT_STOPPED) };
        self.exited_within(PROCESS_KILL_WAIT);
    }

    /// The exit code of a child that has ended.
    pub(super) fn exit_code(&self) -> Result<u32> {
        let mut code = 0;
        // SAFETY: the process handle is valid and `code` is a valid place
        // for the answer.
        unsafe { GetExitCodeProcess(raw(&self.process), &mut code) }?;
        Ok(code)
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(super) fn exited_within(process: &OwnedHandle, wait: Duration) -> bool {
    // Just below INFINITE, which would mean waiting without any limit.
    let milliseconds =
        u32::try_from(wait.as_millis()).map_or(INFINITE - 1, |ms| ms.min(INFINITE - 1));
    // SAFETY: the process handle is valid and may be waited on.
    unsafe { WaitForSingleObject(raw(process), milliseconds) == WAIT_OBJECT_0 }
}

pub(super) fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

/// Takes ownership of a handle Windows just returned.
///
/// # Safety
/// The handle must be valid and owned by nobody else.
pub(super) unsafe fn owned(handle: HANDLE) -> OwnedHandle {
    // SAFETY: the caller promises a valid handle that nothing else closes.
    unsafe { OwnedHandle::from_raw_handle(handle.0) }
}

/// Starts the program. `standard` is what the child reads from, writes to
/// and reports errors on, each of them inheritable; without it the child
/// has none of the three.
pub(super) fn spawn(command: &Command, standard: Option<[&OwnedHandle; 3]>) -> Result<Child> {
    let invalid = || Error::from(E_INVALIDARG);
    let line = quote::wide_command_line(command.program.as_os_str(), &command.args);
    let line = line.ok_or_else(invalid)?;
    // A child inherits how failures are shown. One that cannot even load,
    // say for a missing library, must fail in silence too.
    quiet_failures();

    let inherited = match &standard {
        Some(handles) => Some(AttributeList::inheriting(handles)?),
        None => None,
    };
    let job = kill_on_close_job()?;
    let (process, thread) = create_suspended(command, line, inherited.as_ref(), standard)?;
    // SAFETY: both handles are valid and owned here.
    let assigned = unsafe { AssignProcessToJobObject(raw(&job), raw(&process)) };
    if let Err(error) = assigned {
        // Outside the job it could outlive us, so it never gets to run.
        // SAFETY: the process handle is valid and has terminate rights.
        let _ = unsafe { TerminateProcess(raw(&process), EXIT_STOPPED) };
        return Err(error);
    }
    let child = Child { process, job };
    // SAFETY: the handle is the main thread of the child, still suspended.
    if unsafe { ResumeThread(raw(&thread)) } == u32::MAX {
        // Dropping the child on the way out ends what never ran.
        return Err(Error::from_win32());
    }
    Ok(child)
}

fn create_suspended(
    command: &Command,
    mut line: Vec<u16>,
    inherited: Option<&AttributeList>,
    standard: Option<[&OwnedHandle; 3]>,
) -> Result<(OwnedHandle, OwnedHandle)> {
    let (info, flags) = startup(inherited, standard);
    #[cfg(feature = "dev")]
    let mut info = info;
    #[cfg(feature = "dev")]
    let mut desktop: Option<Vec<u16>> = command
        .place
        .desktop
        .as_ref()
        .map(|name| name.encode_utf16().chain([0]).collect());
    #[cfg(feature = "dev")]
    if let Some(desktop) = &mut desktop {
        info.StartupInfo.lpDesktop = PWSTR(desktop.as_mut_ptr());
    }
    let program = HSTRING::from(command.program.as_os_str());
    let directory = command
        .directory
        .as_ref()
        .map(|directory| HSTRING::from(directory.as_os_str()));
    let directory = directory
        .as_ref()
        .map_or(PCWSTR::null(), |directory| PCWSTR(directory.as_ptr()));
    // Windows may write into the command line, so it is ours alone.
    line.push(0);
    let mut created = PROCESS_INFORMATION::default();
    // SAFETY: every string is null-terminated and outlives the call. The
    // startup info is the extended kind, of which the flags announce the
    // extension only when it is filled in; the attribute list and its
    // handles then live in `inherited` and `standard`. Handles are
    // inherited only through that list.
    unsafe {
        CreateProcessW(
            &program,
            PWSTR(line.as_mut_ptr()),
            None,
            None,
            standard.is_some(),
            flags,
            None,
            directory,
            &info.StartupInfo,
            &mut created,
        )
    }?;
    // SAFETY: on success both handles are valid and ours to close.
    Ok(unsafe { (owned(created.hProcess), owned(created.hThread)) })
}

/// How every child starts: without a window, and suspended, so that it
/// is inside the job before it can start anything itself. Below normal
/// priority, so it never gets in the user's way. With the three standard
/// handles when it gets any.
fn startup(
    inherited: Option<&AttributeList>,
    standard: Option<[&OwnedHandle; 3]>,
) -> (STARTUPINFOEXW, PROCESS_CREATION_FLAGS) {
    let mut info = STARTUPINFOEXW::default();
    info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    let mut flags = CREATE_NO_WINDOW
        | CREATE_SUSPENDED
        | CREATE_UNICODE_ENVIRONMENT
        | BELOW_NORMAL_PRIORITY_CLASS;
    if let (Some(standard), Some(inherited)) = (standard, inherited) {
        info.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        info.StartupInfo.hStdInput = raw(standard[0]);
        info.StartupInfo.hStdOutput = raw(standard[1]);
        info.StartupInfo.hStdError = raw(standard[2]);
        info.lpAttributeList = inherited.list();
        flags |= EXTENDED_STARTUPINFO_PRESENT;
    }
    (info, flags)
}

fn inheritable() -> SECURITY_ATTRIBUTES {
    SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: null_mut(),
        bInheritHandle: true.into(),
    }
}

/// Input for a child that is always at its end, so a program that asks a
/// question gets no answer instead of waiting for one.
pub(super) fn open_nul() -> Result<OwnedHandle> {
    let attributes = inheritable();
    // SAFETY: the name is a constant string and the attributes outlive
    // the call.
    let handle = unsafe {
        CreateFileW(
            w!("NUL"),
            GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            Some(&attributes),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            HANDLE::default(),
        )
    }?;
    // SAFETY: the handle was just returned to us.
    Ok(unsafe { owned(handle) })
}

/// A pipe as (our reading end, the child's writing end).
pub(super) fn pipe() -> Result<(OwnedHandle, OwnedHandle)> {
    let (mut read, mut write) = (HANDLE::default(), HANDLE::default());
    let attributes = inheritable();
    // SAFETY: both out pointers are valid and the attributes outlive the
    // call.
    unsafe { CreatePipe(&mut read, &mut write, Some(&attributes), PROCESS_PIPE_BYTES) }?;
    // SAFETY: both handles were just returned to us.
    let (read, write) = unsafe { (owned(read), owned(write)) };
    // SAFETY: the handle is valid. Only the writing end is for the child.
    unsafe { SetHandleInformation(raw(&read), HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0)) }?;
    Ok((read, write))
}

/// Lets a child inherit a handle that was opened without that right.
#[cfg(feature = "dev")]
pub(super) fn make_inheritable(handle: &OwnedHandle) -> Result<()> {
    // SAFETY: the handle is valid for as long as it is borrowed.
    unsafe { SetHandleInformation(raw(handle), HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }
}

fn kill_on_close_job() -> Result<OwnedHandle> {
    // SAFETY: a job without a name or attributes has no preconditions,
    // and the returned handle is ours.
    let job = unsafe { owned(CreateJobObjectW(None, PCWSTR::null())?) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    // A child that crashes just ends, with its crash as the exit code,
    // instead of putting an error report on the screen.
    limits.BasicLimitInformation.LimitFlags =
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    // SAFETY: the pointer and the size describe `limits`, which is the
    // structure this information class expects.
    unsafe {
        SetInformationJobObject(
            raw(&job),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )
    }?;
    Ok(job)
}

/// The list of handles the child may inherit. Without it the child would
/// get every inheritable handle in this process, including the pipes of
/// another child started at the same moment.
struct AttributeList {
    // Pointer-sized words, so the list is aligned the way Windows wants.
    buffer: Vec<usize>,
    // The list points into this, so it lives exactly as long.
    handles: Box<[HANDLE]>,
}

impl AttributeList {
    fn inheriting(handles: &[&OwnedHandle]) -> Result<Self> {
        // Windows refuses a list that names a handle twice, which happens
        // when output and errors go to the same place.
        let mut unique: Vec<HANDLE> = Vec::with_capacity(handles.len());
        for handle in handles.iter().map(|handle| raw(handle)) {
            if !unique.contains(&handle) {
                unique.push(handle);
            }
        }
        let handles: Box<[HANDLE]> = unique.into();
        let mut bytes = 0;
        let nothing = LPPROC_THREAD_ATTRIBUTE_LIST(null_mut());
        // SAFETY: a null list asks for the size only. That call fails by
        // design and fills in `bytes`.
        let _ = unsafe { InitializeProcThreadAttributeList(nothing, 1, 0, &mut bytes) };
        let mut buffer = vec![0_usize; bytes.div_ceil(size_of::<usize>())];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(buffer.as_mut_ptr().cast());
        // SAFETY: the buffer holds at least `bytes` bytes and is aligned
        // for pointers.
        unsafe { InitializeProcThreadAttributeList(list, 1, 0, &mut bytes) }?;
        let list = Self { buffer, handles };
        // SAFETY: the list is initialised, and the handle array it will
        // point to lives in the same value, so exactly as long.
        unsafe {
            UpdateProcThreadAttribute(
                list.list(),
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                Some(list.handles.as_ptr().cast()),
                size_of_val(&*list.handles),
                None,
                None,
            )
        }?;
        Ok(list)
    }

    fn list(&self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        LPPROC_THREAD_ATTRIBUTE_LIST(self.buffer.as_ptr().cast_mut().cast())
    }
}

impl Drop for AttributeList {
    fn drop(&mut self) {
        // SAFETY: the list was initialised in `inheriting` and is deleted
        // exactly once, here.
        unsafe { DeleteProcThreadAttributeList(self.list()) };
    }
}
