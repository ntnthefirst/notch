//! The options that hand files to the running panel.
//!
//! `--keep`, `--convert` and `--send` each take every argument after them
//! as a file, also one that looks like an option: a file may be called
//! `--mcp`. So any other option goes in front of them.

use std::ffi::OsString;

use super::{CliError, Command, Invocation};
use crate::shelf::targets::Target;

/// The option that asks for `action`. The entries in the menu of Explorer
/// are written with these, so an old entry keeps working only as long as
/// they stay the same.
pub const fn option_for(action: Target) -> &'static str {
    match action {
        Target::Keep => "--keep",
        Target::Convert => "--convert",
        Target::Phone => "--send",
    }
}

/// Applies one of the three options, with the rest of the line as its
/// files. Returns `false` when the option is not one of them.
pub(super) fn apply(
    option: &str,
    rest: &mut impl Iterator<Item = OsString>,
    invocation: &mut Invocation,
) -> Result<bool, CliError> {
    let Some(action) = Target::ALL
        .into_iter()
        .find(|action| option_for(*action) == option)
    else {
        return Ok(false);
    };
    let files: Vec<OsString> = rest.collect();
    if files.is_empty() {
        return Err(CliError::MissingValue(option.to_owned()));
    }
    invocation.command = Command::Files { action, files };
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Invocation, CliError> {
        parse(args.iter().map(OsString::from))
    }

    fn files(names: &[&str]) -> Vec<OsString> {
        names.iter().map(OsString::from).collect()
    }

    #[test]
    fn each_option_hands_its_files_over_for_its_own_action() {
        for (option, action) in [
            ("--keep", Target::Keep),
            ("--convert", Target::Convert),
            ("--send", Target::Phone),
        ] {
            assert_eq!(option_for(action), option);
            let invocation = parse_strs(&[option, r"C:\a b.txt", "c.png"]).unwrap();
            let expected = Command::Files {
                action,
                files: files(&[r"C:\a b.txt", "c.png"]),
            };
            assert_eq!(invocation.command, expected);
        }
    }

    #[test]
    fn everything_after_the_option_is_a_file_whatever_it_looks_like() {
        let invocation = parse_strs(&["--keep", "--mcp", "--convert", "-x", ""]).unwrap();
        let expected = Command::Files {
            action: Target::Keep,
            files: files(&["--mcp", "--convert", "-x", ""]),
        };
        assert_eq!(invocation.command, expected);
    }

    #[test]
    fn a_name_that_is_not_text_stays_as_it_was_given() {
        use std::os::windows::ffi::OsStringExt;
        let odd = OsString::from_wide(&[0x0043, 0x003A, 0x005C, 0xD800]);
        let invocation = parse([OsString::from("--send"), odd.clone()]).unwrap();
        let expected = Command::Files {
            action: Target::Phone,
            files: vec![odd],
        };
        assert_eq!(invocation.command, expected);
    }

    #[test]
    fn an_option_without_files_is_missing_its_value() {
        for option in ["--keep", "--convert", "--send"] {
            assert_eq!(
                parse_strs(&[option]),
                Err(CliError::MissingValue(option.to_owned()))
            );
        }
    }

    #[cfg(feature = "dev")]
    #[test]
    fn a_test_profile_goes_in_front_of_the_files() {
        let invocation = parse_strs(&["--test-profile", "p", "--keep", "a.txt"]).unwrap();
        assert_eq!(invocation.test_profile, Some("p".into()));
        let expected = Command::Files {
            action: Target::Keep,
            files: files(&["a.txt"]),
        };
        assert_eq!(invocation.command, expected);
    }
}
