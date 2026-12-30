//! Files that reach the panel from outside: from the menu of Explorer or
//! from a command line.
//!
//! Explorer starts `notch.exe --keep <file>`, or `--convert` or `--send`.
//! That short helper checks the files ([`check`]), hands them to the
//! running panel over the pipe ([`send`]) and is gone, without showing
//! anything. [`run`] is all of that in one call.
//!
//! The panel takes them in an [`Inbox`]. Explorer starts one helper for
//! each selected file, so the inbox waits for a short quiet moment and
//! then gives the files of one selection to its callback as one
//! [`Incoming`]. The pages that act on it live elsewhere.

pub mod check;
mod collect;
mod inbox;
pub mod send;

pub use collect::{Collector, Full};
pub use inbox::{Inbox, NOT_WHOLE_PATHS, TOO_MANY};

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

use crate::ipc;
use crate::profile::Profile;
use crate::shelf::targets::{Action, Target};
use crate::strings::Text;

/// Exit code of a helper that found no panel to hand its files to.
pub const EXIT_NO_PANEL: u8 = 4;
/// Exit code of a helper whose files did not arrive or were turned down.
pub const EXIT_NOT_DELIVERED: u8 = 5;
/// Exit code of a helper that was given files it cannot hand over.
pub const EXIT_BAD_FILES: u8 = 6;

/// Files that arrived from outside, and what the user asked for them.
#[derive(Clone, PartialEq, Eq)]
pub struct Incoming {
    pub action: Target,
    pub files: Vec<PathBuf>,
}

impl Incoming {
    /// The same as a drop of these files on that target of the panel.
    pub fn into_action(self) -> Action {
        match self.action {
            Target::Keep => Action::Keep(self.files),
            Target::Convert => Action::Convert(self.files),
            Target::Phone => Action::SendToPhone(self.files),
        }
    }
}

// Paths can be private, so a debug print only counts them.
impl fmt::Debug for Incoming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Incoming({:?}, {})", self.action, self.files.len())
    }
}

/// Why a helper could not hand its files over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The files themselves will not do.
    Unfit(check::Unfit),
    /// No panel is running, and nothing was handed over. Whoever wants a
    /// helper to start the panel does it on this answer, and calls again.
    NoPanel,
    /// The panel did not get the files, or did not say that it did.
    Failed,
    /// The panel got the files and would not have them.
    Refused,
}

impl Failure {
    /// A short sentence for whoever started the helper.
    pub const fn text(self) -> Text {
        match self {
            Self::Unfit(unfit) => unfit.text(),
            Self::NoPanel => Text::HandoverNoPanel,
            Self::Failed => Text::HandoverFailed,
            Self::Refused => Text::HandoverRefused,
        }
    }

    /// What the helper exits with, so that a script can tell these apart.
    pub const fn exit_code(self) -> u8 {
        match self {
            Self::Unfit(_) => EXIT_BAD_FILES,
            Self::NoPanel => EXIT_NO_PANEL,
            Self::Failed | Self::Refused => EXIT_NOT_DELIVERED,
        }
    }
}

/// What a helper that was given files does: check them, hand them to the
/// panel of `profile` and come back. Shows nothing and starts nothing.
pub fn run(profile: &Profile, action: Target, given: &[OsString]) -> Result<(), Failure> {
    let files = check::files(given, check::is_there).map_err(Failure::Unfit)?;
    send::deliver(&ipc::endpoint(profile), action, &files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incoming_files_mean_what_a_drop_on_that_target_means() {
        let files = vec![PathBuf::from(r"C:\a.png"), PathBuf::from(r"C:\b.png")];
        let incoming = |action| Incoming {
            action,
            files: files.clone(),
        };
        assert_eq!(
            incoming(Target::Keep).into_action(),
            Action::Keep(files.clone())
        );
        assert_eq!(
            incoming(Target::Convert).into_action(),
            Action::Convert(files.clone())
        );
        assert_eq!(
            incoming(Target::Phone).into_action(),
            Action::SendToPhone(files.clone())
        );
    }

    #[test]
    fn a_debug_print_counts_the_files_and_names_none() {
        let incoming = Incoming {
            action: Target::Convert,
            files: vec![PathBuf::from(r"C:\Users\ada\geheim.pdf")],
        };
        assert_eq!(format!("{incoming:?}"), "Incoming(Convert, 1)");
    }

    #[test]
    fn every_failure_has_its_own_exit_code_apart_from_the_usual_ones() {
        let codes = [
            Failure::Unfit(check::Unfit::Missing).exit_code(),
            Failure::NoPanel.exit_code(),
            Failure::Failed.exit_code(),
        ];
        assert_eq!(codes, [EXIT_BAD_FILES, EXIT_NO_PANEL, EXIT_NOT_DELIVERED]);
        assert_eq!(Failure::Refused.exit_code(), EXIT_NOT_DELIVERED);
        // 0 is success, 1 a failed start, 2 a wrong command line and 3 a
        // test profile that was refused.
        assert!(codes.iter().all(|code| *code > 3));
        assert!(codes[0] != codes[1] && codes[1] != codes[2] && codes[0] != codes[2]);
    }
}
