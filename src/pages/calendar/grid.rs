//! Where the days stand: on the strip, in the grid of the month, and
//! everywhere between the two. Pure: days in, places out.

use super::unfold::{Unfold, between};
use crate::calendar::date::Date;
use crate::geometry::{Point, Rect};
use crate::theme::calendar_page::{
    CELL_DATE, CELL_DOTS, CELL_HEIGHT, CELL_WIDTH, COLUMN, DAYS, LETTERS, MARK_DROP, MARK_INSET,
    WEEKS,
};
use crate::theme::days::{DOT, DOTS_ABOVE};

/// The first day in the grid of a month: a Monday. The grid always has a
/// day before the first of the month, so the arrow keys can leave it.
pub(super) fn first_shown(month: Date) -> Date {
    let first = month.first_of_month();
    let monday = first.week_start();
    if monday == first {
        monday.add_days(-DAYS)
    } else {
        monday
    }
}

/// The days in the grid of a month, in order.
pub(super) fn shown(month: Date) -> impl Iterator<Item = Date> {
    let first = first_shown(month);
    (0..DAYS * WEEKS).map(move |index| first.add_days(index))
}

/// The column and the row of a day in the grid of a month, counted on
/// past its edges for a day that is not in it.
pub(super) fn cell(month: Date, day: Date) -> (i64, i64) {
    let index = day.days_since(first_shown(month));
    (index.rem_euclid(DAYS), index.div_euclid(DAYS))
}

/// The heights of the parts of a day on the strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lines {
    pub(super) letter: f32,
    pub(super) figure: f32,
}

impl Lines {
    pub(super) fn height(&self) -> f32 {
        self.letter + self.figure + DOTS_ABOVE + DOT
    }
}

/// A day on its place: its middle from left to right, and how high the
/// middles of its letter, its date and its dots are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot {
    pub(super) x: f32,
    pub(super) letter: f32,
    pub(super) date: f32,
    pub(super) dots: f32,
}

/// The days at one moment.
#[derive(Clone, Copy, Debug)]
pub(super) struct Field {
    /// Where the days are drawn now.
    pub(super) zone: Rect,
    /// The middle of the strip, which stays where it is.
    pub(super) center: f32,
    pub(super) lines: Lines,
    pub(super) unfold: Unfold,
    /// The day nearest to the middle of the strip, and how far right of
    /// it that day is.
    pub(super) middle: (Date, f32),
    /// The day that is looked at, and the month that shows.
    pub(super) day: Date,
    pub(super) month: Date,
}

impl Field {
    /// Where `day` stands on the strip, whether it shows there or not.
    fn on_strip(&self, day: Date) -> f32 {
        let (middle, off) = self.middle;
        self.center + day.days_since(middle) as f32 * COLUMN + off
    }

    /// The middle of a column of the grid.
    pub(super) fn column(&self, column: f32) -> f32 {
        self.zone.left() + (column + 0.5) * CELL_WIDTH
    }

    /// The top of a row of the grid when the month is open.
    pub(super) fn row(&self, row: f32) -> f32 {
        self.zone.top() + LETTERS + row * CELL_HEIGHT
    }

    /// How far the week that is looked at has come down to its row.
    fn sunk(&self, row: f32, on_strip: f32, in_grid: f32) -> f32 {
        between(
            self.zone.top() + on_strip,
            self.row(row) + in_grid,
            self.unfold.sunk(),
        )
    }

    /// Where a day of the week that is looked at stands, and the days
    /// beside that week, which go along with it.
    pub(super) fn of_week(&self, day: Date) -> Spot {
        let monday = self.day.week_start();
        let column = day.days_since(monday) as f32;
        let row = cell(self.month, self.day).1 as f32;
        let Lines { letter, figure } = self.lines;
        let dots = letter + figure + DOTS_ABOVE + DOT / 2.0;
        Spot {
            x: between(
                self.on_strip(day),
                self.column(column),
                self.unfold.columns(),
            ),
            letter: self.zone.top() + between(letter, LETTERS, self.unfold.at) / 2.0,
            date: self.sunk(row, letter + figure / 2.0, CELL_DATE),
            dots: self.sunk(row, dots, CELL_DOTS),
        }
    }

    /// Where a day of another week stands: in the column of its weekday,
    /// whole rows above or below the week that is looked at.
    pub(super) fn of_month(&self, day: Date) -> Spot {
        let (column, row) = cell(self.month, day);
        let (_, here) = cell(self.month, self.day);
        let week = self.of_week(self.day.week_start().add_days(column));
        let below = (row - here) as f32 * CELL_HEIGHT;
        Spot {
            x: week.x,
            letter: week.letter,
            date: week.date + below,
            dots: week.dots + below,
        }
    }

    /// The rectangle of a day of the month, when it is open.
    pub(super) fn cell_rect(&self, day: Date) -> Rect {
        let (column, row) = cell(self.month, day);
        Rect::new(
            self.zone.left() + column as f32 * CELL_WIDTH,
            self.row(row as f32),
            CELL_WIDTH,
            CELL_HEIGHT,
        )
    }

    /// The rectangle of a day of the week that is looked at: a column of
    /// the strip that shrinks to a cell of the grid.
    pub(super) fn week_rect(&self, day: Date) -> Rect {
        let spot = self.of_week(day);
        let row = cell(self.month, self.day).1 as f32;
        let width = between(COLUMN, CELL_WIDTH, self.unfold.columns());
        let height = between(self.lines.height(), CELL_HEIGHT, self.unfold.sunk());
        let top = self.sunk(row, 0.0, 0.0);
        Rect::new(spot.x - width / 2.0, top, width, height)
    }

