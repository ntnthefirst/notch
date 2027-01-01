//! The widgets on the home page on their way from one arrangement to the
//! next. What stays where it is, stays as it is. The rest fades out, the
//! hairlines move along, and what comes fades in where it will stand, so
//! nothing ever lies over anything else.

use super::arrange::Spot;
use crate::motion::{Animated, Pace};
use crate::theme::home::CHANGE_TURN;
use crate::theme::motion::{PAGE, SETTLE_FRACTION};

/// A widget in its place, and how much of it shows, from 0 to 1.
pub(super) type Seen = (Spot, f32);

#[derive(Debug)]
pub(super) struct Board {
    /// Where everything stands, or is going to.
    spots: Vec<Spot>,
    /// Where it stood before, while it changes.
    before: Vec<Spot>,
    /// How far the change is, from 0 to 1.
    turn: Animated,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            spots: Vec::new(),
            before: Vec::new(),
            turn: Animated::new(1.0).with_precision(SETTLE_FRACTION),
        }
    }
}

impl Board {
    /// Goes to the arrangement `spots`. The first one is simply there.
    /// While something is held down nothing moves: call this again.
    pub(super) fn arrange(&mut self, spots: Vec<Spot>, held: bool, now: f64, pace: Pace) {
        if self.spots == spots {
            return;
        }
        if self.spots.is_empty() {
            self.spots = spots;
            return;
        }
        if held {
            return;
        }
        let (gone, seen) = self.shares(now);
        if gone < 1.0 {
            // What was there is still going: something else comes for it.
            self.spots = spots;
            return;
        }
        self.before = std::mem::replace(&mut self.spots, spots);
        self.turn.set(CHANGE_TURN * (1.0 - seen));
        self.turn.retarget(now, 1.0, PAGE, pace);
    }

    /// How far what was there is gone, and how far what comes is there.
    fn shares(&self, now: f64) -> (f32, f32) {
        let turn = self.turn.sample(now).value;
        (
            (turn / CHANGE_TURN).clamp(0.0, 1.0),
            ((turn - CHANGE_TURN) / (1.0 - CHANGE_TURN)).clamp(0.0, 1.0),
        )
    }

    /// What there is to draw.
    pub(super) fn seen(&self, now: f64) -> Vec<Seen> {
        let (gone, seen) = self.shares(now);
        if gone < 1.0 {
            let stays = |spot: &Spot| self.spots.contains(spot);
            let share = |spot: &Spot| if stays(spot) { 1.0 } else { 1.0 - gone };
            return self
                .before
                .iter()
                .map(|spot| (*spot, share(spot)))
                .collect();
        }
        let stayed = |spot: &Spot| seen >= 1.0 || self.before.contains(spot);
        let share = |spot: &Spot| if stayed(spot) { 1.0 } else { seen };
        self.spots.iter().map(|spot| (*spot, share(spot))).collect()
    }

    /// The hairlines: how far each is from the left edge of the page, and
    /// how much of it shows.
    pub(super) fn lines(&self, now: f64) -> Vec<(f32, f32)> {
        let (gone, seen) = self.shares(now);
        let turn = self.turn.sample(now).value.clamp(0.0, 1.0);
        let (old, new) = (middles(&self.before), middles(&self.spots));
        if seen >= 1.0 {
            return new.into_iter().map(|at| (at, 1.0)).collect();
        }
        let mut lines = Vec::with_capacity(old.len().max(new.len()));
        for index in 0..old.len().max(new.len()) {
            lines.extend(match (old.get(index), new.get(index)) {
                (Some(from), Some(to)) => Some((from + (to - from) * turn, 1.0)),
                (Some(from), None) => Some((*from, 1.0 - gone)),
                (None, Some(to)) => Some((*to, seen)),
                (None, None) => None,
            });
        }
        lines
    }

    pub(super) fn is_settled(&self, now: f64) -> bool {
        self.turn.is_settled(now)
    }

    /// Where everything stands or is going to. Empty before the first
    /// frame.
    pub(super) fn spots(&self) -> &[Spot] {
        &self.spots
    }
}

