//! How Windows is set up, as far as the panel follows it: the language,
//! the colours, the size of text, the caret and the time zone. All of it
//! is only looked at, and says nothing about the user.

use crate::calendar::entry::DateOrder;
use crate::platform::{accessibility, locale, timezone};
use crate::strings::Lang;
use crate::theme::Palette;
use crate::theme::palette::DARK;

/// Shows the time in UTC when Windows does not say which zone it is in.
const NO_ZONE: &str = "UTC";

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub lang: Lang,
    /// The dark panel, or the colours of the contrast theme that is on.
    pub palette: Palette,
    /// The text size: 1.0 for 100%.
    pub text_scale: f32,
    /// How long the caret is on, and then off, in seconds.
    pub caret_blink: Option<f32>,
    /// The zone the user is in, by the name Windows gives it.
    pub zone: String,
    /// How dates are written there.
    pub order: DateOrder,
}

impl Look {
    /// Reads how Windows is set up now.
    pub fn of_windows() -> Self {
        let contrast = accessibility::contrast_theme();
        Self {
            lang: Lang::from_tags(&locale::preferred_ui_languages()),
            palette: contrast.map_or(DARK, |colors| Palette::high_contrast(&colors)),
            text_scale: accessibility::text_scale(),
            caret_blink: accessibility::caret_blink(),
            zone: timezone::local_zone().unwrap_or_else(|| NO_ZONE.to_owned()),
            order: locale::date_order().unwrap_or(DateOrder::DayMonthYear),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_windows_says_there_is_a_look() {
        let look = Look::of_windows();
        assert!(!look.zone.is_empty());
        assert!(look.text_scale >= 1.0);
        assert_eq!(look, Look::of_windows());
    }
}