    /// The mark behind the day that is looked at. On the strip it stands
    /// still in the middle and the days pass under it; in the month it
    /// goes to its day, which is `at`, a column and a row.
    pub(super) fn mark(&self, (column, row): (f32, f32)) -> Rect {
        let columns = self.unfold.columns();
        let x = between(self.center, self.column(column), columns);
        let width = between(COLUMN, CELL_WIDTH, columns) - 2.0 * MARK_INSET;
        let height = between(self.lines.height(), CELL_HEIGHT, self.unfold.sunk());
        let top = self.sunk(row, 0.0, 0.0);
        self.plate(Rect::new(x - width / 2.0, top, width, height))
    }

    /// The plate behind a day in `rect`. On the strip it reaches a little
    /// below the dots, as far as the letter stands from its top.
    pub(super) fn plate(&self, rect: Rect) -> Rect {
        let drop = MARK_DROP * (1.0 - self.unfold.sunk());
        Rect::new(rect.left(), rect.top(), rect.width(), rect.height() + drop)
    }

    /// Where the other weeks show: under the letters, down to where the
    /// days end now.
    pub(super) fn weeks(&self) -> Rect {
        let letters = between(self.lines.letter, LETTERS, self.unfold.at);
        let height = self.zone.height() - letters;
        let top = self.zone.top() + letters;
        Rect::new(self.zone.left(), top, self.zone.width(), height)
    }

    /// The middle of a spot, for its dots.
    pub(super) fn dots(spot: Spot) -> Point {
        Point::new(spot.x, spot.dots)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::calendar_page::{GRID_HEIGHT, GRID_WIDTH};

    const LINES: Lines = Lines {
        letter: 16.0,
        figure: 24.0,
    };

    fn day(month: u8, day: u8) -> Date {
        Date::new(2026, month, day).unwrap()
    }

    fn field(at: f32) -> Field {
        let unfold = Unfold::new(at);
        let zone = Rect::new(
            80.0,
            0.0,
            between(608.0, GRID_WIDTH, unfold.columns()),
            between(48.0, LETTERS + GRID_HEIGHT, at),
        );
        Field {
            zone,
            center: 384.0,
            lines: LINES,
            unfold,
            middle: (day(11, 10), 0.0),
            day: day(11, 10),
            month: day(11, 1),
        }
    }

    #[test]
    fn a_grid_holds_its_month_with_a_day_to_spare_on_both_sides() {
        for month in 0..240 {
            let first = day(1, 1).add_months(month);
            let days: Vec<Date> = shown(first).collect();
            assert_eq!(days.len(), 42);
            assert_eq!(days[0].weekday().days_from_monday(), 0);
            assert!(days[0] < first && days[41] > first.last_of_month());
        }
    }

    #[test]
    fn a_day_knows_its_cell() {
        // November 2026 starts on a Sunday.
        assert_eq!(cell(day(11, 1), day(11, 1)), (6, 0));
        assert_eq!(cell(day(11, 1), day(11, 10)), (1, 2));
        // June 2026 starts on a Monday: a week of May stands above it.
        assert_eq!(cell(day(6, 1), day(6, 1)), (0, 1));
        assert_eq!(cell(day(11, 1), day(10, 25)), (6, -1));
    }

    #[test]
    fn at_rest_the_week_is_on_the_strip_or_on_its_row() {
        let strip = field(0.0);
        assert_eq!(strip.of_week(day(11, 10)).x, 384.0);
        assert_eq!(strip.of_week(day(11, 12)).x, 384.0 + 2.0 * COLUMN);
        assert_eq!(strip.of_week(day(11, 10)).date, 28.0);
        let month = field(1.0);
        for index in 0..7 {
            let day = day(11, 9).add_days(index);
            assert_eq!(month.of_week(day), month.of_month(day));
            assert_eq!(month.week_rect(day), month.cell_rect(day));
        }
    }

    #[test]
    fn the_mark_is_around_its_day_at_both_ends() {
        for at in [0.0, 1.0] {
            let field = field(at);
            let mark = field.mark((1.0, 2.0));
            let day = field.week_rect(day(11, 10));
            let inset = crate::ui::layout::Insets::symmetric(MARK_INSET, 0.0);
            assert_eq!(mark, field.plate(day.inset(inset)));
        }
    }

    #[test]
    fn unfolding_never_jumps() {
        const STEPS: u16 = 400;
        let at = |step: u16| field(f32::from(step) / f32::from(STEPS));
        for index in 0..7 {
            let day = day(11, 9).add_days(index);
            for step in 1..=STEPS {
                let (before, after) = (at(step - 1).of_week(day), at(step).of_week(day));
                assert!((before.x - after.x).abs() < 3.0, "{step}");
                assert!((before.date - after.date).abs() < 1.0, "{step}");
                assert!((before.dots - after.dots).abs() < 1.0, "{step}");
            }
        }
    }

    #[test]
    fn the_week_stays_inside_the_days_on_its_way() {
        for step in 0..=100 {
            let field = field(step as f32 / 100.0);
            let zone = field.zone;
            for index in 0..7 {
                let rect = field.week_rect(day(11, 9).add_days(index));
                assert!(rect.left() >= zone.left() - 0.01 && rect.right() <= zone.right() + 0.01);
                assert!(rect.bottom() <= zone.bottom() + 0.01, "{step}");
            }
        }
    }
}
