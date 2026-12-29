//! Asks the screens of this PC for their brightness, and sets it.
//!
//! Two documented routes, and no other: the brightness requests of the
//! built-in panel's driver, and the physical monitor functions, which talk
//! to a plugged-in monitor over DDC/CI.
//!
//! A monitor answers over its cable in tens of milliseconds, sometimes
//! more. [`Screens::open`], [`Screens::refresh`] and [`Screens::set`]
//! therefore belong on a worker thread; [`Screens::list`] costs nothing.
//! Nothing here runs by itself. Brightness is read when asked for and set
//! only through [`Screens::set`], which is for a user's own action.

mod monitors;
mod panel;

use monitors::Monitor;
use panel::Panel;

use crate::system::brightness::{Kind, Percent, Refusal, Role, Screen, Slot, slot};

/// The screens that were connected when this was opened, with the handles
/// needed to dim them. Open a new one when Windows reports that the
/// displays changed; dropping the old one releases its handles.
pub struct Screens {
    /// The PC has a panel of its own, whether or not it can be dimmed.
    has_built_in: bool,
    panel: Option<Panel>,
    monitors: Vec<Monitor>,
}

impl Screens {
    /// Finds the screens and reads each one's brightness once. Never
    /// fails: no screen that can be dimmed is an answer like any other.
    pub fn open() -> Self {
        let panel = Panel::open();
        let (roles, monitors) = monitors::find();
        Self {
            has_built_in: panel.is_some() || roles.contains(&Role::BuiltIn),
            panel,
            monitors,
        }
    }

    /// The screens as they stood at the last reading: the built-in one
    /// first, then the plugged-in ones.
    pub fn list(&self) -> Vec<Screen> {
        let built_in = self.has_built_in.then(|| Screen {
            kind: Kind::BuiltIn,
            name: String::new(),
            brightness: self
                .panel
                .as_ref()
                .map_or(Err(Refusal::NotSupported), Panel::level),
        });
        let external = self.monitors.iter().map(|monitor| Screen {
            kind: Kind::External,
            name: monitor.name().to_owned(),
            brightness: monitor.level(),
        });
        built_in.into_iter().chain(external).collect()
    }

    /// Reads every brightness again, for when it may have been changed
    /// with the buttons on a monitor or the keys of a laptop.
    pub fn refresh(&mut self) {
        if let Some(panel) = &mut self.panel {
            panel.refresh();
        }
        for monitor in &mut self.monitors {
            monitor.refresh();
        }
    }

    /// Sets the brightness of the screen at `index` in [`Self::list`] and
    /// returns where it landed, which is the nearest value the screen
    /// supports. Call this only for something the user did.
    pub fn set(&mut self, index: usize, wanted: Percent) -> Result<Percent, Refusal> {
        match slot(self.has_built_in, self.monitors.len(), index) {
            Some(Slot::BuiltIn) => self
                .panel
                .as_mut()
                .ok_or(Refusal::NotSupported)?
                .set(wanted),
            Some(Slot::External(at)) => self
                .monitors
                .get_mut(at)
                .ok_or(Refusal::NotSupported)?
                .set(wanted),
            None => Err(Refusal::NotSupported),
        }
    }
}

/// The text of a fixed-size, null-terminated field Windows filled.
fn text(wide: &[u16]) -> String {
    let end = wide
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    // These tests only ever read. Nothing in them may call `Screens::set`.

    #[test]
    fn the_screens_of_this_pc_can_be_listed_whatever_they_are() {
        // A PC without any screen that can be dimmed, a remote session
        // without a monitor: every outcome is fine, as long as it is sane.
        let mut screens = Screens::open();
        let first = screens.list();
        for screen in &first {
            if let Ok(level) = screen.brightness {
                assert!(level <= Percent::MAX);
            }
        }
        let built_in = first.iter().filter(|s| s.kind == Kind::BuiltIn).count();
        assert!(built_in <= 1);
        assert!(first.iter().skip(1).all(|s| s.kind == Kind::External));

        screens.refresh();
        let again = screens.list();
        assert_eq!(again.len(), first.len());
        for (before, after) in first.iter().zip(&again) {
            assert_eq!(before.kind, after.kind);
            assert_eq!(before.name, after.name);
            assert_eq!(before.brightness.is_ok(), after.brightness.is_ok());
        }
    }

    #[test]
    fn a_wide_field_ends_at_its_first_null() {
        let field: Vec<u16> = "DELL\0junk".encode_utf16().collect();
        assert_eq!(text(&field), "DELL");
        let full: Vec<u16> = "full".encode_utf16().collect();
        assert_eq!(text(&full), "full");
        assert_eq!(text(&[]), "");
        assert_eq!(text(&[0, 65]), "");
    }
}
