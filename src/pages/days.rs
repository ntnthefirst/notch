//! A day as every page draws it: the letter of its weekday, its date, and
//! a dot for each calendar that has something on it. Today is larger, in
//! the accent, under the short name of its weekday; the weekend is a
//! muted red. The week on the home page and the calendar page are both
//! made of these.

use super::format;
use super::text;
use crate::calendar::agenda::Agenda;
use crate::calendar::date::Date;
use crate::geometry::{Point, Rect};
use crate::render::Result;
use crate::render::text::Fit;
use crate::strings::{Lang, Text};
use crate::theme::days::{DOT, DOT_GAP, DOT_PAST, DOTS_ABOVE, DOTS_MAX};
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
    /// The colours of the calendars that have something on it.
    pub colours: &'a [u8],
}

impl<'a> Day<'a> {
    pub fn new(date: Date, today: Date, dots: &'a [(Date, Vec<u8>)]) -> Self {
        let colours = dots.iter().find(|(day, _)| *day == date);
        Self {
            date,
            is_today: date == today,
            is_past: date < today,
            colours: colours.map_or(&[][..], |(_, colours)| colours.as_slice()),
        }
    }

    /// The day in full, for a screen reader.
    pub fn name(&self, lang: Lang) -> String {
        let name = format::date_long(lang, self.date);
        if self.is_today {
            format!("{name}, {}", Text::TileToday.get(lang).to_lowercase())
        } else {
            name
        }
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

/// The calendars that have something on each day, as colours.
pub fn dots_of(agenda: &Agenda<'_>) -> Vec<(Date, Vec<u8>)> {
    let dots = agenda.dots().into_iter();
    dots.map(|dots| (dots.day, dots.colours)).collect()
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

/// The dots of a day around `center`: one for each of its calendars, each
/// with this `share` of its colour.
pub fn draw_dots(ui: &Ui<'_>, center: Point, colours: &[u8], share: f32) {
    let shown = colours.len().min(DOTS_MAX);
    let width = shown as f32 * (DOT + DOT_GAP) - DOT_GAP;
    let mut left = center.x - width / 2.0;
    for colour in &colours[..shown] {
        let dot = Point::new(ui.snap(left) + DOT / 2.0, ui.snap(center.y));
        let color = calendar::colour(*colour).faded(share);
        ui.painter().fill_circle(dot, DOT / 2.0, color);
        left += DOT + DOT_GAP;
    }
}
