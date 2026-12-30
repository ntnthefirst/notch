//! The tray page as a whole, off screen: what each of its states shows,
//! and what its controls ask for.

mod drags;
mod others;

use super::files::{CONVERT, DRAG_ALL, PHONE, RECEIVE, REMOVE, tile_id};
use super::*;
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::pages::How;
use crate::pages::scenes::bench::Bench;
use crate::pages::scenes::review::{self, review};
use crate::pages::scenes::{TrayWorld, World};
use crate::shelf::select::Mods;
use crate::shelf::targets::Action as Take;
use crate::strings::Lang;
use crate::ui::Role;

fn on(lang: Lang, view: View, state: State) -> World {
    World::quiet(lang).with_tray(TrayWorld::new(lang, view, state))
}

fn changed(lang: Lang, view: View, change: fn(&mut TrayWorld)) -> World {
    let mut tray = TrayWorld::new(lang, view, State::Full);
    change(&mut tray);
    World::quiet(lang).with_tray(tray)
}

const STATES: &[review::State] = &[
    ("loading", World::quiet),
    ("files", |lang| on(lang, View::Shelf, State::Full)),
    ("few files", |lang| {
        World::quiet(lang).with_tray(TrayWorld::new(lang, View::Shelf, State::Full).few())
    }),
    ("no files", |lang| on(lang, View::Shelf, State::Empty)),
    ("many files", |lang| on(lang, View::Shelf, State::Busy)),
    ("damaged list", |lang| on(lang, View::Shelf, State::Failing)),
    ("a problem", |lang| {
        changed(lang, View::Shelf, |tray| {
            tray.shelf.problem = Some(Text::FileOpenFailed.get(Lang::Nl));
        })
    }),
    ("looking", |lang| {
        changed(lang, View::Convert, |tray| tray.looking = true)
    }),
    ("choosing", |lang| on(lang, View::Convert, State::Full)),
    ("choosing without Office", |lang| {
        World::quiet(lang).with_tray(TrayWorld::without_office(lang))
    }),
    ("converting", |lang| on(lang, View::Convert, State::Waiting)),
    ("converting, with more files dropped", |lang| {
        World::quiet(lang).with_tray(TrayWorld::with_problem(
            lang,
            View::Convert,
            Text::ConvertStillBusy,
        ))
    }),
    ("phone, folders left out", |lang| {
        World::quiet(lang).with_tray(TrayWorld::with_problem(
            lang,
            View::Phone,
            Text::PhoneNoFolders,
        ))
    }),
    ("converted", |lang| on(lang, View::Convert, State::Busy)),
    ("conversion failed", |lang| {
        on(lang, View::Convert, State::Failing)
    }),
    ("phone", |lang| on(lang, View::Phone, State::Full)),
    ("phone, nothing yet", |lang| {
        World::quiet(lang).with_tray(TrayWorld::new(lang, View::Phone, State::Full).no_traffic())
    }),
    ("phone, starting", |lang| {
        on(lang, View::Phone, State::Waiting)
    }),
    ("phone, busy", |lang| on(lang, View::Phone, State::Busy)),
    ("phone, failed", |lang| {
        on(lang, View::Phone, State::Failing)
    }),
    ("phone, ended", |lang| {
        changed(lang, View::Phone, |tray| tray.ended = true)
    }),
];

fn open(offscreen: &Offscreen, view: View, state: State) -> Bench<'_> {
    Bench::open(offscreen, on(Lang::Nl, view, state), PageId::Tray)
}

fn tray<'a>(bench: &'a Bench<'_>) -> &'a TrayWorld {
    bench.world.tray.as_ref().unwrap()
}

/// The id of the file at `index`.
fn file(bench: &Bench<'_>, index: usize) -> ItemId {
    tray(bench).shelf.shelf.items()[index].id
}

fn unselect(bench: &mut Bench<'_>) {
    let tray = bench.world.tray.as_mut().unwrap();
    tray.shelf.shelf.clear_selection();
    bench.draw();
}

/// Two clicks shortly after each other: what the second one asks for.
fn twice(bench: &mut Bench<'_>, id: Id) -> Vec<Effect> {
    bench.click(id);
    bench.click(id)
}

