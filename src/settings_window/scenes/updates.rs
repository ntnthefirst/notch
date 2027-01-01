//! How it can stand with a newer version, for the pictures and the tests.

use crate::app::updates::{Looked, Stage, UpdateView};
use crate::calendar::date::{Date, DateTime, Time};
use crate::settings_window::Model;
use crate::updates::record::Newer;
use crate::updates::{Trouble, Version, notes};

/// What a release says, as it is written on GitHub.
const NOTES: &str = "## New\r\n\r\n\
    - **Mail**: read your inbox on a page of its own.\r\n\
    - The calendar page shows a [whole week](https://example.com/week).\r\n\r\n\
    ## Better\r\n\r\n\
    - Dragging files out of the tray works in more programs, also in those \
    that only take one file at a time.\r\n\
    - Starting takes less time.\r\n";

#[derive(Clone, Copy, Debug)]
pub(super) enum Updates {
    Looking,
    Current,
    /// The last look is days ago, and there is no look by itself.
    Off,
    Newer,
    /// It says nothing about what is new, and was looked for again.
    Bare,
    ByHand,
    Fetching,
    Restarting,
    Offline,
    Unreadable,
    NoAccess,
    FellBack,
    Misplaced,
}

impl Updates {
    #[cfg(test)]
    pub(super) const ALL: [Self; 13] = [
        Self::Looking,
        Self::Current,
        Self::Off,
        Self::Newer,
        Self::Bare,
        Self::ByHand,
        Self::Fetching,
        Self::Restarting,
        Self::Offline,
        Self::Unreadable,
        Self::NoAccess,
        Self::FellBack,
        Self::Misplaced,
    ];

    pub(super) fn set(self, model: &mut Model) {
        let version = Version::parse("99.1.0");
        let newer = version.map(|version| Newer {
            version,
            notes: notes::plain(NOTES),
            installable: true,
        });
        let fell_back = version.map(Trouble::FellBack);
        let with = |stage, trouble| UpdateView {
            stage,
            newer: newer.clone(),
            trouble,
            looked: looked(true),
        };
        let without = |stage, trouble, looked| UpdateView {
            stage,
            newer: None,
            trouble,
            looked,
        };
        model.settings.updates.automatic = !matches!(self, Self::Off);
        model.updates = match self {
            Self::Looking => without(Stage::Looking, None, looked(true)),
            Self::Current => without(Stage::Idle, None, looked(true)),
            Self::Off => without(Stage::Idle, None, looked(false)),
            Self::Newer => with(Stage::Idle, None),
            Self::Bare => with(Stage::Looking, None),
            Self::ByHand => with(Stage::Idle, None),
            Self::Fetching => with(Stage::Fetching(34), None),
            Self::Restarting => with(Stage::Restarting, None),
            Self::Offline => without(Stage::Idle, Some(Trouble::Offline), looked(true)),
            Self::Unreadable => without(Stage::Idle, Some(Trouble::NoRelease), None),
            Self::NoAccess => with(Stage::Idle, Some(Trouble::NoAccess)),
            Self::FellBack => with(Stage::Idle, fell_back),
            Self::Misplaced => with(Stage::Idle, Some(Trouble::Misplaced)),
        };
        if let Some(newer) = &mut model.updates.newer {
            newer.installable = !matches!(self, Self::ByHand);
            if matches!(self, Self::Bare) {
                newer.notes.clear();
            }
        }
    }
}

/// Five past two in the afternoon, today or on a day before.
fn looked(today: bool) -> Option<Looked> {
    let date = Date::new(2026, 9, 24)?;
    let at = DateTime::new(date, Time::new(14, 5, 0)?);
    Some(Looked { at, today })
}
