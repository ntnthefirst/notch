//! Starting a program that goes on after this one: in no job of ours, at
//! the priority of this process, with nothing of ours in its hands.

use std::mem::size_of;
use std::os::windows::io::OwnedHandle;
use std::time::Duration;

use windows::Win32::Foundation::{E_INVALIDARG, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, GetCurrentProcessId, INFINITE,
    OpenProcess, PROCESS_INFORMATION, PROCESS_SYNCHRONIZE, STARTF_FORCEOFFFEEDBACK, STARTUPINFOW,
    TerminateProcess, WaitForMultipleObjects,
};
use windows::core::{Error, HSTRING, PCWSTR, PWSTR, Result};

use super::spawn::{exited_within, owned, raw};
use super::{Command, quiet_failures, quote};
use crate::platform::event::Event;

/// The exit code of a program that was stopped here.
const STOPPED: u32 = 1;

/// A program that was started and may outlive us. Dropping this leaves it
/// running.
#[derive(Debug)]
pub struct Apart {
    process: OwnedHandle,
}

/// What came first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum First {
    /// The event was set.
    Event,
    /// The program ended.
    End,
    /// Neither, in the time there was.
    Nothing,
}

impl Command {
    /// Starts the program on the desktop of this process. Should it be one
    /// that wants a console, then it gets none that shows.
    pub fn start_apart(&self) -> Result<Apart> {
        let invalid = || Error::from(E_INVALIDARG);
        let line = quote::wide_command_line(self.program.as_os_str(), &self.args);
        let mut line = line.ok_or_else(invalid)?;
        line.push(0);
        // It inherits how failures are shown. One that cannot even load
        // must not put a dialog on the screen.
        quiet_failures();
        let program = HSTRING::from(self.program.as_os_str());
        let info = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            // No pointer that says "busy": the user is doing something else.
            dwFlags: STARTF_FORCEOFFFEEDBACK,
            ..Default::default()
        };
        let mut created = PROCESS_INFORMATION::default();
        // SAFETY: both strings are null-terminated and outlive the call,
        // and the command line is ours alone, as Windows may write in it.
        // The startup info says its own size. No handle is inherited.
        unsafe {
            CreateProcessW(
                &program,
                PWSTR(line.as_mut_ptr()),
                None,
                None,
                false,
                CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT,
                None,
                PCWSTR::null(),
                &info,
                &mut created,
            )
        }?;
        // SAFETY: on success both handles are valid and ours. That of the
        // thread is closed here.
        let (process, _) = unsafe { (owned(created.hProcess), owned(created.hThread)) };
        Ok(Apart { process })
    }
}

impl Apart {
    /// Sleeps until `event` is set or the program ends.
    pub fn first_of(&self, event: &Event, wait: Duration) -> First {
        let handles = [event.raw(), raw(&self.process)];
        let wait = u32::try_from(wait.as_millis()).map_or(INFINITE - 1, |ms| ms.min(INFINITE - 1));
        // SAFETY: both handles are open for the whole call.
        let result = unsafe { WaitForMultipleObjects(&handles, false, wait) };
        // When both are so, the event is the one that is told.
        match result.0.wrapping_sub(WAIT_OBJECT_0.0) {
            0 => First::Event,
            1 => First::End,
            _ => First::Nothing,
        }
    }

    /// Ends the program and waits for it to be gone, so that its file is
    /// free. Says whether it is.
    pub fn stop(&self, wait: Duration) -> bool {
        // SAFETY: the handle is open with every right, as we started the
        // program. One that has ended already makes the call fail.
        let _ = unsafe { TerminateProcess(raw(&self.process), STOPPED) };
        exited_within(&self.process, wait)
    }
}

/// The id of this process, for a program that has to outwait it.
pub fn own_id() -> u32 {
    // SAFETY: the call has no preconditions and cannot fail.
    unsafe { GetCurrentProcessId() }
}

/// Waits for the process with this id to be gone. One that cannot be
/// opened is taken to be.
pub fn gone_within(id: u32, wait: Duration) -> bool {
    // SAFETY: nothing is passed in but numbers.
    let Ok(process) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, id) }) else {
        return true;
    };
    // SAFETY: the handle was just returned and nothing else holds it.
    exited_within(&unsafe { owned(process) }, wait)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::folders;

    const LONG: Duration = Duration::from_secs(60);

    fn shell(line: &str) -> Command {
        let program = folders::system().unwrap().join("cmd.exe");
        Command::new(program).arg("/d").arg("/c").arg(line)
    }

    #[test]
    fn what_comes_first_is_told() {
        let event = Event::new().unwrap();
        let ended = shell("exit 3").start_apart().unwrap();
        assert_eq!(ended.first_of(&event, LONG), First::End);
        event.set().unwrap();
        assert_eq!(ended.first_of(&event, LONG), First::Event);
        assert_eq!(ended.first_of(&event, LONG), First::End);
    }

    #[test]
    fn a_program_that_hangs_is_stopped() {
        let event = Event::new().unwrap();
        let ping = folders::system().unwrap().join("ping.exe");
        let ping = Command::new(ping).arg("-n").arg("30").arg("127.0.0.1");
        let program = ping.start_apart().unwrap();
        let wait = Duration::from_millis(300);
        assert_eq!(program.first_of(&event, wait), First::Nothing);
        assert!(program.stop(LONG));
        assert_eq!(program.first_of(&event, LONG), First::End);
    }

    #[test]
    fn a_program_that_is_not_there_does_not_start() {
        assert!(Command::new(r"C:\no such\notch.exe").start_apart().is_err());
    }

    #[test]
    fn this_process_is_not_gone_and_one_that_never_was_is() {
        assert!(!gone_within(own_id(), Duration::ZERO));
        // Ids are multiples of four.
        assert!(gone_within(3, Duration::ZERO));
    }
}
