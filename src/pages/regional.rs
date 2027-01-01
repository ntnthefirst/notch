//! How the user's region writes times, dates and temperatures, as Windows
//! says it. The words stay those of the app's language.

/// How a time of day is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockStyle {
    /// Twelve hours with AM or PM, not twenty-four.
    pub twelve: bool,
    /// An hour under ten has a zero in front.
    pub padded: bool,
    pub separator: char,
    /// AM or PM stands before the time.
    pub marker_first: bool,
}

impl ClockStyle {
    /// "09:05".
    pub const DAY: Self = Self {
        twelve: false,
        padded: true,
        separator: ':',
        marker_first: false,
    };

    /// Reads a time pattern of Windows, such as `HH:mm` or `h:mm tt`.
    /// Quoted parts are literal words and say nothing. A pattern without
    /// an hour gives the usual style.
    pub fn from_pattern(pattern: &str) -> Self {
        let mut quoted = false;
        let bare: String = pattern
            .chars()
            .filter(|character| {
                let mark = *character == '\'';
                quoted ^= mark;
                !quoted && !mark
            })
            .collect();
        let Some(hour) = bare.find(['h', 'H']) else {
            return Self::DAY;
        };
        let letters = &bare[hour..];
        let hours = letters
            .chars()
            .take_while(|c| matches!(c, 'h' | 'H'))
            .count();
        let separator = letters[hours..]
            .chars()
            .find(|character| !character.is_whitespace())
            .filter(char::is_ascii_punctuation);
        Self {
            twelve: letters.starts_with('h'),
            padded: hours > 1,
            separator: separator.unwrap_or(Self::DAY.separator),
            marker_first: bare.find('t').is_some_and(|marker| marker < hour),
        }
    }
}

/// What of the region the app follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Regional {
    pub clock: ClockStyle,
    /// "September 24" and not "24 September".
    pub month_first: bool,
    /// Temperatures in degrees Fahrenheit.
    pub fahrenheit: bool,
}

impl Regional {
    /// Twenty-four hours, day before month, Celsius.
    pub const USUAL: Self = Self {
        clock: ClockStyle::DAY,
        month_first: false,
        fahrenheit: false,
    };
}

impl Default for Regional {
    fn default() -> Self {
        Self::USUAL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(twelve: bool, padded: bool, separator: char, marker_first: bool) -> ClockStyle {
        ClockStyle {
            twelve,
            padded,
            separator,
            marker_first,
        }
    }

    #[test]
    fn the_patterns_of_windows_are_read() {
        let read = ClockStyle::from_pattern;
        assert_eq!(read("HH:mm"), ClockStyle::DAY);
        assert_eq!(read("H:mm"), style(false, false, ':', false));
        assert_eq!(read("h:mm tt"), style(true, false, ':', false));
        assert_eq!(read("tt hh.mm"), style(true, true, '.', true));
        assert_eq!(read("HH 'h' mm"), ClockStyle::DAY);
        assert_eq!(read(""), ClockStyle::DAY);
        assert_eq!(read("'uur'"), ClockStyle::DAY);
    }
}
