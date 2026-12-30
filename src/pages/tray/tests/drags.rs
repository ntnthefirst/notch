//! Files dragged onto the page and out of it.

use std::path::PathBuf;

use super::*;
use crate::geometry::Point;
use crate::pages::scenes::bench::PANEL;
use crate::pages::tray::{conversion, phone, preview};
use crate::shelf::targets::Target;

fn dropped_files() -> Vec<PathBuf> {
    vec![PathBuf::from(r"C:\a.png"), PathBuf::from(r"C:\b.png")]
}

/// The middle of each of the three targets.
fn middles() -> [Point; 3] {
    let y = PANEL.height() * 0.6;
    [1.0, 3.0, 5.0].map(|sixth| Point::new(PANEL.left() + PANEL.width() * sixth / 6.0, y))
}

#[test]
fn files_over_the_page_bring_the_three_targets() {
    let offscreen = Offscreen::new().unwrap();
    for view in [View::Shelf, View::Convert, View::Phone] {
        let mut bench = open(&offscreen, view, State::Full);
        let offer = Offer::Files(dropped_files());
        assert_eq!(bench.hover(&offer, middles()[1]), Feedback::Copy);
        bench.settle();
        for target in [Target::Keep, Target::Convert, Target::Phone] {
            assert!(bench.has(targets::id_of(target)), "{target:?} on {view:?}");
        }
    }
}

#[test]
fn a_drop_asks_for_what_its_target_says() {
    let offscreen = Offscreen::new().unwrap();
    let files = dropped_files();
    let expected = [
        Take::Keep(files.clone()),
        Take::Convert(files.clone()),
        Take::SendToPhone(files.clone()),
    ];
    for (at, action) in middles().into_iter().zip(expected) {
        // Keeping only remembers where the files are; the pointer says so.
        let answer = action.feedback();
        let mut bench = open(&offscreen, View::Shelf, State::Full);
        bench.hover(&Offer::Files(files.clone()), at);
        let (feedback, effects) = bench.drop(Payload::Files(files.clone()), at);
        assert_eq!(feedback, answer);
        match effects.as_slice() {
            [Effect::Take(taken)] => assert_eq!(*taken, action),
            other => panic!("{other:?}"),
        }
        bench.settle();
        assert!(!bench.has(targets::id_of(Target::Keep)), "the targets go");
    }
}

#[test]
fn text_is_nothing_for_the_tray() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Shelf, State::Full);
    bench.hover(&Offer::Text, middles()[0]);
    bench.settle();
    assert!(!bench.has(targets::id_of(Target::Keep)));
}

fn carried(effects: Vec<Effect>) -> Carried {
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::Carry(carried)]) => carried,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_chosen_file_takes_the_others_along() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Shelf, State::Full);
    let (chosen, lead, other) = {
        let shelf = &tray(&bench).shelf.shelf;
        let chosen: Vec<_> = shelf.selected().map(|item| item.path.clone()).collect();
        let lead = shelf.selected().next().unwrap().id;
        let free = |item: &&crate::shelf::model::Item| !item.missing && !shelf.is_selected(item.id);
        let other = shelf.items().iter().find(free).unwrap();
        (chosen, lead, (other.id, other.path.clone()))
    };
    let taken = carried(bench.pull(tile_id(lead), 40.0, 40.0));
    assert_eq!(taken.files, chosen);
    assert!(taken.picture.is_some());

    let taken = carried(bench.pull(tile_id(other.0), 40.0, 40.0));
    assert_eq!(taken.files, [other.1]);
}

#[test]
fn the_handle_takes_everything_and_a_file_that_is_gone_stays() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Shelf, State::Full);
    unselect(&mut bench);
    let (there, gone) = {
        let items = tray(&bench).shelf.shelf.items();
        let gone = items.iter().find(|item| item.missing).unwrap().id;
        (items.len() - 1, gone)
    };
    assert_eq!(carried(bench.pull(DRAG_ALL, 40.0, 0.0)).files.len(), there);
    assert!(
        !bench
            .pull(tile_id(gone), 40.0, 40.0)
            .iter()
            .any(|effect| matches!(effect, Effect::Carry(_)))
    );
}

#[test]
fn the_large_picture_can_be_dragged_too() {
    let offscreen = Offscreen::new().unwrap();
    let world = TrayWorld::new(Lang::Nl, View::Shelf, State::Full).one_chosen();
    let path = world.shelf.shelf.selected().next().unwrap().path.clone();
    let world = World::quiet(Lang::Nl).with_tray(world);
    let mut bench = Bench::open(&offscreen, world, PageId::Tray);
    bench.click(PREVIEW);
    bench.settle();
    assert_eq!(carried(bench.pull(preview::CLOSE, 0.0, 40.0)).files, [path]);
}

#[test]
fn what_was_made_or_received_goes_straight_out() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Convert, State::Busy);
    let one = carried(bench.pull(conversion::made_id(1), 40.0, 0.0));
    assert_eq!(one.files.len(), 1);
    assert!(one.picture.is_some());
    let all = carried(bench.pull(conversion::DRAG_ALL, 40.0, 0.0));
    assert_eq!(all.files.len(), 24);

    let mut bench = open(&offscreen, View::Phone, State::Full);
    let one = carried(bench.pull(phone::received_id(0), 40.0, 0.0));
    assert_eq!(one.files.len(), 1);
}
