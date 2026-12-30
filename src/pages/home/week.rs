//! The middle zone of the home page: this week as a strip of days, and
//! under it what is next in the calendar.

use super::super::context::{CalendarState, Context};
use super::super::format;
use super::super::smart::Showing;
use super::super::text;
use super::{HOME, next};
use crate::calendar::date::Date;
use crate::geometry::{Point, Rect};
use crate::render::Result;
use crate::render::text::Fit;
use crate::strings::{Lang, Text};
use crate::theme::home::{
    DAY_PAD, DAYS, DOT, DOT_GAP, DOT_PAST, DOTS_ABOVE, DOTS_MAX, MONTH_GAP, STRIP_GAP,
    STRIP_GAP_TIGHT,
};
use crate::theme::typography::{BODY, CAPTION, HEADLINE, Weight};
use crate::theme::{Color, TextStyle, calendar};
use crate::ui::{Id, Label, Role, Ui};

const MONTH: Id = HOME.child("month");
pub(super) const DAY: Id = HOME.child("day");

/// The days the strip shows: as many of this week as fit, always with
/// today among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Window {
    pub(super) first: Date,
    pub(super) days: usize,
}

/// The window of `days` days of the week of `today` that has today as
/// near its middle as the week allows.
pub(super) fn window(today: Date, days: usize) -> Window {
    let days = days.clamp(1, DAYS);
    let monday = today.week_start();
    let into = today.days_since(monday);
    let before = (days as i64 - 1) / 2;
    let latest = DAYS as i64 - days as i64;
    let first = monday.add_days((into - before).clamp(0, latest));
    Window { first, days }
}

/// The styles of the strip. It frames what is planned, and grows with
/// the text size setting only a little.
struct Styles {
    letter: TextStyle,
    date: TextStyle,
    today: TextStyle,
    month: TextStyle,
}

impl Styles {
    fn new(ui: &Ui<'_>) -> Self {
        Self {
            letter: text::frame(ui, CAPTION),
            date: text::frame(ui, BODY.tabular()),
            today: text::frame(ui, HEADLINE.tabular()),
            month: text::frame(ui, HEADLINE.weight(Weight::Bold)),
        }
    }

    /// How high the strip is: the letter of the day, the date, the dots.
    fn height(&self, ui: &Ui<'_>) -> f32 {
        text::line(ui, self.letter) + text::line(ui, self.today) + DOTS_ABOVE + DOT
    }
}

/// How wide the columns of the strip are, as the text size has them.
struct Columns {
    month: f32,
    today: f32,
    other: f32,
}

impl Columns {
    fn measure(ui: &Ui<'_>, cx: &Context<'_>, styles: &Styles, today: Date) -> Result<Self> {
        let weekday = format::weekday_short(cx.lang, today.weekday());
        let name = text::width(ui, weekday, styles.letter.strong())?;
        let figure = text::width(ui, "00", styles.today)?;
        let month = format::month_short(cx.lang, today);
        Ok(Self {
            month: text::width(ui, month, styles.month)?,
            today: name.max(figure) + 2.0 * DAY_PAD,
            other: text::width(ui, "00", styles.date)? + 2.0 * DAY_PAD,
        })
    }

    /// The width of a strip of `days` days, with the month before it.
    fn strip(&self, days: usize) -> f32 {
        self.month + MONTH_GAP + self.today + days.saturating_sub(1) as f32 * self.other
    }

    /// The most days that fit in `width`: all seven, or an odd number so
    /// today can stand in the middle.
    fn days_in(&self, width: f32) -> usize {
        [DAYS, 5, 3, 1]
            .into_iter()
            .find(|days| self.strip(*days) <= width)
            .unwrap_or(1)
    }
}

/// Draws the zone. What it says about the thing `beside` it, on the tile,
/// it says without repeating that.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    zone: Rect,
    cx: &Context<'_>,
    beside: &Showing<'_>,
) -> Result<()> {
    let styles = Styles::new(ui);
    let height = styles.height(ui).min(zone.height());
    let strip = Rect::new(zone.left(), zone.top(), zone.width(), height);
    draw_strip(ui, strip, cx, &styles)?;
    // Under large text the strip takes most of the zone; what is left
    // is not given away to air.
    let roomy = zone.height() - height >= 2.0 * (text::line(ui, BODY) + STRIP_GAP);
    let gap = if roomy { STRIP_GAP } else { STRIP_GAP_TIGHT };
    let (_, rest) = zone.split_top(height, gap);
    next::draw(ui, rest, cx, beside)
}

