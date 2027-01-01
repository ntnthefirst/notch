//! Runs the panel until it is closed, and passes the app on to a new
//! version when it ends for that. Should that one not run, then this one
//! is back in the same process, as if it had only been closed for a
//! moment.

use std::ffi::OsString;
use std::io::Write;
use std::thread;
use std::time::{Duration, Instant};

use super::Failure;
use super::running::{Parts, Running};
#[cfg(feature = "dev")]
use super::updates::UpdateAct;
use crate::panel;
use crate::platform::{instance, locale, window};
#[cfg(feature = "dev")]
use crate::profile::Kind;
use crate::profile::Profile;
use crate::settings::store;
use crate::storage::DataDir;
use crate::strings::Lang;
use crate::theme::panel::{SECOND_START_RETRY_MS, SECOND_START_WAIT_MS};
use crate::theme::updates::REPORT_WAIT;
use crate::updates::place::Placed;
use crate::updates::record::Record;
use crate::updates::relay::{self, After};

/// How the panel is started.
#[derive(Default)]
pub(super) struct Begin {
    /// Another version passed the app on to this one.
    pub(super) after: Option<After>,
    /// Press the button that installs the version that was found.
    #[cfg(feature = "dev")]
    pub(super) update: bool,
}

/// Runs the app until the window of the panel is closed. Everything it
/// holds is let go of on the way out: first all that was started for the
/// panel, then the claim on the profile.
pub(super) fn run(profile: &Profile, begin: Begin) -> Result<(), Failure> {
    let mut begin = Some(begin);
    loop {
        let instance::Claim::Held(claim) = instance::claim(profile.mutex_name())? else {
            somebody_else_runs(profile, begin);
            return Ok(());
        };
        let successor = round(profile, begin.take().unwrap_or_default())?;
        drop(claim);
        let Some(placed) = successor else {
            return Ok(());
        };
        if relay::hand_over(&placed, &arguments(profile), REPORT_WAIT) {
            return Ok(());
        }
        put_back(profile, placed);
    }
}

/// One time from start to end. Gives the version that is to take over.
fn round(profile: &Profile, begin: Begin) -> Result<Option<Placed>, Failure> {
    let loaded = store::load(&DataDir::new(profile.data_dir()));
    if let Some(note) = &loaded.note {
        // Nobody reads this unless the output is redirected, like every
        // other message of the app so far. The panel runs on the defaults.
        let lang = Lang::from_tags(&locale::preferred_ui_languages());
        let _ = writeln!(std::io::stderr(), "{}", store::note_sentence(note, lang));
    }
    let running = Running::start(profile, loaded.value.settings(), Parts::system()?)?;
    if let Some(after) = begin.after {
        running.stage().arrived(after);
    }
    #[cfg(feature = "dev")]
    if begin.update {
        running.stage().update(UpdateAct::Install);
    }
    window::run_loop()?;
    Ok(running.stage().take_successor())
}

/// A second start does not open a second panel: it has the first one show
/// itself. Not when nobody asked for the panel, as after an update that
/// the user started Notch in the middle of.
fn somebody_else_runs(profile: &Profile, begin: Option<Begin>) {
    match begin {
        Some(Begin { after: None, .. }) => ask_the_running_instance(profile),
        // It is a version that runs, and that is all the old one waits for.
        Some(Begin {
            after: Some(after), ..
        }) => after.report(),
        None => {}
    }
}

/// The running one may still be starting and have no window yet, so this
/// tries for a moment before it gives up.
fn ask_the_running_instance(profile: &Profile) {
    let deadline = Instant::now() + Duration::from_millis(SECOND_START_WAIT_MS);
    while !panel::reveal_running(profile.window_class()) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(SECOND_START_RETRY_MS));
    }
}

/// What the new version is started with to be the same app.
fn arguments(profile: &Profile) -> Vec<OsString> {
    #[cfg(feature = "dev")]
    if profile.kind() == Kind::Test {
        return vec!["--test-profile".into(), profile.data_dir().into()];
    }
    let _ = profile;
    Vec::new()
}

/// Takes the version away that did not run, and writes that down for the
/// settings to tell.
fn put_back(profile: &Profile, placed: Placed) {
    let data = DataDir::new(profile.data_dir());
    let mut record = Record::load(&data);
    record.fell_back = record.newer.as_ref().map(|newer| newer.version);
    record.misplaced = !placed.undo();
    record.save(&data);
}
