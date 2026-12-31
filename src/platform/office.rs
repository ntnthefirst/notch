//! The Office on this PC: whether it is there, which of its processes
//! are ours, and what it means when it fails. Driving a program of it is
//! in [`instance`], asking the one of the user for its document in
//! [`in_front`].

use std::path::PathBuf;

use windows::Win32::System::Com::CLSIDFromProgID;
use windows::core::{Error, GUID, HRESULT, HSTRING};

pub use self::in_front::{InFront, document_in_front};
pub use self::instance::Instance;
use super::dispatch::TURNED_AWAY;
use super::{process, registry_value, windows_list};

mod in_front;
mod instance;
#[cfg(test)]
mod tests;

/// A program of Office that can be driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    Word,
    Excel,
    PowerPoint,
}

impl Program {
    /// The name the program is registered under for automation.
    const fn name(self) -> &'static str {
        match self {
            Self::Word => "Word.Application",
            Self::Excel => "Excel.Application",
            Self::PowerPoint => "PowerPoint.Application",
        }
    }

    /// The class of the window the program shows its documents in.
    const fn window(self) -> &'static str {
        match self {
            Self::Word => "OpusApp",
            Self::Excel => "XLMAIN",
            Self::PowerPoint => "PPTFrameClass",
        }
    }
}

/// Where a program is registered.
struct Registered {
    class: GUID,
    /// The file name of the program, such as `WINWORD.EXE`.
    image: String,
}

/// Whether the program is installed. This reads the registry and looks
/// for the file; nothing is started.
pub fn installed(program: Program) -> bool {
    registered(program).is_some()
}

fn registered(program: Program) -> Option<Registered> {
    // SAFETY: the name is a null-terminated string that outlives the call.
    let class = unsafe { CLSIDFromProgID(&HSTRING::from(program.name())) }.ok()?;
    let key = format!("CLSID\\{{{class:?}}}\\LocalServer32");
    // An Office of 32 bits may be registered among the 32-bit classes.
    let command = registry_value::read_class_text(&key, "")
        .or_else(|| registry_value::read_class_text(&format!("WOW6432Node\\{key}"), ""))?;
    let server = server(&command)?;
    let image = server.file_name()?.to_str()?.to_owned();
    server.is_file().then_some(Registered { class, image })
}

/// The program in a registered command line, which may be quoted and
/// may be followed by switches.
fn server(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let path = match command.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next()?,
        None => {
            let end = command.to_ascii_lowercase().find(".exe")? + ".exe".len();
            command.get(..end)?
        }
    };
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// The processes that run the program now, whoever started them.
pub fn running(program: Program) -> Vec<u32> {
    registered(program).map_or_else(Vec::new, |known| process::running(&known.image))
}

/// Whose program answers after one was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Begun {
    /// The process, when it is certain that it was started for this.
    pub process: Option<u32>,
    /// The program ran already and is the user's.
    pub joined: bool,
}

/// Tells whose program it is from the processes that ran it before it
/// was asked for and those that run it now.
pub fn begun(program: Program, before: &[u32], now: &[u32]) -> Begun {
    let stayed = before.iter().any(|id| now.contains(id));
    let mut new = now.iter().copied().filter(|id| !before.contains(id));
    let first = new.next();
    // More than one new process: the user started one at the same
    // moment, and there is no telling which is whose.
    let only = first.filter(|_| new.next().is_none());
    let joined = match program {
        // Word and Excel start a process for everyone who asks.
        Program::Word | Program::Excel => first.is_none(),
        // PowerPoint is one process for all. A second one next to it
        // only hands over what it was asked and goes away again.
        Program::PowerPoint => stayed || only.is_none(),
    };
    Begun {
        process: only.filter(|_| !joined),
        joined,
    }
}

/// Ends the process of a program that hangs, and says whether it did.
/// `process` must come from [`begun`]: nothing else is ever ended. And
/// neither is that one once the user has something open in it.
pub fn end(program: Program, process: u32) -> bool {
    !is_used(program, process)
        && registered(program).is_some_and(|known| process::end(process, &known.image))
}

/// Whether the user works in a process that was started here. A document
/// that is double-clicked can land in a program that already runs, which
/// then shows its window. By itself it never does.
fn is_used(program: Program, process: u32) -> bool {
    windows_list::shows(process, program.window())
}

/// What kind of failure Office reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Office is busy or shows a question, and takes no calls.
    Busy,
    /// The document needs a password.
    Protected,
    Other,
}

/// Tells the failures apart that the user can do something about.
pub fn trouble(error: &Error) -> Trouble {
    /// Excel, while it is busy or shows a question.
    const IGNORED: HRESULT = HRESULT(0x800a_c472_u32 as i32);
    /// Word, for a password that is wrong.
    const WRONG_PASSWORD: HRESULT = HRESULT(0x800a_1520_u32 as i32);
    let code = error.code();
    if TURNED_AWAY.contains(&code) || code == IGNORED {
        Trouble::Busy
    } else if code == WRONG_PASSWORD {
        Trouble::Protected
    } else {
        Trouble::Other
    }
}
