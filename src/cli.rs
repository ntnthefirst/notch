//! Command line parsing. Pure: it only looks at the arguments it is given.

use std::ffi::OsString;
#[cfg(feature = "dev")]
use std::path::PathBuf;

use crate::ai::hook::HookEvent;
use crate::shelf::targets::Target;
use crate::strings::{Lang, Text};
use crate::updates::relay::After;

mod files;
mod update;

pub use files::option_for;

const MCP: &str = "--mcp";
const HOOK: &str = "--hook";

/// What the process was started to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Run the panel.
    Run,
    /// Serve one of the user's AI tools as an MCP server on stdin and
    /// stdout.
    Mcp,
    /// Tell the panel about one moment in a session of an AI tool.
    Hook {
        event: HookEvent,
        /// What the tool had to say about it, when that came as an
        /// argument and not on stdin.
        payload: Option<String>,
    },
    /// Hand files to the running panel and exit: what the entries in the
    /// menu of Explorer start.
    Files {
        action: Target,
        files: Vec<OsString>,
    },
    /// Do one job of the dev tooling and exit. None of them shows a window.
    #[cfg(feature = "dev")]
    Dev(DevCommand),
}

#[cfg(feature = "dev")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DevCommand {
    /// Save every scene as a PNG in this folder.
    Render(PathBuf),
    /// Draw every SVG file of one folder side by side, and save the sheets
    /// in another.
    Compare { from: PathBuf, to: PathBuf },
    /// Make the icon files and the large picture of the logo again, in
    /// this folder.
    Logo(PathBuf),
    /// Write to this file where the instance runs and which names it
    /// claims, for the test harness to check.
    Report(PathBuf),
    /// Stay alive for a while and do nothing: a stand-in for a process
    /// that hangs, for the test harness to time out on.
    Idle,
    /// Open and close the panel many times on a hidden desktop and write
    /// to this file what that cost in memory, handles and drawing time.
    Stress(PathBuf),
    /// Run the panel on a hidden desktop, hidden and idle and as the small
    /// notch with music, for a minute each, and write to this file what
    /// that cost in processor time and memory, and how fast it started.
    IdleCost(PathBuf),
}

/// The parsed command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub command: Command,
    /// An older version started this one, to take over from it.
    pub after: Option<After>,
    /// Use this folder as an isolated profile instead of the user's own.
    #[cfg(feature = "dev")]
    pub test_profile: Option<PathBuf>,
    /// Let a test profile run on a desktop the user can see.
    #[cfg(feature = "dev")]
    pub allow_visible: bool,
    /// Install the version that an earlier look found, as the button does.
    #[cfg(feature = "dev")]
    pub update: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliError {
    UnknownOption(String),
    MissingValue(String),
}

impl CliError {
    /// A short sentence for the person who typed the command.
    pub fn sentence(&self, lang: Lang) -> String {
        let (text, option) = match self {
            Self::UnknownOption(option) => (Text::UnknownOption, option),
            Self::MissingValue(option) => (Text::MissingValue, option),
        };
        format!("{}: {option}", text.get(lang))
    }
}

/// Parses the arguments after the program name.
pub fn parse<I>(args: I) -> Result<Invocation, CliError>
where
    I: IntoIterator<Item = OsString>,
{
    let mut invocation = Invocation {
        command: Command::Run,
        after: None,
        #[cfg(feature = "dev")]
        test_profile: None,
        #[cfg(feature = "dev")]
        allow_visible: false,
        #[cfg(feature = "dev")]
        update: false,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let option = arg.to_string_lossy().into_owned();
        let known = apply_helper(&option, &mut args, &mut invocation)?
            || update::apply(&option, &mut args, &mut invocation)?
            || files::apply(&option, &mut args, &mut invocation)?
            || apply(&option, &mut args, &mut invocation)?;
        if !known {
            return Err(CliError::UnknownOption(option));
        }
    }
    Ok(invocation)
}

/// Whether these arguments start a hook. A hook runs in the middle of
/// another program's work, so whatever is wrong with it has to stay
/// silent; the caller needs to know that before anything is parsed.
pub fn is_hook(args: &[OsString]) -> bool {
    args.iter().any(|arg| arg.as_os_str() == HOOK)
}

/// Applies an option that starts a helper process for an AI tool. Returns
/// `false` when the option is not one of those.
fn apply_helper(
    option: &str,
    rest: &mut impl Iterator<Item = OsString>,
    invocation: &mut Invocation,
) -> Result<bool, CliError> {
    match option {
        MCP => invocation.command = Command::Mcp,
        HOOK => {
            let word = rest
                .next()
                .ok_or_else(|| CliError::MissingValue(option.to_owned()))?;
            let word = word.to_string_lossy();
            let event = HookEvent::from_code(&word)
                .ok_or_else(|| CliError::UnknownOption(format!("{option} {word}")))?;
            // Only Codex hands its payload over as one more argument.
            let payload = if event.payload_is_argument() {
                rest.next().map(|text| text.to_string_lossy().into_owned())
            } else {
                None
            };
            invocation.command = Command::Hook { event, payload };
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// Applies one option. Returns `false` when the option is not known. When
/// several commands are given, the last one is the one that runs.
#[cfg(feature = "dev")]
fn apply(
    option: &str,
    rest: &mut impl Iterator<Item = OsString>,
    invocation: &mut Invocation,
) -> Result<bool, CliError> {
    let mut value = || {
        rest.next()
            .map(PathBuf::from)
            .ok_or_else(|| CliError::MissingValue(option.to_owned()))
    };
    match option {
        "--test-profile" => invocation.test_profile = Some(value()?),
        "--allow-visible" => invocation.allow_visible = true,
        "--update" => invocation.update = true,
        "--render" => invocation.command = Command::Dev(DevCommand::Render(value()?)),
        "--compare" => {
            let (from, to) = (value()?, value()?);
            invocation.command = Command::Dev(DevCommand::Compare { from, to });
        }
        "--logo" => invocation.command = Command::Dev(DevCommand::Logo(value()?)),
        "--report" => invocation.command = Command::Dev(DevCommand::Report(value()?)),
        "--idle" => invocation.command = Command::Dev(DevCommand::Idle),
        "--stress" => invocation.command = Command::Dev(DevCommand::Stress(value()?)),
        "--idle-cost" => invocation.command = Command::Dev(DevCommand::IdleCost(value()?)),
        _ => return Ok(false),
    }
    Ok(true)
}

/// Applies one option. A release build has none besides the helpers.
#[cfg(not(feature = "dev"))]
fn apply(
    _option: &str,
    _rest: &mut impl Iterator<Item = OsString>,
    _invocation: &mut Invocation,
) -> Result<bool, CliError> {
    Ok(false)
}

#[cfg(test)]
mod tests;
