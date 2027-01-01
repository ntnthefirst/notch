//! Reads from Windows what decides between glass and the solid look, and
//! between light and dark.

use windows::UI::ViewManagement::UISettings;
use windows::Wdk::System::SystemServices::RtlGetVersion;
use windows::Win32::System::SystemInformation::OSVERSIONINFOW;

use super::com;
use super::registry::Key;
use super::{accessibility, power, session};
use crate::look::Facts;
use crate::system::battery::Power;

/// Everything as it is right now. Quick, but not free: it is for when
/// Windows reports a change.
pub fn read() -> Facts {
    Facts {
        transparency: transparency(),
        battery_saver: power::read()
            .ok()
            .map(|reading| Power::from_reading(&reading).saver),
        high_contrast: accessibility::contrast_theme().is_some(),
        remote: session::is_remote(),
        build: build(),
    }
}

/// The switch for transparency effects.
fn transparency() -> Option<bool> {
    com::stay_loaded().ok()?;
    UISettings::new().ok()?.AdvancedEffectsEnabled().ok()
}

/// Whether apps are to look light: the choice Windows keeps under Colours.
/// Without an answer they are dark, as the panel is.
pub fn light_apps() -> bool {
    let themes = Key::open_user(r"Software\Microsoft\Windows\CurrentVersion\Themes");
    themes.is_ok_and(|key| key.dword("Personalize", "AppsUseLightTheme") == Some(1))
}

/// The build of Windows, as it is and not as an older one for the sake of
/// old programs, which is what other calls may answer.
fn build() -> Option<u32> {
    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure is valid for the write and says its own size.
    unsafe { RtlGetVersion(&mut version) }
        .is_ok()
        .then_some(version.dwBuildNumber)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_pc_answers_every_question() {
        let facts = read();
        assert!(facts.transparency.is_some());
        assert!(facts.battery_saver.is_some());
        // The project needs Windows 10, whose builds start here.
        assert!(facts.build.is_some_and(|build| build >= 10_240));
    }
}
