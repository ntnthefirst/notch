//! Process entry: reads the command line, picks the profile and runs.

pub mod ai;
pub mod calendar;
pub mod calls;
pub mod clipboard;
pub mod focus;
pub mod look;
pub mod mail;
pub mod media;
pub mod notes;
pub mod notifications;
pub mod parts;
pub mod requests;
pub mod running;
pub mod smart;
pub mod stage;
pub mod tray;
pub mod widgets;

use std::ffi::OsString;
use std::io::Write;
use std::thread;
use std::time::{Duration, Instant};

use crate::ai::hook;
use crate::cli::{self, Command, Invocation};
#[cfg(feature = "dev")]
use crate::dev;
use crate::handover;
use crate::mcp;
use crate::panel;
use crate::platform::{display, folders, instance, locale, window};
#[cfg(feature = "dev")]
use crate::profile::Kind;
use crate::profile::Profile;
use crate::settings::store;
use crate::storage::DataDir;
use crate::strings::{Lang, Text};
use crate::theme::panel::{SECOND_START_RETRY_MS, SECOND_START_WAIT_MS};
use running::{Parts, Running};

/// Exit code when all went well, and when something went wrong that has
/// no code of its own.
const EXIT_OK: u8 = 0;
const EXIT_FAILED: u8 = 1;
/// Exit code for a command line that could not be understood.
const EXIT_USAGE: u8 = 2;

/// Why the app could not do what it was started for.
#[derive(Debug)]
pub enum Failure {
    Usage(cli::CliError),
    /// A Windows call the app cannot run without has failed.
    Start(windows::core::Error),
    /// Files could not be handed to the running panel.
    Handover(handover::Failure),
    /// A dev command could not finish its job.
    #[cfg(feature = "dev")]
    Dev(std::io::Error),
    /// A test profile was started where the user could see it.
    #[cfg(feature = "dev")]
    Refused,
}

impl Failure {
    /// A short sentence for the user.
    pub fn sentence(&self, lang: Lang) -> String {
        match self {
            Self::Usage(error) => error.sentence(lang),
            Self::Start(error) => {
                format!("{} ({:#010x})", Text::StartFailed.get(lang), error.code().0)
            }
            Self::Handover(failure) => failure.text().get(lang).to_owned(),
            // Dev tooling speaks English only: it never reaches a user.
            #[cfg(feature = "dev")]
            Self::Dev(error) => format!("{}: {error}", dev::COMMAND_FAILED),
            #[cfg(feature = "dev")]
            Self::Refused => dev::guard::REFUSAL.to_owned(),
        }
    }

    fn exit_code(&self) -> u8 {
        match self {
            Self::Usage(_) => EXIT_USAGE,
            Self::Start(_) => EXIT_FAILED,
            Self::Handover(failure) => failure.exit_code(),
            #[cfg(feature = "dev")]
            Self::Dev(_) => EXIT_FAILED,
            #[cfg(feature = "dev")]
            Self::Refused => dev::guard::EXIT_REFUSED,
        }
    }
}

impl From<windows::core::Error> for Failure {
    fn from(error: windows::core::Error) -> Self {
        Self::Start(error)
    }
}

/// Runs the app and returns its exit code. By then it has let go of
/// everything it held.
pub fn main() -> u8 {
    // A dev build runs unattended, next to someone at work. Whatever goes
    // wrong in it, also before the command line is read, stays silent.
    #[cfg(feature = "dev")]
    dev::quiet_failures();
    // Before anything asks Windows about a monitor or makes a window.
    display::use_real_pixels();

    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // A hook runs in the middle of another program's work, which may read
    // its output and its exit code. Whatever goes wrong, it says nothing.
    let hook = cli::is_hook(&args);
    if hook {
        std::panic::set_hook(Box::new(|_| std::process::exit(0)));
    }
    let outcome = cli::parse(args).map_err(Failure::Usage).and_then(run);
    match outcome {
        Ok(()) => EXIT_OK,
        Err(_) if hook => EXIT_OK,
        Err(failure) => {
            // The app has no console of its own. This reaches whoever
            // started it with the output redirected, and nobody otherwise:
            // a wrong command line must never open a dialog.
            let lang = Lang::from_tags(&locale::preferred_ui_languages());
            let _ = writeln!(std::io::stderr(), "{}", failure.sentence(lang));
            failure.exit_code()
        }
    }
}

