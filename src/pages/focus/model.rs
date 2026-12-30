//! What the focus page is lent and what it asks for, as plain data.

use std::collections::HashMap;
use std::fmt;

use crate::focus::{Nudge, Summary};
use crate::system::battery::Battery;
use crate::system::brightness::{Percent, Screen};
use crate::system::launcher::Catalog;
use crate::system::quick::{Action, Quick};

/// What a focus session says besides its running model.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FocusBoard {
    /// How the session that ended last went, until it is dismissed.
    pub summary: Option<Summary>,
    /// The hint that a distracting app has been in front for a while.
    pub nudge: Option<Nudge>,
}

/// The installed apps, as far as they are known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Apps {
    #[default]
    Loading,
    Ready(Catalog),
    /// They could not be listed, in one sentence.
    Failed(String),
}

/// Everything the system view shows. What the PC does not have is simply
/// not here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemBoard {
    /// `None` on a PC without a battery.
    pub battery: Option<Battery>,
    pub saver: bool,
    /// Every screen in the order the dimmer lists them.
    pub screens: Vec<Screen>,
    /// `None` on a PC without a microphone.
    pub microphone_muted: Option<bool>,
    pub apps: Apps,
    /// How often the app with an id was opened lately.
    pub launches: HashMap<String, u32>,
    /// The quick actions for the window in front.
    pub quick: Vec<Quick>,
    /// Why a level could not be read or set.
    pub level_note: Option<String>,
    /// Why an app did not open.
    pub launch_note: Option<String>,
    /// Why a quick action has nothing to work on.
    pub quick_note: Option<String>,
}

/// The id Windows opens an app by.
#[derive(Clone, PartialEq, Eq)]
pub struct AppId(pub String);

/// Leaves the id out: it can hold a folder of the user.
impl fmt::Debug for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AppId(..)")
    }
}

/// What the focus page asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum FocusEffect {
    /// Start a session of this length.
    Start(u64),
    Pause,
    Resume,
    Extend,
    /// End the session now and show how it went.
    Stop,
    /// Put the summary away.
    Dismiss,
    StartTimer(u64),
    PauseTimer,
    ResumeTimer,
    StopTimer,
    /// Set the screen at this place in the list.
    SetBrightness {
        screen: usize,
        percent: Percent,
    },
    Open(AppId),
    /// Carry out a quick action for the window in front.
    Quick(Action),
}
