//! Passing the app on to its new version, and getting it back when that
//! does not run.
//!
//! The version that runs has let go of everything by now: its notes and
//! settings are written, its panel, its icon and its claim on the profile
//! are gone. It starts the program that took its place, with an option that
//! says who started it, and waits. The new version sets an event once it
//! has run for a moment. Then the old one ends, and the new one removes its
//! file. Without that report in time the new one is stopped, the files go
//! back and the app goes on here.
//!
//! The option and the event are what an older version expects of every
//! newer one, so they stay as they are.

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use super::place::{self, Placed};
use crate::hex;
use crate::platform::event::Event;
use crate::platform::process::{self, Command, First};
use crate::platform::random;
use crate::theme::updates::{LEAVE_WAIT, STOP_WAIT};

/// The option that starts a new version after an update. Its value is an
/// [`After`].
pub const OPTION: &str = "--after-update";

const EVENT: &str = "Local\\Notch.Updated.";
const TOKEN_BYTES: usize = 16;

/// What a new version knows of the one that started it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct After {
    /// The id of its process.
    old: u32,
    /// What the name of the event ends with.
    token: String,
}

impl After {
    fn this() -> windows::core::Result<Self> {
        let mut token = [0_u8; TOKEN_BYTES];
        random::fill(&mut token)?;
        Ok(Self {
            old: process::own_id(),
            token: hex::encode(&token),
        })
    }

    /// Reads the value of [`OPTION`].
    pub fn parse(text: &str) -> Option<Self> {
        let (old, token) = text.split_once('-')?;
        if !old.bytes().all(|byte| byte.is_ascii_digit()) || token.len() != 2 * TOKEN_BYTES {
            return None;
        }
        hex::decode(token, token.len())?;
        Some(Self {
            old: old.parse().ok()?,
            token: token.to_owned(),
        })
    }

    fn value(&self) -> String {
        format!("{}-{}", self.old, self.token)
    }

    fn event(&self) -> String {
        format!("{EVENT}{}", self.token)
    }

    /// Tells the old version that this one runs.
    pub fn report(&self) {
        // Without the event there is nobody left to tell.
        let _ = Event::open(&self.event()).and_then(|event| event.set());
    }

    /// Waits for the old version to end, and removes its file. When it
    /// does not end, or a helper still runs from that file, a later start
    /// does it.
    pub fn see_off(&self, program: &Path) {
        process::gone_within(self.old, LEAVE_WAIT);
        place::tidy(program);
    }
}

/// Starts the program that was put in place, with `args` in front, and says
/// whether it reported in time that it runs. One that did not is stopped.
pub fn hand_over(placed: &Placed, args: &[OsString], wait: Duration) -> bool {
    start(placed.program(), args, wait).unwrap_or(false)
}

fn start(program: &Path, args: &[OsString], wait: Duration) -> windows::core::Result<bool> {
    let after = After::this()?;
    let event = Event::named(&after.event())?;
    let command = args.iter().fold(Command::new(program), Command::arg);
    let started = command.arg(OPTION).arg(after.value()).start_apart()?;
    if started.first_of(&event, wait) == First::Event {
        return Ok(true);
    }
    started.stop(STOP_WAIT);
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::folders;

    #[test]
    fn the_value_of_the_option_comes_back() {
        let after = After::this().unwrap();
        assert_eq!(After::parse(&after.value()), Some(after.clone()));
        assert_eq!(after.old, std::process::id());
        let token = "0123456789abcdef0123456789abcdef";
        for other in [
            String::new(),
            "12".to_owned(),
            format!("-{token}"),
            format!("+1-{token}"),
            format!("x-{token}"),
            format!("99999999999-{token}"),
            format!("12-{}", &token[1..]),
            format!("12-{}g", &token[1..]),
            format!("12-{token}0"),
        ] {
            assert_eq!(After::parse(&other), None, "{other}");
        }
    }

    #[test]
    fn a_report_reaches_whoever_waits_for_it() {
        let after = After::this().unwrap();
        // Nobody waits: nothing happens.
        after.report();
        let event = Event::named(&after.event()).unwrap();
        after.report();
        let set = crate::platform::event::wait_any(&[&event], Some(0)).unwrap();
        assert_eq!(set, crate::platform::event::Woken::By(0));
    }

    #[test]
    fn a_program_that_ends_or_hangs_or_is_missing_did_not_take_over() {
        let system = folders::system().unwrap();
        let long = Duration::from_secs(60);
        let words = |words: &[&str]| words.iter().map(OsString::from).collect::<Vec<_>>();
        // It does not know the option and ends.
        let ends = start(&system.join("ping.exe"), &[], long);
        assert!(!ends.unwrap());
        // It takes the option as something to look for, and waits.
        let hangs = words(&["-n", "30", "127.0.0.1"]);
        let hangs = start(&system.join("ping.exe"), &hangs, Duration::from_millis(300));
        assert!(!hangs.unwrap());
        assert!(start(&system.join("no such.exe"), &[], long).is_err());
    }
}
