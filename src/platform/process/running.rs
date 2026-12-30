//! Which processes of a program run, and ending one of them by its id.
//!
//! A program that was started for us by Windows, such as Office through
//! its automation, is no child of ours and sits in no job. It is found
//! here by comparing what runs before and after, and ended by id.

use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    TerminateProcess,
};

use super::spawn::{exited_within, owned, raw};
use crate::platform::wide::until_null;
use crate::platform::windows_list::program_of;
use crate::theme::convert::PROCESS_KILL_WAIT;

/// The exit code of a process that was ended here.
const ENDED: u32 = 1;

/// The ids of the processes that run the program with this file name,
/// such as `WINWORD.EXE`.
pub fn running(image: &str) -> Vec<u32> {
    // SAFETY: nothing is passed in, and the handle is owned just below.
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Vec::new();
    };
    // SAFETY: the handle was just returned and nothing else holds it.
    let snapshot = unsafe { owned(snapshot) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = Vec::new();
    // SAFETY: the snapshot is open, and the entry is valid for writing
    // and says its own size.
    let mut more = unsafe { Process32FirstW(raw(&snapshot), &mut entry) }.is_ok();
    while more {
        if same(&until_null(&entry.szExeFile), image) {
            found.push(entry.th32ProcessID);
        }
        // SAFETY: as above.
        more = unsafe { Process32NextW(raw(&snapshot), &mut entry) }.is_ok();
    }
    found
}

/// Ends the process with this id, if it still runs the program with
/// this file name, and waits for it to be gone so the files it held are
/// free again. Says whether it was ended.
pub fn end(id: u32, image: &str) -> bool {
    let rights = PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    // SAFETY: nothing is passed in but numbers.
    let Ok(process) = (unsafe { OpenProcess(rights, false, id) }) else {
        return false;
    };
    // SAFETY: the handle was just returned and nothing else holds it.
    let process = unsafe { owned(process) };
    // The id may have passed to another program since it was noted. The
    // handle cannot: what is checked here is what is ended.
    if !program_of(&process).is_some_and(|name| same(&name, image)) {
        return false;
    }
    // SAFETY: the handle is open with the right to end the process.
    let ended = unsafe { TerminateProcess(raw(&process), ENDED) }.is_ok();
    ended && exited_within(&process, PROCESS_KILL_WAIT)
}

/// File names of programs are the same whatever their case.
fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

#[cfg(test)]
mod tests {
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command, Stdio};

    use windows::Win32::System::Threading::CREATE_NO_WINDOW;

    use super::*;
    use crate::platform::folders;

    /// A hidden command interpreter that waits for input that never
    /// comes. It is ended when the test is done, however that goes.
    struct Waiting(Child);

    impl Waiting {
        fn start() -> Self {
            let interpreter = folders::system().unwrap().join("cmd.exe");
            let child = Command::new(interpreter)
                .arg("/k")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW.0)
                .spawn()
                .unwrap();
            Self(child)
        }
    }

    impl Drop for Waiting {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn a_running_program_is_found_by_its_file_name() {
        let mut waiting = Waiting::start();
        let id = waiting.0.id();
        assert!(running("cmd.exe").contains(&id));
        assert!(running("CMD.EXE").contains(&id));
        assert!(!running("no-such-program.exe").contains(&id));
        assert!(running("no-such-program.exe").is_empty());

        // Under another name the process is left alone.
        assert!(!end(id, "WINWORD.EXE"));
        assert_eq!(waiting.0.try_wait().unwrap(), None);
        assert!(end(id, "Cmd.exe"));
        assert_eq!(waiting.0.wait().unwrap().code(), Some(ENDED as i32));
        assert!(!running("cmd.exe").contains(&id));
    }

    #[test]
    fn a_process_that_is_gone_or_never_was_is_not_ended() {
        let mut waiting = Waiting::start();
        let id = waiting.0.id();
        waiting.0.kill().unwrap();
        waiting.0.wait().unwrap();
        assert!(!end(id, "cmd.exe"));
        assert!(!end(0, "cmd.exe"));
    }
}
