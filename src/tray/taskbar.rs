//! Which taskbar the icon sits on, read from the theme of Windows. Pure:
//! no Windows calls.

pub use crate::brand::Taskbar;

/// The taskbar for the setting in which Windows keeps its theme: 0 is
/// dark, anything else light. A Windows that does not have the setting has
/// a dark taskbar.
pub const fn from_setting(uses_light_theme: Option<u32>) -> Taskbar {
    match uses_light_theme {
        None | Some(0) => Taskbar::Dark,
        Some(_) => Taskbar::Light,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_setting_or_zero_means_a_dark_taskbar() {
        assert_eq!(from_setting(None), Taskbar::Dark);
        assert_eq!(from_setting(Some(0)), Taskbar::Dark);
    }

    #[test]
    fn any_other_number_means_a_light_taskbar() {
        assert_eq!(from_setting(Some(1)), Taskbar::Light);
        assert_eq!(from_setting(Some(7)), Taskbar::Light);
    }
}