/// The middle of the free space between each two widgets.
fn middles(spots: &[Spot]) -> Vec<f32> {
    let pairs = spots.windows(2);
    pairs
        .map(|pair| (pair[0].right() + pair[1].left) / 2.0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::arrange::arrange;
    use super::*;
    use crate::settings::home::Widget;
    use crate::theme::pages::PAGE_WIDTH;

    fn spots(widgets: &[Widget]) -> Vec<Spot> {
        arrange(PAGE_WIDTH, widgets)
    }

    fn board(widgets: &[Widget]) -> Board {
        let mut board = Board::default();
        board.arrange(spots(widgets), false, 0.0, Pace::Full);
        board
    }

    const TWO: &[Widget] = &[Widget::Music, Widget::Calendar];
    const THREE: &[Widget] = &[Widget::Music, Widget::Calendar, Widget::Focus];
    const OTHER: &[Widget] = &[Widget::Music, Widget::Calendar, Widget::Battery];

    #[test]
    fn the_first_arrangement_is_simply_there() {
        let board = board(TWO);
        assert!(board.is_settled(0.0));
        assert!(board.seen(0.0).iter().all(|(_, share)| *share == 1.0));
        assert_eq!(board.lines(0.0).len(), 1);
    }

    #[test]
    fn a_change_never_shows_the_old_and_the_new_over_each_other() {
        let mut board = board(TWO);
        board.arrange(spots(THREE), false, 0.0, Pace::Full);
        let mut times = 0..200;
        let arrived = times.find(|step| {
            let now = f64::from(*step) / 60.0;
            let seen = board.seen(now);
            for pair in seen.windows(2) {
                assert!(pair[0].0.right() <= pair[1].0.left, "{seen:?}");
            }
            board.is_settled(now)
        });
        assert!(arrived.is_some_and(|step| step < 60), "{arrived:?}");
        let end = board.seen(9.0);
        assert_eq!(end.len(), 3);
        assert!(end.iter().all(|(_, share)| *share == 1.0));
        assert_eq!(board.lines(9.0).len(), 2);
    }

    #[test]
    fn what_stays_in_its_place_shows_all_the_while() {
        let mut board = board(THREE);
        board.arrange(spots(OTHER), false, 0.0, Pace::Full);
        for step in 0..60 {
            let seen = board.seen(f64::from(step) / 60.0);
            assert_eq!((seen[0].1, seen[1].1), (1.0, 1.0));
        }
        let halfway = board.seen(0.02);
        assert_eq!(halfway[2].0.widget, Widget::Focus);
        assert!(halfway[2].1 < 1.0);
    }

    #[test]
    fn nothing_moves_while_something_is_held_down() {
        let mut board = board(TWO);
        board.arrange(spots(THREE), true, 0.0, Pace::Full);
        assert!(board.is_settled(0.0));
        assert_eq!(board.spots().len(), 2);
        board.arrange(spots(THREE), false, 0.0, Pace::Full);
        assert_eq!(board.spots().len(), 3);
    }

    #[test]
    fn a_change_of_mind_goes_on_from_what_shows() {
        let mut board = board(TWO);
        board.arrange(spots(THREE), false, 0.0, Pace::Full);
        // The old ones are still going: they keep going.
        let before = board.seen(0.02);
        board.arrange(spots(OTHER), false, 0.02, Pace::Full);
        assert_eq!(board.seen(0.02), before);
        // The new ones are coming: they go from as far as they came.
        let coming = board.seen(0.15);
        let share = coming[2].1;
        assert!(share > 0.0 && share < 1.0, "{coming:?}");
        board.arrange(spots(THREE), false, 0.15, Pace::Full);
        let going = board.seen(0.15);
        assert_eq!(going[2].0, coming[2].0);
        assert!((going[2].1 - share).abs() < 1e-3, "{going:?}");
    }

    #[test]
    fn without_animations_everything_is_at_once_where_it_belongs() {
        let mut board = board(TWO);
        board.arrange(spots(THREE), false, 0.0, Pace::Reduced);
        assert!(board.is_settled(0.0));
        assert!(board.seen(0.0).iter().all(|(_, share)| *share == 1.0));
        let middles = middles(&spots(THREE));
        let lines: Vec<f32> = board.lines(0.0).iter().map(|line| line.0).collect();
        assert_eq!(lines, middles);
    }
}
