//! What the user set in Windows to make things easier to see and to use:
//! larger text, a contrast theme, a caret that does not blink, more time
//! for a double click. Everything here only reads.

use std::ffi::c_void;

use windows::Win32::Graphics::Gdi::{
    COLOR_BTNFACE, COLOR_BTNTEXT, COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT,
    COLOR_HOTLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor, SYS_COLOR_INDEX,
};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCaretBlinkTime, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SystemParametersInfoW,
};

use super::registry::Key;
use crate::theme::Color;
use crate::theme::palette::SystemColors;
use crate::theme::typography::{TEXT_SCALE_MAX, TEXT_SCALE_MIN};

/// Where Windows keeps the text size chosen under Accessibility.
const ACCESSIBILITY_KEY: &str = r"Software\Microsoft";
const ACCESSIBILITY_SUBKEY: &str = "Accessibility";
const TEXT_SCALE_VALUE: &str = "TextScaleFactor";

/// What `GetCaretBlinkTime` answers when the caret is set not to blink.
const NEVER: u32 = u32::MAX;

/// The text size setting as a factor: 1.0 for 100%, up to 2.25. It is 1.0
/// when the user never changed it.
pub fn text_scale() -> f32 {
    let percent = Key::open_user(ACCESSIBILITY_KEY)
        .ok()
        .and_then(|key| key.dword(ACCESSIBILITY_SUBKEY, TEXT_SCALE_VALUE));
    text_scale_from(percent)
}

fn text_scale_from(percent: Option<u32>) -> f32 {
    match percent {
        // A percentage is far inside what a float holds exactly.
        Some(percent) => (percent as f32 / 100.0).clamp(TEXT_SCALE_MIN, TEXT_SCALE_MAX),
        None => TEXT_SCALE_MIN,
    }
}

/// The colours of the contrast theme, when one is on.
pub fn contrast_theme() -> Option<SystemColors> {
    let mut state = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: this setting is read into a HIGHCONTRASTW whose size is
    // filled in, which `state` is, and the pointer is valid for the write.
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            state.cbSize,
            Some((&raw mut state).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .ok()?;
    state
        .dwFlags
        .contains(HCF_HIGHCONTRASTON)
        .then(system_colors)
}

/// The colours Windows currently gives the roles of a contrast theme.
/// Without such a theme they are the classic defaults.
pub fn system_colors() -> SystemColors {
    SystemColors {
        window: system_color(COLOR_WINDOW),
        window_text: system_color(COLOR_WINDOWTEXT),
        hotlight: system_color(COLOR_HOTLIGHT),
        gray_text: system_color(COLOR_GRAYTEXT),
        highlight: system_color(COLOR_HIGHLIGHT),
        highlight_text: system_color(COLOR_HIGHLIGHTTEXT),
        button_face: system_color(COLOR_BTNFACE),
        button_text: system_color(COLOR_BTNTEXT),
    }
}

fn system_color(index: SYS_COLOR_INDEX) -> Color {
    // SAFETY: the call has no preconditions; an index Windows does not
    // know gives black.
    from_colorref(unsafe { GetSysColor(index) })
}

/// A colour as Windows packs it: red in the lowest byte, then green, then
/// blue.
fn from_colorref(packed: u32) -> Color {
    let [red, green, blue, _] = packed.to_le_bytes();
    Color::rgb(red, green, blue)
}

/// How long the caret is on, and then off, in seconds. `None` when the user
/// turned blinking off.
pub fn caret_blink() -> Option<f32> {
    // SAFETY: the call has no preconditions.
    caret_blink_from(unsafe { GetCaretBlinkTime() })
}

fn caret_blink_from(milliseconds: u32) -> Option<f32> {
    // Zero means the call failed; then the default of the app is as good
    // as any.
    match milliseconds {
        NEVER => None,
        0 => Some(crate::theme::kit::CARET_BLINK),
        some => Some(some as f32 / 1000.0),
    }
}

/// The longest time between the two presses of a double click, in
/// seconds.
pub fn double_click() -> f32 {
    // SAFETY: the call has no preconditions.
    let milliseconds = unsafe { GetDoubleClickTime() };
    milliseconds as f32 / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_size_is_a_factor_within_what_windows_offers() {
        assert_eq!(text_scale_from(None), 1.0);
        assert_eq!(text_scale_from(Some(100)), 1.0);
        assert_eq!(text_scale_from(Some(150)), 1.5);
        assert_eq!(text_scale_from(Some(225)), 2.25);
        assert_eq!(text_scale_from(Some(900)), 2.25);
        assert_eq!(text_scale_from(Some(0)), 1.0);
    }

    #[test]
    fn packed_colours_are_read_in_the_order_windows_uses() {
        assert_eq!(from_colorref(0x00ff_8000), Color::rgb(0, 128, 255));
        assert_eq!(from_colorref(0x0000_00ff), Color::rgb(255, 0, 0));
    }

    #[test]
    fn a_caret_that_does_not_blink_has_no_period() {
        assert_eq!(caret_blink_from(NEVER), None);
        assert_eq!(caret_blink_from(530), Some(0.53));
        assert_eq!(caret_blink_from(0), Some(crate::theme::kit::CARET_BLINK));
    }

    #[test]
    fn the_settings_of_this_windows_can_be_read() {
        // Any answer is fine; reading must not fail or change anything.
        let scale = text_scale();
        assert!((TEXT_SCALE_MIN..=TEXT_SCALE_MAX).contains(&scale));
        let colors = system_colors();
        assert_eq!(colors.window.a, 1.0);
        if let Some(theme) = contrast_theme() {
            assert_eq!(theme, colors);
        }
        if let Some(period) = caret_blink() {
            assert!(period > 0.0);
        }
        assert!(double_click() > 0.0);
    }
}
