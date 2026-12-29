//! Command line parsing. Pure: it only looks at the arguments it is given.

use std::ffi::OsString;
#[cfg(feature = "dev")]
use std::path::PathBuf;

use crate::strings::{Lang, Text};

/// What the process was started to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Run the panel.
    Run,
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
}

/// The parsed command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub command: Command,
    /// Use this folder as an isolated profile instead of the user's own.
    #[cfg(feature = "dev")]
    pub test_profile: Option<PathBuf>,
    /// Let a test profile run on a desktop the user can see.
    #[cfg(feature = "dev")]
    pub allow_visible: bool,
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
        #[cfg(feature = "dev")]
        test_profile: None,
        #[cfg(feature = "dev")]
        allow_visible: false,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let option = arg.to_string_lossy().into_owned();
        if !apply(&option, &mut args, &mut invocation)? {
            return Err(CliError::UnknownOption(option));
        }
    }
    Ok(invocation)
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
        "--render" => invocation.command = Command::Dev(DevCommand::Render(value()?)),
        "--compare" => {
            let (from, to) = (value()?, value()?);
            invocation.command = Command::Dev(DevCommand::Compare { from, to });
        }
        "--logo" => invocation.command = Command::Dev(DevCommand::Logo(value()?)),
        "--report" => invocation.command = Command::Dev(DevCommand::Report(value()?)),
        "--idle" => invocation.command = Command::Dev(DevCommand::Idle),
        _ => return Ok(false),
    }
    Ok(true)
}

/// Applies one option. A release build has no options yet.
#[cfg(not(feature = "dev"))]
fn apply(
    _option: &str,
    _rest: &mut impl Iterator<Item = OsString>,
    _invocation: &mut Invocation,
) -> Result<bool, CliError> {
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Invocation, CliError> {
        parse(args.iter().map(OsString::from))
    }

    #[test]
    fn no_arguments_runs_the_panel() {
        let invocation = parse_strs(&[]).unwrap();
        assert_eq!(invocation.command, Command::Run);
    }

    #[test]
    fn unknown_options_are_reported_by_name() {
        let error = parse_strs(&["--nope"]).unwrap_err();
        assert_eq!(error, CliError::UnknownOption("--nope".into()));
        assert_eq!(error.sentence(Lang::Nl), "Onbekende optie: --nope");
        assert_eq!(error.sentence(Lang::En), "Unknown option: --nope");
    }

    #[cfg(not(feature = "dev"))]
    #[test]
    fn release_builds_do_not_know_the_test_profile() {
        let error = parse_strs(&["--test-profile", "x"]).unwrap_err();
        assert_eq!(error, CliError::UnknownOption("--test-profile".into()));
    }

    #[cfg(feature = "dev")]
    mod dev {
        use super::*;

        #[test]
        fn test_profile_takes_a_folder() {
            let invocation = parse_strs(&["--test-profile", "some dir"]).unwrap();
            assert_eq!(invocation.command, Command::Run);
            assert_eq!(invocation.test_profile, Some(PathBuf::from("some dir")));
        }

        #[test]
        fn render_takes_the_folder_for_the_images() {
            let invocation = parse_strs(&["--render", "target/scenes"]).unwrap();
            assert_eq!(
                invocation.command,
                Command::Dev(DevCommand::Render(PathBuf::from("target/scenes")))
            );
            assert_eq!(
                parse_strs(&["--render"]).unwrap_err(),
                CliError::MissingValue("--render".into())
            );
        }

        #[test]
        fn logo_takes_the_folder_to_write() {
            let invocation = parse_strs(&["--logo", "assets/logo"]).unwrap();
            assert_eq!(
                invocation.command,
                Command::Dev(DevCommand::Logo(PathBuf::from("assets/logo")))
            );
            assert_eq!(
                parse_strs(&["--logo"]).unwrap_err(),
                CliError::MissingValue("--logo".into())
            );
        }

        #[test]
        fn compare_takes_the_folder_to_read_and_the_folder_to_write() {
            let invocation = parse_strs(&["--compare", "drawings", "target/sheets"]).unwrap();
            assert_eq!(
                invocation.command,
                Command::Dev(DevCommand::Compare {
                    from: PathBuf::from("drawings"),
                    to: PathBuf::from("target/sheets"),
                })
            );
            assert_eq!(
                parse_strs(&["--compare", "drawings"]).unwrap_err(),
                CliError::MissingValue("--compare".into())
            );
        }

        #[test]
        fn report_takes_a_file_and_keeps_the_test_profile() {
            let invocation = parse_strs(&["--test-profile", "p", "--report", "r.txt"]).unwrap();
            assert_eq!(
                invocation.command,
                Command::Dev(DevCommand::Report(PathBuf::from("r.txt")))
            );
            assert_eq!(invocation.test_profile, Some(PathBuf::from("p")));
        }

        #[test]
        fn idle_is_a_command_without_a_value() {
            let invocation = parse_strs(&["--idle"]).unwrap();
            assert_eq!(invocation.command, Command::Dev(DevCommand::Idle));
        }

        #[test]
        fn a_test_profile_stays_hidden_unless_asked_otherwise() {
            let hidden = parse_strs(&["--test-profile", "p"]).unwrap();
            assert!(!hidden.allow_visible);
            let visible = parse_strs(&["--test-profile", "p", "--allow-visible"]).unwrap();
            assert!(visible.allow_visible);
            assert_eq!(visible.command, Command::Run);
        }

        #[test]
        fn the_last_command_wins() {
            let invocation = parse_strs(&["--idle", "--render", "out"]).unwrap();
            assert_eq!(
                invocation.command,
                Command::Dev(DevCommand::Render(PathBuf::from("out")))
            );
        }

        #[test]
        fn an_option_without_its_value_is_an_error() {
            let error = parse_strs(&["--test-profile"]).unwrap_err();
            assert_eq!(error, CliError::MissingValue("--test-profile".into()));
            assert_eq!(
                error.sentence(Lang::Nl),
                "Deze optie mist een waarde: --test-profile"
            );
        }
    }
}
