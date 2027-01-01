//! How Windows is set up, as far as the panel follows it: the language,
//! the contrast theme, the size of text, the caret and the time zone. All
//! of it is only looked at, and says nothing about the user.

use crate::calendar::entry::DateOrder;
use crate::pages::regional::{ClockStyle, Regional};
use crate::platform::{accessibility, locale, timezone};
use crate::strings::Lang;
use crate::theme::palette::SystemColors;

/// Shows the time in UTC when Windows does not say which zone it is in.
const NO_ZONE: &str = "UTC";

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub lang: Lang,
    /// The colours of the contrast theme that is on. They go before those
    /// of the panel itself, which come with how its glass stands.
    pub contrast: Option<SystemColors>,
    /// The text size: 1.0 for 100%.
    pub text_scale: f32,
    /// How long the caret is on, and then off, in seconds.
    pub caret_blink: Option<f32>,
    /// The zone the user is in, by the name Windows gives it.
    pub zone: String,
    /// How dates are written there.
    pub order: DateOrder,
    /// How times, dates and temperatures are shown.
    pub regional: Regional,
}

impl Look {
    /// Reads how Windows is set up now.
    pub fn of_windows() -> Self {
        let order = locale::date_order().unwrap_or(DateOrder::DayMonthYear);
        let pattern = locale::short_time_pattern();
        let regional = Regional {
            clock: pattern.map_or(ClockStyle::DAY, |p| ClockStyle::from_pattern(&p)),
            month_first: order != DateOrder::DayMonthYear,
            fahrenheit: locale::imperial(),
        };
        Self {
            lang: Lang::from_tags(&locale::preferred_ui_languages()),
            contrast: accessibility::contrast_theme(),
            text_scale: accessibility::text_scale(),
            caret_blink: accessibility::caret_blink(),
            zone: timezone::local_zone().unwrap_or_else(|| NO_ZONE.to_owned()),
            order,
            regional,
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
