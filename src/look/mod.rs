//! Which look the panel is drawn with: as glass, or as the solid panel
//! that is just as finished; and light or dark.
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

use crate::settings::appearance::{Colours, Surface};
use crate::theme::Palette;
use crate::theme::glass::{GLASS, GLASS_LIGHT};
use crate::theme::palette::{DARK, LIGHT, SystemColors};

pub use watch::Watch;

/// The first build of Windows in which a program can ask, in a documented
/// way, for what lies behind its window with a blur over it.
pub const LEAST_BUILD: u32 = 22_000;

/// How the inside of the panel is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Glass over what lies behind the panel, blurred.
    Glass,
    /// Nothing shows through.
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
    if wanted && obstacle(facts, glass_failed).is_none() {
        Look::Glass
    } else {
        Look::Solid
    }
}

/// Why this PC shows no glass, whatever was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    /// Windows would not say enough.
    Unknown,
    TransparencyOff,
    BatterySaver,
    Contrast,
    Remote,
    OldWindows,
    /// Glass could not be made or was lost.
    Failed,
}

/// The first thing that stands in the way of glass, if anything does.
pub fn obstacle(facts: &Facts, glass_failed: bool) -> Option<Obstacle> {
    let old = facts.build.is_some_and(|build| build < LEAST_BUILD);
    let unknown =
        facts.transparency.is_none() || facts.battery_saver.is_none() || facts.build.is_none();
    [
        (old, Obstacle::OldWindows),
        (facts.high_contrast, Obstacle::Contrast),
        (facts.remote, Obstacle::Remote),
        (facts.transparency == Some(false), Obstacle::TransparencyOff),
        (facts.battery_saver == Some(true), Obstacle::BatterySaver),
        (unknown, Obstacle::Unknown),
        (glass_failed, Obstacle::Failed),
    ]
    .into_iter()
    .find_map(|(holds, why)| holds.then_some(why))
}

/// Knows the look of this moment. Glass that failed stays away until one
/// of the facts or the setting changes: trying again under the same
/// conditions would fail the same way, at every frame.
#[derive(Debug)]
pub struct Chooser {
    setting: Cell<Surface>,
    facts: Cell<Facts>,
    glass_failed: Cell<bool>,
    colours: Cell<Colours>,
    /// Whether Windows has apps look light.
    light_apps: Cell<bool>,
    /// The colours of the contrast theme that is on.
    contrast: Cell<Option<SystemColors>>,
}

impl Chooser {
    pub fn new(setting: Surface, facts: Facts) -> Self {
        Self {
            setting: Cell::new(setting),
            facts: Cell::new(facts),
            glass_failed: Cell::new(false),
            colours: Cell::new(Colours::Automatic),
            light_apps: Cell::new(false),
            contrast: Cell::new(None),
        }
    }

    pub fn look(&self) -> Look {
        choose(
            self.setting.get(),
            &self.facts.get(),
            self.glass_failed.get(),
        )
    }

    /// Why there is no glass on this PC at this moment.
    pub fn obstacle(&self) -> Option<Obstacle> {
        obstacle(&self.facts.get(), self.glass_failed.get())
    }

    /// The colours for the look of this moment. A contrast theme goes
    /// before everything.
    pub fn palette(&self) -> Palette {
        match self.contrast.get() {
            Some(theme) => Palette::high_contrast(&theme),
            None => {
                let light = self.colours.get().are_light(self.light_apps.get());
                self.look().palette(light)
            }
        }
    }

    /// Takes in which colours the user wants. Whoever calls this draws the
    /// panel again.
    pub fn set_colours(&self, colours: Colours) {
        self.colours.set(colours);
    }

    /// Takes in the colours of Windows: whether apps are to look light, and
    /// the contrast theme that is on. Says whether the panel has others
    /// because of it.
    pub fn set_windows_colours(&self, light_apps: bool, contrast: Option<SystemColors>) -> bool {
        let before = self.palette();
        self.light_apps.set(light_apps);
        self.contrast.set(contrast);
        self.palette() != before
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
    pub const fn palette(self, light: bool) -> Palette {
        match (self, light) {
            (Self::Glass, false) => GLASS,
            (Self::Glass, true) => GLASS_LIGHT,
            (Self::Solid, false) => DARK,
            (Self::Solid, true) => LIGHT,
        }
    }
}

#[cfg(test)]
mod tests;