fn run(invocation: Invocation) -> Result<(), Failure> {
    let profile = profile_for(&invocation)?;
    match invocation.command {
        Command::Run => {
            #[cfg(feature = "dev")]
            if profile.kind() == Kind::Test {
                dev::guard::check(invocation.allow_visible).map_err(|_| Failure::Refused)?;
            }
            run_panel(&profile)
        }
        Command::Mcp => {
            mcp::run::run(&profile);
            Ok(())
        }
        Command::Hook { event, payload } => {
            hook::run(&profile, event, payload);
            Ok(())
        }
        // `handover::Failure::NoPanel` comes back when no panel runs, and
        // nothing was handed over then. This is where a helper would start
        // the panel and call again, once it may do that. Until then it
        // says so in one sentence and leaves with a code of its own.
        Command::Files { action, files } => {
            handover::run(&profile, action, &files).map_err(Failure::Handover)
        }
        #[cfg(feature = "dev")]
        Command::Dev(command) => dev::run(&command, &profile).map_err(Failure::Dev),
    }
}

fn profile_for(invocation: &Invocation) -> Result<Profile, Failure> {
    #[cfg(feature = "dev")]
    if let Some(dir) = &invocation.test_profile {
        return Ok(Profile::test(dir));
    }
    #[cfg(not(feature = "dev"))]
    let _ = invocation;
    Ok(Profile::user(&folders::local_app_data()?))
}

/// Runs the app until the window of the panel is closed. Everything it
/// holds is let go of on the way out: first all that was started for the
/// panel, then the claim on the profile.
fn run_panel(profile: &Profile) -> Result<(), Failure> {
    let instance::Claim::Held(_instance) = instance::claim(profile.mutex_name())? else {
        ask_the_running_instance(profile);
        return Ok(());
    };
    let loaded = store::load(&DataDir::new(profile.data_dir()));
    if let Some(note) = &loaded.note {
        // Nobody reads this unless the output is redirected, like every
        // other message of the app so far. The panel runs on the defaults.
        let lang = Lang::from_tags(&locale::preferred_ui_languages());
        let _ = writeln!(std::io::stderr(), "{}", store::note_sentence(note, lang));
    }
    let running = Running::start(profile, loaded.value.settings(), Parts::system()?)?;
    window::run_loop()?;
    drop(running);
    Ok(())
}

/// A second start does not open a second panel: it has the first one show
/// itself. That one may still be starting and have no window yet, so this
/// tries for a moment before it gives up.
fn ask_the_running_instance(profile: &Profile) {
    let deadline = Instant::now() + Duration::from_millis(SECOND_START_WAIT_MS);
    while !panel::reveal_running(profile.window_class()) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(SECOND_START_RETRY_MS));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_usage_failure_names_the_option() {
        let failure = Failure::Usage(cli::CliError::UnknownOption("--x".into()));
        assert_eq!(failure.sentence(Lang::En), "Unknown option: --x");
    }

    #[cfg(feature = "dev")]
    #[test]
    fn a_refused_test_profile_says_why_in_english_whatever_the_language() {
        assert_eq!(Failure::Refused.sentence(Lang::Nl), dev::guard::REFUSAL);
        assert_eq!(Failure::Refused.sentence(Lang::En), dev::guard::REFUSAL);
    }

    #[test]
    fn a_helper_without_a_panel_says_so_in_one_sentence() {
        let failure = Failure::Handover(handover::Failure::NoPanel);
        assert_eq!(
            failure.sentence(Lang::Nl),
            "Notch draait niet, start het eerst."
        );
        assert_eq!(
            failure.sentence(Lang::En),
            "Notch is not running, start it first."
        );
    }

    #[test]
    fn a_start_failure_carries_the_error_code() {
        let error = windows::core::Error::from_hresult(windows::core::HRESULT(-2147024891));
        let failure = Failure::Start(error);
        assert_eq!(
            failure.sentence(Lang::Nl),
            "Notch kon niet starten. (0x80070005)"
        );
    }
}