fn only(effects: Vec<Effect>) -> TrayEffect {
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::Tray(effect)]) => effect,
        other => panic!("{other:?}"),
    }
}

#[test]
fn nothing_overlaps_or_sticks_out_in_any_state() {
    review(PageId::Tray, STATES);
}

#[test]
fn a_click_chooses_a_file_and_a_second_one_opens_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Shelf, State::Full);
    let id = file(&bench, 1);
    let tile = tile_id(id);
    assert_eq!(only(bench.click(tile)), TrayEffect::Pick(id, Mods::NONE));
    let at = bench.element(tile).rect.center();
    let with = |shift, ctrl| How {
        shift,
        ctrl,
        ..How::default()
    };
    bench.world.wait(1.0);
    assert_eq!(
        only(bench.click_with(at, with(true, false))),
        TrayEffect::Pick(id, Mods::SHIFT)
    );
    bench.world.wait(1.0);
    assert_eq!(
        only(bench.click_with(at, with(false, true))),
        TrayEffect::Pick(id, Mods::CTRL)
    );
    let path = tray(&bench).shelf.shelf.items()[1].path.clone();
    bench.world.wait(1.0);
    assert_eq!(only(twice(&mut bench, tile)), TrayEffect::Open(path));
}

#[test]
fn the_buttons_work_on_the_chosen_files_or_on_all_that_are_there() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Shelf, State::Full);
    let chosen = tray(&bench).shelf.shelf.selected_count();
    match bench.click(CONVERT).as_slice() {
        [Effect::Take(Take::Convert(files))] => assert_eq!(files.len(), chosen),
        other => panic!("{other:?}"),
    }
    unselect(&mut bench);
    let items = tray(&bench).shelf.shelf.items();
    let there = items.iter().filter(|item| !item.missing).count();
    assert!(there < items.len(), "the sample has a file that is gone");
    match bench.click(PHONE).as_slice() {
        [Effect::Take(Take::SendToPhone(files))] => assert_eq!(files.len(), there),
        other => panic!("{other:?}"),
    }
    assert_eq!(only(bench.click(DRAG_ALL)), TrayEffect::PickAll);
}

#[test]
fn taking_files_off_the_list_names_the_chosen_ones() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Shelf, State::Full);
    let chosen: Vec<_> = {
        let shelf = &tray(&bench).shelf.shelf;
        shelf.selected().map(|item| item.id).collect()
    };
    assert_eq!(only(bench.click(REMOVE)), TrayEffect::Remove(chosen));
    unselect(&mut bench);
    assert!(!bench.element(REMOVE).is_usable());
    assert!(bench.click(REMOVE).is_empty());
}

#[test]
fn an_empty_tray_can_still_get_files_from_a_phone() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Shelf, State::Empty);
    assert_eq!(only(bench.click(RECEIVE)), TrayEffect::Show(View::Phone));
}

#[test]
fn a_problem_takes_the_place_of_the_count() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Shelf, State::Full);
    assert_eq!(bench.name(TRAY.child("count")), "2 gekozen");
    let sentence = Text::ShelfDragFailed.get(Lang::Nl);
    bench.world.tray.as_mut().unwrap().shelf.problem = Some(sentence);
    bench.draw();
    assert_eq!(bench.name(TRAY.child("problem")), sentence);
    assert!(!bench.has(TRAY.child("count")));
}

#[test]
fn the_page_wants_pictures_and_a_phone_only_on_its_own_view() {
    let offscreen = Offscreen::new().unwrap();
    for (view, shares) in [
        (View::Shelf, false),
        (View::Convert, false),
        (View::Phone, true),
    ] {
        let bench = open(&offscreen, view, State::Full);
        let wants = bench.wants();
        assert!(wants.has(Want::Thumbnails));
        assert_eq!(wants.has(Want::Sharing), shares, "{view:?}");
    }
}

#[test]
fn only_the_rows_near_the_view_are_drawn() {
    let offscreen = Offscreen::new().unwrap();
    let bench = open(&offscreen, View::Shelf, State::Busy);
    let shelf = &tray(&bench).shelf.shelf;
    assert_eq!(shelf.items().len(), 40);
    let drawn = shelf
        .items()
        .iter()
        .filter(|item| bench.has(tile_id(item.id)));
    assert!((10..=20).contains(&drawn.count()));
}

