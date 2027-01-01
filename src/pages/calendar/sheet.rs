//! The days as they are drawn: the strip, the month, and the week that
//! goes from the one to the other while the strip unfolds.

use super::CALENDAR;
use super::grid::{self, Field, Spot};
use super::turn::{Shown, Turn};
use super::unfold::between;
use crate::calendar::agenda::Dots;
use crate::calendar::date::Date;
use crate::geometry::{Point, Rect, Size};
use crate::motion::{Animated, Pace};
use crate::pages::days::{self, Day, Styles};
use crate::pages::{Context, format};
use crate::render::{Fade, Result};
use crate::strings::Text;
use crate::theme::TextStyle;
use crate::theme::calendar_page::{
    COLUMN, GLIDE, GRID_HEIGHT, MARK_INSET, MARK_RADIUS, OUTSIDE, STRIP_FADE, TURN_FADE,
};
use crate::theme::days::RING_BELOW;
use crate::theme::kit::RIM_PX;
use crate::ui::layout::pixels;
use crate::ui::{Id, Role, Ui};

pub const DAYS: Id = CALENDAR.child("days");
const DAY: Id = DAYS.child("day");
/// The days recorded beside the middle of the strip: those that stand on
/// it in full. A piece of one more shows on each side.
const BESIDE: i64 = 6;

/// The element of a day.
pub(super) fn day_id(day: Date) -> Id {
    DAY.item(day.days_since(Date::MIN).unsigned_abs())
}

/// What the days are drawn with.
pub(super) struct Sheet<'s> {
    pub(super) field: Field,
    pub(super) styles: Styles,
    pub(super) today: Date,
    pub(super) dots: Vec<Dots>,
    pub(super) turn: &'s Turn,
}

/// Where in the month the mark behind the day that is looked at stands.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mark {
    column: Animated,
    row: Animated,
    month: Date,
}

impl Mark {
    pub(super) const fn new() -> Self {
        Self {
            column: Animated::new(0.0),
            row: Animated::new(0.0),
            month: Date::MIN,
        }
    }

    /// Goes to the cell of `day`. Only from one day to another of the
    /// month that is open is there a way to see.
    pub(super) fn follow(&mut self, field: &Field, now: f64, pace: Pace) {
        let (column, row) = grid::cell(field.month, field.day);
        let (column, row) = (column as f32, row as f32);
        if field.unfold.is_month() && self.month == field.month {
            for (place, target) in [(&mut self.column, column), (&mut self.row, row)] {
                if place.target() != target {
                    place.retarget(now, target, GLIDE, pace);
                }
            }
        } else {
            self.column.set(column);
            self.row.set(row);
        }
        self.month = field.month;
    }

    fn at(&self, now: f64) -> (f32, f32) {
        (self.column.sample(now).value, self.row.sample(now).value)
    }

    pub(super) fn is_settled(&self, now: f64) -> bool {
        self.column.is_settled(now) && self.row.is_settled(now)
    }
}

