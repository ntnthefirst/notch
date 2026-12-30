//! The runner against real, hidden children: the command interpreter and
//! PowerShell, which ship with every Windows.

use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::Shell::CommandLineToArgvW;
use windows::core::HSTRING;

use super::spawn::exited_within;
use super::*;
use crate::platform::folders;
use crate::platform::scratch::Scratch;

const LONG: Duration = Duration::from_secs(60);
/// How long the tests let a child hang before it is stopped.
const SHORT: Duration = Duration::from_millis(400);

fn system(program: &str) -> PathBuf {
    folders::system().unwrap().join(program)
}

/// Runs a line through the command interpreter.
fn shell(line: &str) -> Command {
    Command::new(system("cmd.exe")).arg("/c").arg(line)
}

fn run_to_end(command: &Command) -> Result<Output, Failure> {
    run(command, LONG, &AtomicBool::new(false), &mut || {})
}

/// Splits a command line the way Windows itself does.
fn split(line: &str) -> Vec<String> {
    let mut count = 0;
    // SAFETY: the line is a valid null-terminated string and `count` is a
    // valid place for the number of arguments.
    let list = unsafe { CommandLineToArgvW(&HSTRING::from(line), &mut count) };
    assert!(!list.is_null());
    let arguments = (0..count as usize)
        // SAFETY: the list holds `count` valid null-terminated strings.
        .map(|index| unsafe { (*list.add(index)).to_string().unwrap() })
        .collect();
    // SAFETY: the list was allocated by Windows for us to free, once.
    unsafe { LocalFree(HLOCAL(list.cast())) };
    arguments
}

#[test]
fn windows_splits_a_quoted_line_back_into_the_same_arguments() {
    let cases: [&[&str]; 6] = [
        &["-a", "-cf", r"C:\out map\my file.zip", "één.txt"],
        &["", " ", "\t"],
        &[r#"say "hi""#, r#"""#, r#"a"b"c"#],
        &[r"C:\ends with\", r"C:\ends with space \", r"\\server\share"],
        &[r#"a\"b"#, r#"a\\"b c"#, r#"\"#, r#"\\"#, r#"x\\\" y"#],
        &[
            "--name=two words",
            "semi;colon",
            "per%cent%",
            "^caret&and|pipe",
        ],
    ];
    for arguments in cases {
        let program = r"C:\Program Files\tool.exe";
        let line = quote::command_line(program, arguments).unwrap();
        let mut expected = vec![program.to_owned()];
        expected.extend(arguments.iter().map(|argument| (*argument).to_owned()));
        assert_eq!(split(&line), expected, "{line}");
    }
}

#[test]
fn output_and_exit_code_come_back() {
    let command = shell("echo out& echo err 1>&2& exit 7");
    let output = run_to_end(&command).unwrap();
    assert_eq!(output.code, 7);
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "out");
    assert_eq!(String::from_utf8_lossy(&output.stderr).trim(), "err");
}

#[test]
fn a_child_that_waits_for_input_gets_none() {
    // `set /p` asks a question. With nothing to read it gives up at once.
    let output = run_to_end(&shell("set /p answer=& echo done")).unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "done");
}

#[test]
fn the_child_starts_in_the_folder_that_was_asked() {
    let scratch = Scratch::new("process-directory");
    let folder = scratch.path().to_owned();
    let output = run_to_end(&shell("cd").directory(&folder)).unwrap();
    let reported = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    assert_eq!(PathBuf::from(reported), folder);
}

#[test]
fn only_the_end_of_a_flood_of_output_is_kept() {
    let command = shell("for /l %i in (1,1,12000) do @echo 0123456789");
    let output = run_to_end(&command).unwrap();
    assert_eq!(output.code, 0);
    assert_eq!(output.stdout.len(), PROCESS_OUTPUT_MAX);
    assert!(output.stdout.ends_with(b"0123456789\r\n"));
}

#[test]
fn a_program_that_does_not_exist_is_a_failure() {
    let command = Command::new(system("notch-no-such-program.exe"));
    assert!(matches!(run_to_end(&command), Err(Failure::Failed(_))));
    // A zero inside an argument is refused before anything starts.
    let odd = Command::new(system("cmd.exe")).arg("zero\0inside");
    assert!(matches!(run_to_end(&odd), Err(Failure::Failed(_))));
}

#[test]
fn a_command_line_that_is_too_long_does_not_fit() {
    let short = shell("echo hi");
    assert!(short.fits());
    let long = shell(&"x".repeat(40_000));
    assert!(!long.fits());
}

/// A child that would stay alive far longer than any test waits.
fn sleeper() -> Command {
    let powershell = system(r"WindowsPowerShell\v1.0\powershell.exe");
    Command::new(powershell)
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-Command")
        .arg("Start-Sleep -Seconds 120")
}

#[test]
fn a_child_that_takes_too_long_is_stopped() {
    let started = Instant::now();
    let result = run(&sleeper(), SHORT, &AtomicBool::new(false), &mut || {});
    assert!(matches!(result, Err(Failure::TimedOut)));
    assert!(started.elapsed() < Duration::from_secs(30));
}

#[test]
fn the_tick_runs_while_the_child_is_busy() {
    let mut ticks = 0;
    let result = run(&sleeper(), SHORT, &AtomicBool::new(false), &mut || {
        ticks += 1
    });
    assert!(matches!(result, Err(Failure::TimedOut)));
    assert!(ticks > 0);
}

/// A handle to the process with this id, to see it end.
fn watch(process_id: u32) -> OwnedHandle {
    // SAFETY: opening a process by id has no preconditions.
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, process_id) }.unwrap();
    // SAFETY: the handle was just returned to us.
    unsafe { OwnedHandle::from_raw_handle(handle.0) }
}

#[test]
fn cancelling_ends_the_child_and_what_it_started() {
    let scratch = Scratch::new("process-cancel");
    let folder = scratch.path().to_owned();
    let powershell = system(r"WindowsPowerShell\v1.0\powershell.exe");
    // The interpreter is the child; PowerShell is started by it, writes
    // its own process id and then sleeps.
    let line = format!(
        "{} -NoProfile -NonInteractive -Command $PID;Start-Sleep 120 > pid.txt",
        powershell.display()
    );
    let command = shell(&line).directory(&folder);
    let cancel = Arc::new(AtomicBool::new(false));
    let worker = {
        let cancel = Arc::clone(&cancel);
        std::thread::spawn(move || run(&command, LONG, &cancel, &mut || {}))
    };

    let deadline = Instant::now() + LONG;
    let grandchild = loop {
        let text = std::fs::read_to_string(folder.join("pid.txt")).unwrap_or_default();
        if let Ok(process_id) = text.trim().parse::<u32>() {
            break watch(process_id);
        }
        assert!(Instant::now() < deadline, "the child never reported");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(!exited_within(&grandchild, Duration::ZERO));

    cancel.store(true, Ordering::Relaxed);
    assert!(matches!(worker.join().unwrap(), Err(Failure::Cancelled)));
    assert!(exited_within(&grandchild, Duration::from_secs(10)));
}

#[test]
fn the_tail_keeps_the_last_bytes() {
    let mut tail = Tail::default();
    for chunk in 0..100_u32 {
        tail.push(&vec![chunk as u8; 5_000]);
        assert!(tail.bytes.len() <= 2 * PROCESS_OUTPUT_MAX + 5_000);
    }
    let kept = tail.finish();
    assert_eq!(kept.len(), PROCESS_OUTPUT_MAX);
    assert_eq!(kept.last(), Some(&99));
    assert_eq!(Tail::default().finish(), Vec::<u8>::new());
}
