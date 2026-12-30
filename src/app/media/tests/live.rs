//! The live picture of the window that plays, from the button to where
//! it lies on the screen.

use super::stage::*;
use crate::live_view::{NotShown, View};
use crate::pages::media::{Live as Lent, MediaEffect};
use crate::platform::px::{PxRect, PxSize};

#[test]
fn a_window_that_plays_shows_where_the_page_has_its_frame() {
    let mut stage = Stage::new();
    stage.watch_talk();
    assert_eq!(stage.live.source(), Some(BROWSER));
    assert_eq!(stage.live.shown(), None);
    assert!(!stage.part.settle_live(Some(SEAT)));
    let shown = stage.live.shown().unwrap();
    let frame = PxRect::new(116, 40, 388, 192);
    assert!(shown.at.left >= frame.left && shown.at.right <= frame.right);
    assert_eq!(shown.part, PxRect::new(0, 0, 1_600, 900));

    let frame = SEAT.frame;
    let source = crate::live_view::size_of(PxSize::new(1_600, 900));
    let closer = View::WHOLE.zoomed(2.0, frame.center(), source, frame);
    stage.ask(MediaEffect::LookAt(closer));
    stage.part.settle_live(Some(SEAT));
    assert!(stage.live.shown().unwrap().part.width() < 1_600);
    // The page slides away: the layer does not slide along.
    stage.part.settle_live(None);
    assert_eq!(stage.live.shown(), None);
    stage.part.release();
    assert_eq!(stage.live.source(), None);
}

#[test]
fn a_minimised_window_says_so_and_comes_back() {
    let mut stage = Stage::new();
    stage.watch_talk();
    stage.part.settle_live(Some(SEAT));
    stage.live.fail_with(Some(NotShown::Minimized));
    assert!(stage.part.settle_live(Some(SEAT)));
    assert_eq!(stage.live.shown(), None);
    let failed = |stage: &Stage| {
        stage.lent(
            |models| matches!(models.around.live, Lent::Failed(sentence) if !sentence.is_empty()),
        )
    };
    assert!(failed(&stage));
    // Said once; the page has no frame for a picture now.
    assert!(!stage.part.settle_live(None));
    stage.live.fail_with(None);
    assert!(stage.part.settle_live(None));
    assert!(!failed(&stage));
    stage.part.settle_live(Some(SEAT));
    assert!(stage.live.shown().is_some());
}

#[test]
fn another_player_ends_the_live_picture() {
    let mut stage = Stage::new();
    assert!(stage.lent(|models| models.around.live == Lent::None));
    stage.watch_talk();
    stage.ask(MediaEffect::Choose(SONG));
    stage.show();
    assert_eq!(stage.live.source(), None);
    assert!(stage.lent(|models| models.around.live == Lent::None));
}