impl Sheet<'_> {
    pub(super) fn draw(&self, ui: &mut Ui<'_>, cx: &Context<'_>, mark: &Mark) -> Result<()> {
        self.record(ui, cx)?;
        self.draw_mark(ui, self.field.mark(mark.at(cx.env.now)));
        if self.field.unfold.is_month() {
            return self.draw_months(ui, cx);
        }
        self.draw_strip(ui, cx)?;
        self.draw_weeks(ui)
    }

    /// Records the days that can be chosen, in order, so the arrow keys
    /// go from one to the next.
    fn record(&self, ui: &mut Ui<'_>, cx: &Context<'_>) -> Result<()> {
        let field = &self.field;
        let name = Text::CalendarDays.get(cx.lang);
        ui.group(DAYS, Role::TabList, field.zone, name, |ui| {
            if field.unfold.is_month() {
                for day in grid::shown(field.month) {
                    self.record_day(ui, cx, day, field.cell_rect(day));
                }
            } else if field.unfold.is_strip() {
                let (middle, _) = field.middle;
                for day in (-BESIDE..=BESIDE).map(|by| middle.add_days(by)) {
                    let rect = field.week_rect(day);
                    if rect.left() >= field.zone.left() && rect.right() <= field.zone.right() {
                        self.record_day(ui, cx, day, rect);
                    }
                }
            } else {
                let monday = field.day.week_start();
                for day in (0..7).map(|by| monday.add_days(by)) {
                    self.record_day(ui, cx, day, field.week_rect(day));
                }
            }
            Ok(())
        })
    }

    fn record_day(&self, ui: &mut Ui<'_>, cx: &Context<'_>, date: Date, rect: Rect) {
        let day = Day::new(date, self.today, &self.dots);
        ui.record(day_id(date), Role::Tab, rect)
            .name(&day.name(cx.lang, cx.regional))
            .selected(date == self.field.day);
        let levels = ui.levels(day_id(date), false);
        let plate = ui.snap_rect(self.field.plate(rect).grown(-MARK_INSET));
        let palette = ui.palette();
        if levels.active() > 0.0 {
            let fill = palette.fill_hover.faded(levels.active());
            ui.painter().fill_rounded(plate, MARK_RADIUS, fill);
        }
        ui.focus_ring(plate, MARK_RADIUS, levels.focus, true);
    }

    fn draw_mark(&self, ui: &Ui<'_>, rect: Rect) {
        let rect = ui.snap_rect(rect);
        let palette = ui.palette();
        ui.painter().fill_rounded(rect, MARK_RADIUS, palette.fill);
        let line = pixels(RIM_PX, ui.env().scale);
        let inner = rect.grown(-line / 2.0);
        ui.painter()
            .stroke_rounded(inner, MARK_RADIUS - line / 2.0, line, palette.rim);
    }

    /// The week that is looked at, with the days beside it as long as
    /// they are there.
    fn draw_strip(&self, ui: &mut Ui<'_>, cx: &Context<'_>) -> Result<()> {
        let field = &self.field;
        let there = field.unfold.neighbours();
        let monday = field.day.week_start();
        let week = (0..7).map(|by| monday.add_days(by));
        let (middle, _) = field.middle;
        let fade = Fade::Horizontal(STRIP_FADE * there, STRIP_FADE * there);
        // The dots end where the zone does; a ring beside them is larger.
        let height = field.zone.height() + RING_BELOW;
        let zone = Rect::new(
            field.zone.left(),
            field.zone.top(),
            field.zone.width(),
            height,
        );
        ui.clipped(zone, fade, |ui| {
            if there > 0.0 {
                let painter = ui.painter();
                painter.translucent(zone, there, || {
                    let sides = (-BESIDE - 1..=BESIDE + 1).map(|by| middle.add_days(by));
                    for date in sides.filter(|date| date.week_start() != monday) {
                        self.draw_day(ui, cx, date, field.of_week(date))?;
                    }
                    Ok(())
                })?;
            }
            for date in week {
                self.draw_day(ui, cx, date, field.of_week(date))?;
            }
            Ok(())
        })
    }

    /// A day of the strip under its weekday. On its way into the month
    /// today becomes a letter like the others.
    fn draw_day(&self, ui: &Ui<'_>, cx: &Context<'_>, date: Date, spot: Spot) -> Result<()> {
        let day = Day::new(date, self.today, &self.dots);
        let rect = around(spot.x, spot.letter);
        let plain = self.field.unfold.columns();
        if day.is_today && plain > 0.0 {
            // The one is gone before the other comes: over each other
            // they would be neither.
            let painter = ui.painter();
            painter.translucent(rect, (1.0 - 2.0 * plain).max(0.0), || {
                days::draw_weekday(ui, rect, cx.lang, &day, &self.styles)
            })?;
            painter.translucent(rect, (2.0 * plain - 1.0).max(0.0), || {
                self.draw_letter(ui, cx, date, rect)
            })?;
        } else {
            days::draw_weekday(ui, rect, cx.lang, &day, &self.styles)?;
        }
        let outside = date.first_of_month() != self.field.month;
        let left = if outside { OUTSIDE } else { 1.0 };
        self.draw_date(ui, &day, spot, between(1.0, left, self.field.unfold.at))
    }

    fn draw_letter(&self, ui: &Ui<'_>, cx: &Context<'_>, date: Date, rect: Rect) -> Result<()> {
        let letter = format::weekday_letter(cx.lang, date.weekday());
        let ink = ui.palette().text_tertiary;
        days::centred(ui, rect, letter, self.styles.letter, ink)
    }

    /// A date and its dots, with this much of their ink.
    fn draw_date(&self, ui: &Ui<'_>, day: &Day<'_>, spot: Spot, left: f32) -> Result<()> {
        let figure = format::two_digits(day.date.day());
        let style = if day.is_today {
            self.today_style()
        } else {
            self.styles.date
        };
        let ink = day.ink(ui.palette()).faded(left);
        days::centred(ui, around(spot.x, spot.date), &figure, style, ink)?;
        days::draw_dots(ui, Field::dots(spot), day.marks, day.dot_share() * left);
        Ok(())
    }

    /// The date of today. It gives up its size on the way into the
    /// month, where there is no room for it.
    fn today_style(&self) -> TextStyle {
        let (large, small) = (self.styles.today, self.styles.date.strong());
        let to = |from: f32, to: f32| between(from, to, self.field.unfold.at);
        TextStyle {
            size: to(large.size, small.size),
            line: to(large.line, small.line),
            ..large
        }
    }

    /// The other weeks of the month while they come or go.
    fn draw_weeks(&self, ui: &mut Ui<'_>) -> Result<()> {
        let field = &self.field;
        let there = field.unfold.weeks();
        if there <= 0.0 {
            return Ok(());
        }
        let week = field.day.week_start();
        let days = grid::shown(field.month).filter(|date| date.week_start() != week);
        let room = field.weeks();
        ui.clipped(room, Fade::Vertical(TURN_FADE, TURN_FADE), |ui| {
            let painter = ui.painter();
            painter.translucent(room, there, || {
                for date in days {
                    self.draw_cell(ui, date, field.month, field.of_month(date))?;
                }
                Ok(())
            })
        })?;
        Ok(())
    }

    /// The open month, or one making way for the next.
    fn draw_months(&self, ui: &mut Ui<'_>, cx: &Context<'_>) -> Result<()> {
        let field = &self.field;
        for column in 0..7 {
            let date = field.day.week_start().add_days(column);
            let spot = field.of_week(date);
            self.draw_letter(ui, cx, date, around(spot.x, spot.letter))?;
        }
        let shown = self.turn.showing(cx.env.now);
        let is_turning = shown[1].is_some();
        let fade = if is_turning { TURN_FADE } else { 0.0 };
        let room = field.weeks();
        ui.clipped(room, Fade::Vertical(fade, fade), |ui| {
            for Shown { month, off } in shown.into_iter().flatten() {
                let painter = ui.painter();
                painter.translucent(room, 1.0 - off.abs(), || {
                    for date in grid::shown(month) {
                        let spot = Field { month, ..*field }.of_month(date);
                        let down = off * GRID_HEIGHT;
                        let spot = Spot {
                            date: spot.date + down,
                            dots: spot.dots + down,
                            ..spot
                        };
                        self.draw_cell(ui, date, month, spot)?;
                    }
                    Ok(())
                })?;
            }
            Ok(())
        })
    }

    /// A day of the month: its date and its dots. The days of the months
    /// around it are fainter.
    fn draw_cell(&self, ui: &Ui<'_>, date: Date, month: Date, spot: Spot) -> Result<()> {
        let day = Day::new(date, self.today, &self.dots);
        let outside = date.first_of_month() != month;
        self.draw_date(ui, &day, spot, if outside { OUTSIDE } else { 1.0 })
    }
}

/// A rectangle around the middle of something that is written there.
fn around(x: f32, y: f32) -> Rect {
    let size = Size::new(COLUMN, COLUMN);
    let origin = Point::new(x - size.width / 2.0, y - size.height / 2.0);
    Rect::new(origin.x, origin.y, size.width, size.height)
}