mod keyboard {
    use super::*;
    use crate::pages::tray::preview;

    /// The bench with the keyboard on the first file, and nothing chosen.
    fn on_the_first(offscreen: &Offscreen, state: State) -> Bench<'_> {
        let mut bench = open(offscreen, View::Shelf, state);
        unselect(&mut bench);
        bench.key(Key::Tab);
        for _ in 0..12 {
            let focused = bench.focused().unwrap();
            if bench.element(focused).role == Role::ListItem {
                return bench;
            }
            bench.key(Key::Tab);
        }
        panic!("Tab does not reach the files");
    }

    #[test]
    fn the_arrows_walk_the_tiles_as_they_stand() {
        let offscreen = Offscreen::new().unwrap();
        let mut bench = on_the_first(&offscreen, State::Busy);
        let at = |bench: &Bench<'_>, index| Some(tile_id(file(bench, index)));
        assert_eq!(bench.focused(), at(&bench, 0));
        for (key, index) in [
            (Key::Right, 1),
            (Key::Down, 6),
            (Key::Down, 11),
            (Key::Down, 16),
            (Key::Left, 15),
            (Key::Up, 10),
            (Key::End, 39),
            (Key::Up, 34),
            (Key::Home, 0),
        ] {
            bench.key(key);
            bench.settle();
            assert_eq!(bench.focused(), at(&bench, index), "{key:?}");
            let tile = bench.element(tile_id(file(&bench, index)));
            assert_eq!(tile.visible, tile.rect, "{key:?} scrolls it into view");
        }
    }

    #[test]
    fn enter_opens_and_space_shows_large() {
        let offscreen = Offscreen::new().unwrap();
        let mut bench = on_the_first(&offscreen, State::Full);
        bench.key(Key::Right);
        let (id, path) = {
            let item = &tray(&bench).shelf.shelf.items()[1];
            (item.id, item.path.clone())
        };
        assert_eq!(only(bench.key(Key::Enter)), TrayEffect::Open(path.clone()));

        assert!(bench.key(Key::Space).is_empty());
        bench.settle();
        assert_eq!(bench.focused(), Some(preview::CLOSE));
        assert!(!bench.has(tile_id(id)));
        assert_eq!(only(bench.click(preview::OPEN)), TrayEffect::Open(path));

        for key in [Key::Escape, Key::Space] {
            bench.key(key);
            bench.settle();
            assert_eq!(bench.focused(), Some(tile_id(id)), "{key:?} goes back");
            assert!(!bench.has(preview::CLOSE));
            bench.key(Key::Space);
            bench.settle();
        }
    }

    #[test]
    fn the_keys_of_explorer_work() {
        let offscreen = Offscreen::new().unwrap();
        let mut bench = on_the_first(&offscreen, State::Full);
        let id = file(&bench, 0);
        let ctrl = |key| Stroke {
            ctrl: true,
            ..Stroke::new(key)
        };
        assert_eq!(only(bench.press(ctrl(Key::A))), TrayEffect::PickAll);
        assert_eq!(
            only(bench.press(ctrl(Key::Space))),
            TrayEffect::Pick(id, Mods::CTRL)
        );
        assert_eq!(
            only(bench.key(Key::Delete)),
            TrayEffect::Remove(vec![id]),
            "without a selection the file under the keyboard goes"
        );
    }

    #[test]
    fn a_file_that_leaves_the_list_takes_its_preview_along() {
        let offscreen = Offscreen::new().unwrap();
        let mut bench = on_the_first(&offscreen, State::Full);
        let id = file(&bench, 0);
        bench.key(Key::Space);
        assert!(bench.has(preview::CLOSE));
        let world = bench.world.tray.as_mut().unwrap();
        world.shelf.shelf.remove(&[id]);
        bench.settle();
        assert!(!bench.has(preview::CLOSE));
        assert!(bench.has(tile_id(file(&bench, 0))));
    }
}
