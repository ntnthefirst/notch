//! Where everything on the page stands while the strip of days unfolds
//! into the month. Every place is a function of one number, from 0 for
//! the strip to 1 for the month: so it is one movement, and it can turn
//! around at any point.

use crate::geometry::Rect;
use crate::theme::calendar_page::{
    AGENDA_GROWS, AGENDA_LEFT, COLUMNS_CLOSE, ENTRY_LEAVES, ENTRY_RETURNS, GRID_WIDTH,
    NEIGHBOURS_LEAVE, RAIL, RAIL_GAP, STRIP_GAP, WEEK_SINKS, WEEKS_APPEAR,
};

/// `share` of the way from `from` to `to`.
pub(super) fn between(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

/// How far the unfolding is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Unfold {
    pub(super) at: f32,
}

impl Unfold {
    pub(super) fn new(at: f32) -> Self {
        let at = if at.is_finite() { at } else { 0.0 };
        Self {
            at: at.clamp(0.0, 1.0),
        }
    }

    pub(super) fn is_strip(self) -> bool {
        self.at == 0.0
    }

    pub(super) fn is_month(self) -> bool {
        self.at == 1.0
    }

    /// How far a part is that runs from `from` to `to` of the whole. It
    /// starts and ends without a jolt.
    fn part(self, part: (f32, f32)) -> f32 {
        let share = self.share(part);
        share * share * (3.0 - 2.0 * share)
    }

    fn share(self, (from, to): (f32, f32)) -> f32 {
        ((self.at - from) / (to - from)).clamp(0.0, 1.0)
    }

    /// How much is there of the days beside the week that is looked at.
    pub(super) fn neighbours(self) -> f32 {
        1.0 - self.part(NEIGHBOURS_LEAVE)
    }

    /// How far the columns have closed up. They have the longest way to
    /// go, so nothing is added to the pace of the unfolding itself.
    pub(super) fn columns(self) -> f32 {
        self.share(COLUMNS_CLOSE)
    }

    /// How far the week that is looked at has gone down to its row. It
    /// waits until the columns have made way for the agenda.
    pub(super) fn sunk(self) -> f32 {
        self.part(WEEK_SINKS)
    }

    /// How much is there of the other weeks of the month.
    pub(super) fn weeks(self) -> f32 {
        self.part(WEEKS_APPEAR)
    }

    /// How far the agenda has grown.
    pub(super) fn agenda(self) -> f32 {
        self.part(AGENDA_GROWS)
    }

    /// Where the line to type in stands, and how much of it is there.
    pub(super) fn entry(self) -> (Side, f32) {
        let leaves = 1.0 - self.part(ENTRY_LEAVES);
        if leaves > 0.0 {
            (Side::Strip, leaves)
        } else {
            (Side::Agenda, self.part(ENTRY_RETURNS))
        }
    }
}

/// The two places of the line to type in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    /// Under the strip, where the month unfolds.
    Strip,
    /// Under the agenda.
    Agenda,
}

/// The zones of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Zones {
    pub(super) rail: Rect,
    /// The days: the strip, the month, or what lies between.
    pub(super) days: Rect,
    /// Under the strip on the left. The month covers it.
    pub(super) under: Rect,
    /// The agenda of the day, with everything that belongs to it.
    pub(super) agenda: Rect,
}

impl Zones {
    /// The zones of a page in `area`, with a strip of `strip` high.
    pub(super) fn new(area: Rect, strip: f32, unfold: Unfold) -> Self {
        let left = area.left() + RAIL + RAIL_GAP;
        let below = area.top() + strip + STRIP_GAP;
        let width = between(area.right() - left, GRID_WIDTH, unfold.columns());
        let height = between(strip, area.height(), unfold.at);
        let from = area.left() + AGENDA_LEFT;
        let top = between(below, area.top(), unfold.agenda());
        Self {
            rail: Rect::new(area.left(), area.top(), RAIL, area.height()),
            days: Rect::new(left, area.top(), width, height),
            under: Rect::new(left, below, GRID_WIDTH, area.bottom() - below),
            agenda: Rect::new(from, top, area.right() - from, area.bottom() - top),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::pages::{PAGE_HEIGHT, PAGE_WIDTH};

    const AREA: Rect = Rect::new(16.0, 40.0, PAGE_WIDTH, PAGE_HEIGHT);
    const STRIP: f32 = 48.0;

    fn zones(at: f32) -> Zones {
        Zones::new(AREA, STRIP, Unfold::new(at))
    }

    #[test]
    fn the_strip_runs_to_the_edge_and_the_month_stands_beside_the_agenda() {
        let strip = zones(0.0);
        assert_eq!(strip.days.right(), AREA.right());
        assert!(strip.agenda.top() >= strip.days.bottom() + STRIP_GAP);
        assert!(strip.under.right() < strip.agenda.left());
        let month = zones(1.0);
        assert_eq!(month.days.height(), PAGE_HEIGHT);
        assert_eq!(month.agenda.top(), AREA.top());
        assert!(month.days.right() < month.agenda.left());
    }

    #[test]
    fn the_rail_and_the_sides_of_the_agenda_never_move() {
        for step in 0..=20 {
            let now = zones(step as f32 / 20.0);
            assert_eq!(now.rail, zones(0.0).rail);
            assert_eq!(now.agenda.left(), zones(0.0).agenda.left());
            assert_eq!(now.agenda.bottom(), AREA.bottom());
        }
    }

    #[test]
    fn the_agenda_takes_only_room_the_days_have_left() {
        for step in 0..=100 {
            let now = zones(step as f32 / 100.0);
            // What still stands right of the grid when the agenda rises
            // past the strip is a sliver without a day in it.
            let over = now.days.right() - now.agenda.left();
            assert!(
                now.agenda.top() > AREA.top() + STRIP || over < 60.0,
                "{step}: {over}"
            );
        }
    }

    #[test]
    fn every_part_moves_one_way() {
        let at = |step: u8| Unfold::new(f32::from(step) / 50.0);
        for step in 1..=50 {
            let (before, after) = (at(step - 1), at(step));
            assert!(after.neighbours() <= before.neighbours());
            assert!(after.columns() >= before.columns());
            assert!(after.weeks() >= before.weeks());
        }
        assert_eq!((at(0).neighbours(), at(50).neighbours()), (1.0, 0.0));
        assert_eq!((at(0).weeks(), at(50).weeks()), (0.0, 1.0));
    }

    #[test]
    fn the_line_to_type_in_is_in_one_place_at_a_time() {
        assert_eq!(Unfold::new(0.0).entry(), (Side::Strip, 1.0));
        assert_eq!(Unfold::new(1.0).entry(), (Side::Agenda, 1.0));
        assert_eq!(Unfold::new(0.5).entry(), (Side::Agenda, 0.0));
        assert_eq!(Unfold::new(f32::NAN), Unfold::new(0.0));
    }
}