fn draw_strip(ui: &mut Ui<'_>, strip: Rect, cx: &Context<'_>, styles: &Styles) -> Result<()> {
    let today = cx.wall.local.date();
    ui.wake_at(cx.next_day());
    let columns = Columns::measure(ui, cx, styles, today)?;
    let window = window(today, columns.days_in(strip.width()));
    let letters = text::line(ui, styles.letter);
    let figures = text::line(ui, styles.today);
    let dates = Rect::new(strip.left(), strip.top() + letters, strip.width(), figures);

    let with_month = columns.strip(window.days) <= strip.width();
    let mut left = strip.left();
    if with_month {
        let rect = Rect::new(left, dates.top(), columns.month, figures);
        let month = format::month_short(cx.lang, today);
        ui.label(rect, Label::new(month).style(styles.month).id(MONTH))?;
        left += columns.month + MONTH_GAP;
    }
    // What is left over is shared out, so the last day ends at the edge.
    let used = columns.today + (window.days - 1) as f32 * columns.other;
    let spare = ((strip.right() - left - used) / window.days as f32).max(0.0);
    let dots = dots_of(cx);
    for index in 0..window.days {
        let date = window.first.add_days(index as i64);
        let is_today = date == today;
        let width = spare
            + if is_today {
                columns.today
            } else {
                columns.other
            };
        let column = ui.snap_rect(Rect::new(left, strip.top(), width, strip.height()));
        left += width;
        let colours = dots.iter().find(|(day, _)| *day == date);
        let day = Day {
            date,
            is_today,
            is_past: date < today,
            colours: colours.map_or(&[][..], |(_, colours)| colours.as_slice()),
            letters,
            figures,
        };
        draw_day(ui, column, cx.lang, &day, styles)?;
    }
    Ok(())
}

/// One day of the strip, and the heights of its two lines.
struct Day<'a> {
    date: Date,
    is_today: bool,
    is_past: bool,
    /// The colours of the calendars that have something on it.
    colours: &'a [u8],
    letters: f32,
    figures: f32,
}

/// The calendars that have something on each day, as colours.
fn dots_of(cx: &Context<'_>) -> Vec<(Date, Vec<u8>)> {
    match cx.models.calendar {
        CalendarState::Ready { agenda, .. } => agenda
            .dots()
            .into_iter()
            .map(|dots| (dots.day, dots.colours))
            .collect(),
        CalendarState::None | CalendarState::Loading => Vec::new(),
    }
}

/// Writes `words` in the middle of `rect`.
fn centred(ui: &Ui<'_>, rect: Rect, words: &str, style: TextStyle, color: Color) -> Result<()> {
    let layout = ui.typesetter().layout(words, style, Fit::FREE)?;
    let size = layout.size();
    let origin = Point::new(
        ui.snap(rect.center().x - size.width / 2.0),
        ui.snap(rect.center().y - size.height / 2.0),
    );
    ui.painter().text(&layout, origin, color);
    Ok(())
}

/// One day: the letter of its weekday, its date, and a dot for each
/// calendar that has something on it. Today is larger, in the accent,
/// under the short name of its weekday.
fn draw_day(
    ui: &mut Ui<'_>,
    column: Rect,
    lang: Lang,
    day: &Day<'_>,
    styles: &Styles,
) -> Result<()> {
    let Day {
        date,
        is_today,
        colours,
        letters,
        figures,
        ..
    } = *day;
    let palette = ui.palette();
    let mut name = format::date_long(lang, date);
    if is_today {
        name = format!("{name}, {}", Text::TileToday.get(lang).to_lowercase());
    }
    let index = u64::from(date.weekday().days_from_monday());
    ui.record(DAY.item(index), Role::Text, column)
        .name(&name)
        .selected(is_today);

    let top = Rect::new(column.left(), column.top(), column.width(), letters);
    let middle = Rect::new(column.left(), top.bottom(), column.width(), figures);
    let weekday = date.weekday();
    if is_today {
        let short = format::weekday_short(lang, weekday);
        centred(ui, top, short, styles.letter.strong(), palette.accent)?;
    } else {
        let letter = format::weekday_letter(lang, weekday);
        centred(ui, top, letter, styles.letter, palette.text_tertiary)?;
    }
    let figure = format::two_digits(date.day());
    let (style, color) = if is_today {
        (styles.today, palette.accent)
    } else if weekday.is_weekend() {
        (styles.date, palette.weekend)
    } else if day.is_past {
        (styles.date, palette.text_tertiary)
    } else {
        (styles.date, palette.text)
    };
    centred(ui, middle, &figure, style, color)?;
    let center = Point::new(column.center().x, middle.bottom() + DOTS_ABOVE + DOT / 2.0);
    draw_dots(
        ui,
        center,
        colours,
        if day.is_past { DOT_PAST } else { 1.0 },
    );
    Ok(())
}

/// The dots under a day, around `center`: one for each of its calendars,
/// each with this `share` of its colour.
fn draw_dots(ui: &Ui<'_>, center: Point, colours: &[u8], share: f32) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn day(day: u8) -> Date {
        // September 2025 starts on a Monday.
        Date::new(2025, 9, day).unwrap()
    }

    #[test]
    fn a_whole_week_runs_from_monday_whatever_today_is() {
        for today in 1..=7 {
            assert_eq!(
                window(day(today), 7),
                Window {
                    first: day(1),
                    days: 7
                }
            );
        }
    }

    #[test]
    fn a_shorter_strip_has_today_in_the_middle_where_the_week_allows() {
        assert_eq!(window(day(4), 5).first, day(2));
        assert_eq!(window(day(4), 3).first, day(3));
        assert_eq!(window(day(4), 1).first, day(4));
        // At the ends of the week the window stays inside the week.
        assert_eq!(window(day(1), 5).first, day(1));
        assert_eq!(window(day(7), 5).first, day(3));
        assert_eq!(window(day(7), 3).first, day(5));
    }

    #[test]
    fn today_is_always_among_the_days() {
        for today in 1..=7 {
            for days in [1, 3, 5, 7] {
                let window = window(day(today), days);
                let into = day(today).days_since(window.first);
                assert!((0..days as i64).contains(&into), "{today} in {days}");
            }
        }
    }
}
