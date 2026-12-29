//! The app's own icons, read from the resources of the program file. The
//! build puts them there, see `build/resources.rs`.
//!
//! The logo shows in three places: on the program file in Explorer, in the
//! tray, and on ordinary windows such as the settings. The panel itself is
//! not one of them. It is a tool window without a taskbar button, so it
//! never gets these icons.

pub mod ids;

use windows::core::Result;

use crate::platform::icon::Icon;
use crate::platform::module::Module;
use crate::theme::brand::{LARGE_ICON, SMALL_ICON};

/// The resolution at which sizes are given, in dots per inch: 100%.
const BASE_DPI: u32 = 96;

// Explorer shows the icon with the lowest number on the program file, and
// that has to be the app icon. Checked when the app is built.
const _: () = assert!(ids::APP_ICON < ids::TRAY_LIGHT_ICON && ids::APP_ICON < ids::TRAY_DARK_ICON);

/// The colour of the taskbar that a tray icon sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taskbar {
    Light,
    Dark,
}

/// The two icons a window class takes.
pub struct ClassIcons {
    /// For Alt+Tab and the taskbar.
    pub large: Icon,
    /// For the title bar.
    pub small: Icon,
}

/// The app icon in both sizes of a window class, for a display with `dpi`.
pub fn class_icons(module: &Module, dpi: u32) -> Result<ClassIcons> {
    Ok(ClassIcons {
        large: Icon::load(module, ids::APP_ICON, large_side(dpi))?,
        small: Icon::load(module, ids::APP_ICON, small_side(dpi))?,
    })
}

/// The one-colour mark for the tray, in the ink that shows on `taskbar`,
/// for a display with `dpi`.
pub fn tray_icon(module: &Module, taskbar: Taskbar, dpi: u32) -> Result<Icon> {
    let id = match taskbar {
        Taskbar::Light => ids::TRAY_LIGHT_ICON,
        Taskbar::Dark => ids::TRAY_DARK_ICON,
    };
    Icon::load(module, id, small_side(dpi))
}

/// Side in pixels of a small icon on a display with `dpi`.
pub const fn small_side(dpi: u32) -> u32 {
    scaled(SMALL_ICON, dpi)
}

/// Side in pixels of a large icon on a display with `dpi`.
pub const fn large_side(dpi: u32) -> u32 {
    scaled(LARGE_ICON, dpi)
}

/// `side` at `dpi`, rounded to whole pixels.
const fn scaled(side: u32, dpi: u32) -> u32 {
    (side * dpi + BASE_DPI / 2) / BASE_DPI
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_sides_follow_the_scale_of_the_display() {
        let sides = |dpi| (small_side(dpi), large_side(dpi));
        assert_eq!(sides(96), (16, 32));
        assert_eq!(sides(120), (20, 40));
        assert_eq!(sides(144), (24, 48));
        assert_eq!(sides(192), (32, 64));
        assert_eq!(sides(288), (48, 96));
    }

    #[test]
    fn odd_scales_round_to_whole_pixels() {
        assert_eq!(small_side(168), 28);
        assert_eq!(small_side(100), 17);
    }
}
