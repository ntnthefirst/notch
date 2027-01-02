//! The option that one version of Notch starts the next one with.

use std::ffi::OsString;

use super::{CliError, Invocation};
use crate::updates::relay::{After, OPTION};

/// Applies that option. Returns `false` for any other.
pub(super) fn apply(
    option: &str,
    rest: &mut impl Iterator<Item = OsString>,
    invocation: &mut Invocation,
) -> Result<bool, CliError> {
    if option != OPTION {
        return Ok(false);
    }
    let value = rest.next();
    let value = value.ok_or_else(|| CliError::MissingValue(option.to_owned()))?;
    // A value that makes no sense is no reason not to run: then nobody
    // hears that this version does, and the older one comes back.
    invocation.after = value.to_str().and_then(After::parse);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::super::{Command, parse};
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Invocation, CliError> {
        parse(args.iter().map(OsString::from))
    }

    #[test]
    fn a_new_version_runs_the_panel_and_knows_who_started_it() {
        let value = "12-0123456789abcdef0123456789abcdef";
        let invocation = parse_strs(&["--after-update", value]).unwrap();
        assert_eq!(invocation.command, Command::Run);
        assert_eq!(invocation.after, After::parse(value));
        assert!(invocation.after.is_some());
        assert_eq!(parse_strs(&[]).unwrap().after, None);
    }

    #[test]
    fn a_value_that_makes_no_sense_is_as_none() {
        let odd = parse_strs(&["--after-update", "--mcp"]).unwrap();
        assert_eq!(odd.command, Command::Run);
        assert_eq!(odd.after, None);
        let missing = parse_strs(&["--after-update"]);
        let expected = CliError::MissingValue("--after-update".into());
        assert_eq!(missing.unwrap_err(), expected);
    }
}
