//! Which look the panel is drawn with: as glass, or as the solid dark
//! panel that is just as finished.
//!
//! [`choose`] is the rule, and it is pure. [`Chooser`] remembers what the
//! rule was last told and whether glass failed since. [`Watch`] tells it
//! when Windows changes one of the facts.
//!
//! The drawing code asks the chooser at every frame. Whoever changes a fact
//! gets back whether the look changed, and then has the panel drawn anew.

#[cfg(feature = "dev")]
pub mod scenes;
#[cfg(feature = "dev")]
mod wall;
mod watch;

use std::cell::Cell;

use crate::settings::appearance::Surface;
use crate::theme::Palette;
use crate::theme::palette::{DARK, SystemColors};

pub use watch::Watch;

/// The first build of Windows in which a program can ask, in a documented
/// way, for what lies behind its window with a blur over it.
pub const LEAST_BUILD: u32 = 22_000;

/// How the inside of the panel is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Dark glass over what lies behind the panel, blurred.
    Glass,
    /// Solid black and grey.
    Solid,
}

/// What Windows says that matters to the look. A fact it would not tell is
/// `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    /// The switch for transparency effects in the settings of Windows.
    pub transparency: Option<bool>,
    pub battery_saver: Option<bool>,
    pub high_contrast: bool,
    /// The user sits at another PC and sees this one over the network.
    pub remote: bool,
    pub build: Option<u32>,
}

impl Facts {
    /// Nothing is known, so nothing speaks for glass.
    pub const UNKNOWN: Self = Self {
        transparency: None,
        battery_saver: None,
        high_contrast: false,
        remote: false,
        build: None,
    };

    /// Everything speaks for glass, whatever this PC is set to.
    #[cfg(any(test, feature = "dev"))]
    pub const IDEAL: Self = Self {
        transparency: Some(true),
        battery_saver: Some(false),
        high_contrast: false,
        remote: false,
        build: Some(LEAST_BUILD),
    };
}

/// The rule. Glass needs every fact on its side; a fact that is missing
/// counts against it. Someone who chose glass gets it on the same terms:
/// where Windows draws no blur there is no glass to choose.
pub fn choose(setting: Surface, facts: &Facts, glass_failed: bool) -> Look {
    let wanted = match setting {
        Surface::Automatic | Surface::Glass => true,
        Surface::Solid => false,
    };
    let possible = facts.transparency == Some(true)
        && facts.battery_saver == Some(false)
        && !facts.high_contrast
        && !facts.remote
        && facts.build.is_some_and(|build| build >= LEAST_BUILD);
    if wanted && possible && !glass_failed {
        Look::Glass
    } else {
        Look::Solid
    }
}

/// Knows the look of this moment. Glass that failed stays away until one
/// of the facts or the setting changes: trying again under the same
/// conditions would fail the same way, at every frame.
#[derive(Debug)]
pub struct Chooser {
    setting: Cell<Surface>,
    facts: Cell<Facts>,
    glass_failed: Cell<bool>,
}

impl Chooser {
    pub fn new(setting: Surface, facts: Facts) -> Self {
        Self {
            setting: Cell::new(setting),
            facts: Cell::new(facts),
            glass_failed: Cell::new(false),
        }
    }

    pub fn look(&self) -> Look {
        choose(
            self.setting.get(),
            &self.facts.get(),
            self.glass_failed.get(),
        )
    }

    /// The colours for the look of this moment. A contrast theme goes
    /// before everything.
    pub fn palette(&self, contrast: Option<&SystemColors>) -> Palette {
        match contrast {
            Some(theme) => Palette::high_contrast(theme),
            None => self.look().palette(),
        }
    }

    /// Takes in the setting. Says whether the look changed.
    pub fn set_setting(&self, setting: Surface) -> bool {
        self.change(|chooser| chooser.setting.replace(setting) != setting)
    }

    /// Takes in what Windows says. Says whether the look changed.
    pub fn set_facts(&self, facts: Facts) -> bool {
        self.change(|chooser| chooser.facts.replace(facts) != facts)
    }

    /// Glass could not be made or was lost.
    pub fn glass_failed(&self) {
        self.glass_failed.set(true);
    }

    fn change(&self, replace: impl FnOnce(&Self) -> bool) -> bool {
        let before = self.look();
        if replace(self) {
            self.glass_failed.set(false);
        }
        self.look() != before
    }
}

impl Look {
    /// The colours that go with this look, outside a contrast theme.
    pub const fn palette(self) -> Palette {
        match self {
            Self::Glass => crate::theme::glass::GLASS,
            Self::Solid => DARK,
        }
    }
}

#[cfg(test)]
mod tests;
