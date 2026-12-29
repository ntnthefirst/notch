//! Starting a hidden child inside a job, with its output on pipes.

use std::mem::{size_of, size_of_val};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null_mut;

use windows::Win32::Foundation::{
    E_INVALIDARG, GENERIC_READ, HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, SetHandleInformation,
};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT,
    CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION, ResumeThread, STARTF_USESTDHANDLES,
    STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute,
};
use windows::core::{Error, HSTRING, PCWSTR, PWSTR, Result, w};

use super::{Command, quote};
use crate::theme::convert::PROCESS_PIPE_BYTES;

/// A running child. Dropping it closes the job, which ends the child and
/// everything the child started.
pub(super) struct Child {
    pub process: OwnedHandle,
    pub job: OwnedHandle,
    pub stdout: OwnedHandle,
    pub stderr: OwnedHandle,
}

pub(super) fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

/// Takes ownership of a handle Windows just returned.
///
/// # Safety
/// The handle must be valid and owned by nobody else.
unsafe fn owned(handle: HANDLE) -> OwnedHandle {
    // SAFETY: the caller promises a valid handle that nothing else closes.
    unsafe { OwnedHandle::from_raw_handle(handle.0) }
}

pub(super) fn spawn(command: &Command) -> Result<Child> {
    let invalid = || Error::from(E_INVALIDARG);
    let program = command.program.to_str().ok_or_else(invalid)?;
    let line = quote::command_line(program, &command.args).ok_or_else(invalid)?;

    let stdin = open_nul()?;
    let (stdout, stdout_child) = pipe()?;
    let (stderr, stderr_child) = pipe()?;
    let standard = [&stdin, &stdout_child, &stderr_child];
    let inherited = AttributeList::inheriting(&standard)?;
    let job = kill_on_close_job()?;

    let (process, thread) = create_suspended(command, &line, &inherited, standard)?;
    // SAFETY: both handles are valid and owned here.
    let assigned = unsafe { AssignProcessToJobObject(raw(&job), raw(&process)) };
    if let Err(error) = assigned {
        // Outside the job it could outlive us, so it never gets to run.
        // SAFETY: the process handle is valid and has terminate rights.
        let _ = unsafe { TerminateProcess(raw(&process), 1) };
        return Err(error);
    }
    // SAFETY: the handle is the main thread of the child, still suspended.
    if unsafe { ResumeThread(raw(&thread)) } == u32::MAX {
        // Dropping the job on the way out ends the child that never ran.
        return Err(Error::from_win32());
    }
    Ok(Child {
        process,
        job,
        stdout,
        stderr,
    })
}

fn create_suspended(
    command: &Command,
    line: &str,
    inherited: &AttributeList,
    standard: [&OwnedHandle; 3],
) -> Result<(OwnedHandle, OwnedHandle)> {
    let mut info = STARTUPINFOEXW::default();
    info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    info.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    info.StartupInfo.hStdInput = raw(standard[0]);
    info.StartupInfo.hStdOutput = raw(standard[1]);
    info.StartupInfo.hStdError = raw(standard[2]);
    info.lpAttributeList = inherited.list();
    // Suspended, so the child is inside the job before it can start
    // anything itself. Below normal, so it never gets in the user's way.
    let flags = CREATE_NO_WINDOW
        | CREATE_SUSPENDED
        | CREATE_UNICODE_ENVIRONMENT
        | EXTENDED_STARTUPINFO_PRESENT
        | BELOW_NORMAL_PRIORITY_CLASS;
    let program = HSTRING::from(command.program.as_os_str());
    let directory = command
        .directory
        .as_ref()
        .map(|directory| HSTRING::from(directory.as_os_str()));
    let directory = directory
        .as_ref()
        .map_or(PCWSTR::null(), |directory| PCWSTR(directory.as_ptr()));
    // Windows may write into the command line, so it gets its own copy.
    let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    let mut created = PROCESS_INFORMATION::default();
    // SAFETY: every string is null-terminated and outlives the call, the
    // startup info is the extended kind the flags announce, and the
    // attribute list and its handles live in `inherited` and `standard`.
    unsafe {
        CreateProcessW(
            &program,
            PWSTR(line.as_mut_ptr()),
            None,
            None,
            true,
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

fn inheritable() -> SECURITY_ATTRIBUTES {
    SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: null_mut(),
        bInheritHandle: true.into(),
    }
}

/// Input for the child that is always at its end, so a program that asks
/// a question gets no answer instead of waiting for one.
fn open_nul() -> Result<OwnedHandle> {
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
fn pipe() -> Result<(OwnedHandle, OwnedHandle)> {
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
        let handles: Box<[HANDLE]> = handles.iter().map(|handle| raw(handle)).collect();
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
