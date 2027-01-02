//! A day as every page draws it: the letter of its weekday, its date, and
//! a dot for each calendar that has something on it. Today is larger, in
//! the accent, under the short name of its weekday; the weekend is a
//! muted red. The week on the home page and the calendar page are both
//! made of these.

use super::format;
use super::text;
use crate::calendar::agenda::Dots;
use crate::calendar::date::Date;
use crate::geometry::{Point, Rect};
use crate::pages::regional::Regional;
use crate::render::Result;
use crate::render::text::Fit;
use crate::strings::{Lang, Text};
use crate::theme::days::{DOT, DOT_GAP, DOT_PAST, DOTS_ABOVE, DOTS_MAX, RING, RING_LINE};
use crate::theme::typography::{BODY, CAPTION, HEADLINE};
use crate::theme::{Color, Palette, TextStyle, calendar};
use crate::ui::Ui;

/// The styles of a day. It frames what is planned, and grows with the
/// text size setting only a little.
#[derive(Clone, Copy, Debug)]
pub struct Styles {
    pub letter: TextStyle,
    pub date: TextStyle,
    pub today: TextStyle,
}

impl Styles {
    pub fn new(ui: &Ui<'_>) -> Self {
        Self {
            letter: text::frame(ui, CAPTION),
            date: text::frame(ui, BODY.tabular()),
            today: text::frame(ui, HEADLINE.tabular()),
        }
    }

    /// How high a day is on a strip: its letter, its date, its dots.
    pub fn height(&self, ui: &Ui<'_>) -> f32 {
        text::line(ui, self.letter) + text::line(ui, self.today) + DOTS_ABOVE + DOT
    }
}

/// A day to draw.
#[derive(Clone, Copy, Debug)]
pub struct Day<'a> {
    pub date: Date,
    pub is_today: bool,
    pub is_past: bool,
    /// What is marked under it, if anything.
    pub marks: Option<&'a Dots>,
}

impl<'a> Day<'a> {
    pub fn new(date: Date, today: Date, dots: &'a [Dots]) -> Self {
        Self {
            date,
            is_today: date == today,
            is_past: date < today,
            marks: dots.iter().find(|dots| dots.day == date),
        }
    }

    /// The day in full, for a screen reader.
    pub fn name(&self, lang: Lang, regional: Regional) -> String {
        let mut name = format::date_long(lang, regional, self.date);
        if self.is_today {
            name = format!("{name}, {}", Text::TileToday.get(lang).to_lowercase());
        }
        let (events, tasks) = self.marks.map_or((0, 0), |it| (it.events, it.tasks));
        let counts = [
            (events, Text::CountEventOne, Text::CountEventMany),
            (tasks, Text::CountTaskOne, Text::CountTaskMany),
        ];
        for (count, one, many) in counts {
            if count > 0 {
                let word = if count == 1 { one } else { many };
                name = format!("{name}, {count} {}", word.get(lang));
            }
        }
        name
    }

    /// The colour of the date.
    pub fn ink(&self, palette: &Palette) -> Color {
        if self.is_today {
            palette.accent
        } else if self.date.weekday().is_weekend() {
            palette.weekend
        } else if self.is_past {
            palette.text_tertiary
        } else {
            palette.text
        }
    }

    /// How much is left of the colour of its dots.
    pub const fn dot_share(&self) -> f32 {
        if self.is_past { DOT_PAST } else { 1.0 }
    }
}

/// Writes `words` in the middle of `rect`.
pub fn centred(ui: &Ui<'_>, rect: Rect, words: &str, style: TextStyle, color: Color) -> Result<()> {
    let layout = ui.typesetter().layout(words, style, Fit::FREE)?;
    let size = layout.size();
    let origin = Point::new(
        ui.snap(rect.center().x - size.width / 2.0),
        ui.snap(rect.center().y - size.height / 2.0),
    );
    ui.painter().text(&layout, origin, color);
    Ok(())
}

/// The weekday above a day on a strip, in `rect`.
pub fn draw_weekday(
    ui: &Ui<'_>,
    rect: Rect,
    lang: Lang,
    day: &Day<'_>,
    styles: &Styles,
) -> Result<()> {
    let palette = ui.palette();
    let weekday = day.date.weekday();
    if day.is_today {
        let short = format::weekday_short(lang, weekday);
        centred(ui, rect, short, styles.letter.strong(), palette.accent)
    } else {
        let letter = format::weekday_letter(lang, weekday);
        centred(ui, rect, letter, styles.letter, palette.text_tertiary)
    }
}

/// The date of a day on a strip, in `rect`.
pub fn draw_date(ui: &Ui<'_>, rect: Rect, day: &Day<'_>, styles: &Styles) -> Result<()> {
    let figure = format::two_digits(day.date.day());
    let style = if day.is_today {
        styles.today
    } else {
        styles.date
    };
    centred(ui, rect, &figure, style, day.ink(ui.palette()))
}

/// The marks of a day around `center`: a dot for each of its calendars and,
/// while it has open to-dos, a ring after them. Each with this `share` of
/// its colour.
pub fn draw_dots(ui: &Ui<'_>, center: Point, marks: Option<&Dots>, share: f32) {
    let Some(marks) = marks else {
        return;
    };
    let (shown, ring) = shown(marks);
    let dots = shown.len() as f32 * (DOT + DOT_GAP);
    let width = if ring { dots + RING } else { dots - DOT_GAP };
    let mut left = center.x - width / 2.0;
    for colour in shown {
        let dot = Point::new(ui.snap(left) + DOT / 2.0, ui.snap(center.y));
        let color = calendar::colour_on(ui.palette(), *colour).faded(share);
        ui.painter().fill_circle(dot, DOT / 2.0, color);
        left += DOT + DOT_GAP;
    }
    if ring {
        let middle = Point::new(ui.snap(left) + RING / 2.0, ui.snap(center.y));
        let color = ui.palette().text_secondary.faded(share);
        let radius = (RING - RING_LINE) / 2.0;
        ui.painter().stroke_circle(middle, radius, RING_LINE, color);
    }
}

/// The colours that get a dot, and whether the ring comes after them: at
/// most [`DOTS_MAX`] marks in all.
fn shown(marks: &Dots) -> (&[u8], bool) {
    let ring = marks.tasks > 0;
    let room = DOTS_MAX - usize::from(ring);
    (&marks.colours[..marks.colours.len().min(room)], ring)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(colours: &[u8], events: usize, tasks: usize) -> Dots {
        Dots {
            day: Date::MIN,
            colours: colours.to_vec(),
            events,
            tasks,
        }
    }

    #[test]
    fn a_day_has_at_most_three_marks_and_the_ring_is_one() {
        assert_eq!(shown(&marks(&[0, 1, 2, 3], 4, 0)), (&[0, 1, 2][..], false));
        assert_eq!(shown(&marks(&[0, 1, 2, 3], 4, 2)), (&[0, 1][..], true));
        assert_eq!(shown(&marks(&[], 0, 1)), (&[][..], true));
    }

    #[test]
    fn the_name_of_a_day_counts_what_is_on_it() {
        let dots = [marks(&[0], 2, 1)];
        let day = Day::new(Date::MIN, Date::MIN.add_days(1), &dots);
        assert!(
            day.name(Lang::Nl, Regional::USUAL)
                .ends_with(", 2 afspraken, 1 taak")
        );
        assert!(
            day.name(Lang::En, Regional::USUAL)
                .ends_with(", 2 events, 1 to-do")
        );
    }
}
