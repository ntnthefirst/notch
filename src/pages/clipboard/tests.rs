//! The page as the user meets it: what each key and click asks for, what
//! stands in every state, and the size and contrast of all of it.

use super::model::ClipEffect;
use super::{ADDED, CLEAR, DELETE, OFFER, PAUSE, PIN, SEARCH, SOURCE, row_id};
use crate::clipboard::item::{Item, ItemId, Kind};
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::pages::calendar::CalendarEffect;
use crate::pages::scenes::bench::Bench;
use crate::pages::scenes::review;
use crate::pages::scenes::{Calendars, ClipWorld, World};
use crate::pages::{Effect, PageId};
use crate::strings::Lang;
use crate::ui::{Key, Stroke};

fn world(lang: Lang, state: State) -> World {
    World::quiet(lang)
        .at(0)
        .with_clipboard(ClipWorld::new(lang, state))
}

fn with(run: impl FnOnce(&mut Bench<'_>)) {
    let offscreen = Offscreen::new().expect("offscreen");
    let world = world(Lang::Nl, State::Full);
    let mut bench = Bench::open(&offscreen, world, PageId::Clipboard);
    run(&mut bench);
}

fn items(world: &World) -> &[Item] {
    let clip = world.clipboard.as_ref().expect("clipboard");
    clip.sample.history.items()
}

fn id(world: &World, index: usize) -> ItemId {
    items(world)[index].id()
}

/// The place of the first item of `kind`.
fn place(world: &World, kind: Kind) -> usize {
    let mut found = items(world).iter();
    found.position(|item| item.kind() == kind).expect("kind")
}

fn paste(id: ItemId, plain: bool) -> Vec<Effect> {
    vec![Effect::Clipboard(ClipEffect::Paste { id, plain })]
}

fn down(bench: &mut Bench<'_>, times: usize) {
    for _ in 0..times {
        bench.key(Key::Down);
    }
}

/// Chooses the first item of `kind` with the arrow keys.
fn down_to(bench: &mut Bench<'_>, kind: Kind) {
    let times = place(&bench.world, kind);
    down(bench, times);
}

fn shifted(key: Key) -> Stroke {
    Stroke {
        shift: true,
        ..Stroke::new(key)
    }
}

#[test]
fn the_search_has_the_keyboard_as_the_page_opens() {
    with(|bench| assert_eq!(bench.focused(), Some(SEARCH)));
}

#[test]
fn enter_pastes_the_first_result_and_shift_pastes_plain_text() {
    with(|bench| {
        let first = id(&bench.world, 0);
        assert_eq!(bench.key(Key::Enter), paste(first, false));
        let plain = bench.press(shifted(Key::Enter));
        assert_eq!(plain, paste(first, true));
    });
}

#[test]
fn enter_pastes_the_first_of_what_the_search_found() {
    with(|bench| {
        bench.enter("1e90");
        let colour = id(&bench.world, place(&bench.world, Kind::Colour));
        assert_eq!(bench.key(Key::Enter), paste(colour, false));
    });
}

#[test]
fn the_arrows_choose_and_enter_pastes_what_is_chosen() {
    with(|bench| {
        down(bench, 2);
        assert_eq!(bench.key(Key::Enter), paste(id(&bench.world, 2), false));
        bench.key(Key::Up);
        assert_eq!(bench.key(Key::Enter), paste(id(&bench.world, 1), false));
        assert_eq!(bench.focused(), Some(SEARCH));
    });
}

#[test]
fn a_number_key_pastes_while_nothing_is_searched_for() {
    with(|bench| {
        let asked = bench.key(Key::Digit(3));
        assert_eq!(asked, paste(id(&bench.world, 2), false));
        // The character the key types as well is not for the search.
        bench.enter("3");
        let asked = bench.press(shifted(Key::Digit(2)));
        assert_eq!(asked, paste(id(&bench.world, 1), true));
    });
}

#[test]
fn a_number_is_typed_once_something_is_searched_for() {
    with(|bench| {
        bench.enter("1");
        assert_eq!(bench.key(Key::Digit(3)), Vec::new());
        bench.enter("e90");
        let colour = id(&bench.world, place(&bench.world, Kind::Colour));
        assert_eq!(bench.key(Key::Enter), paste(colour, false));
    });
}

#[test]
fn escape_empties_the_search_before_it_closes_the_panel() {
    with(|bench| {
        bench.enter("qqqq");
        assert_eq!(bench.key(Key::Enter), Vec::new());
        assert_eq!(bench.key(Key::Escape), Vec::new());
        assert_eq!(bench.key(Key::Escape), vec![Effect::Close]);
    });
}

#[test]
fn a_click_pastes_that_item() {
    with(|bench| {
        let second = id(&bench.world, 1);
        assert_eq!(bench.click(row_id(second)), paste(second, false));
    });
}

#[test]
fn delete_takes_the_chosen_item_and_moves_on_to_the_next() {
    with(|bench| {
        let (first, second) = (id(&bench.world, 0), id(&bench.world, 1));
        let gone = |id| vec![Effect::Clipboard(ClipEffect::Delete(id))];
        assert_eq!(bench.key(Key::Delete), gone(first));
        assert_eq!(bench.click(DELETE), gone(second));
    });
}

#[test]
fn delete_in_a_search_edits_the_search() {
    with(|bench| {
        bench.enter("o");
        assert_eq!(bench.key(Key::Delete), Vec::new());
    });
}

#[test]
fn the_buttons_pin_pause_and_clear() {
    with(|bench| {
        let first = id(&bench.world, 0);
        let pinned = items(&bench.world)[0].is_pinned();
        let pin = ClipEffect::Pin {
            id: first,
            pinned: !pinned,
        };
        assert_eq!(bench.click(PIN), vec![Effect::Clipboard(pin)]);
        let pause = vec![Effect::Clipboard(ClipEffect::Pause(true))];
        assert_eq!(bench.click(PAUSE), pause);
        let clear = vec![Effect::Clipboard(ClipEffect::ClearAll)];
        assert_eq!(bench.click(CLEAR), clear);
    });
}

#[test]
fn a_suggestion_does_nothing_until_it_is_clicked() {
    with(|bench| {
        let link = place(&bench.world, Kind::Link);
        down(bench, link);
        assert!(bench.has(OFFER));
        let asked = bench.click(OFFER);
        assert!(matches!(asked.as_slice(), [Effect::OpenLink(_)]));
    });
}

#[test]
fn a_sum_and_a_colour_offer_their_answer() {
    with(|bench| {
        let sum = place(&bench.world, Kind::Calculation);
        down(bench, sum);
        let asked = bench.click(OFFER);
        assert_eq!(asked, vec![Effect::CopyText("1512,5".to_owned().into())]);
        for _ in 0..sum {
            bench.key(Key::Up);
        }
        down_to(bench, Kind::Colour);
        let asked = bench.click(OFFER);
        assert!(matches!(asked.as_slice(), [Effect::CopyText(_)]));
    });
}

#[test]
fn an_address_opens_on_a_map() {
    with(|bench| {
        down_to(bench, Kind::Address);
        let asked = bench.click(OFFER);
        let [Effect::OpenLink(link)] = asked.as_slice() else {
            panic!("no link");
        };
        assert!(link.as_str().starts_with("https://www.openstreetmap.org/"));
    });
}

#[test]
fn a_date_goes_into_the_calendar_once() {
    let offscreen = Offscreen::new().expect("offscreen");
    let world = world(Lang::Nl, State::Full).with_calendar(State::Full);
    let mut bench = Bench::open(&offscreen, world, PageId::Clipboard);
    down_to(&mut bench, Kind::DateTime);
    let asked = bench.click(OFFER);
    let [Effect::Calendar(CalendarEffect::Add(draft))] = asked.as_slice() else {
        panic!("no entry");
    };
    assert_eq!(draft.summary, "Afspraak");
    assert!(bench.has(ADDED));
    assert_eq!(bench.click(OFFER), Vec::new());
}

#[test]
fn without_a_calendar_a_date_offers_nothing() {
    with(|bench| {
        bench.world.calendars = Calendars::Loading;
        down_to(bench, Kind::DateTime);
        assert!(!bench.has(OFFER));
    });
}

#[test]
fn text_and_files_can_be_dragged_out_and_a_picture_cannot() {
    with(|bench| {
        let text = id(&bench.world, place(&bench.world, Kind::Address));
        let asked = bench.pull(row_id(text), 0.0, -80.0);
        assert!(matches!(asked.as_slice(), [Effect::CarryText(_)]));
        let picture = id(&bench.world, place(&bench.world, Kind::Image));
        let asked = bench.pull(row_id(picture), 0.0, -80.0);
        assert_eq!(asked, Vec::new());
    });
}

#[test]
fn nothing_shows_the_history_before_the_app_has_it() {
    let offscreen = Offscreen::new().expect("offscreen");
    let world = World::quiet(Lang::Nl);
    let mut bench = Bench::open(&offscreen, world, PageId::Clipboard);
    assert!(!bench.has(SEARCH));
    assert_eq!(bench.key(Key::Enter), Vec::new());
}

fn usual(lang: Lang) -> World {
    world(lang, State::Full)
}

fn empty(lang: Lang) -> World {
    world(lang, State::Empty)
}

fn busy(lang: Lang) -> World {
    world(lang, State::Busy)
}

fn failing(lang: Lang) -> World {
    world(lang, State::Failing)
}

fn waiting(lang: Lang) -> World {
    world(lang, State::Waiting)
}

#[test]
fn every_state_is_named_reachable_and_readable() {
    let states: &[review::State] = &[
        ("usual", usual),
        ("empty", empty),
        ("busy", busy),
        ("failing", failing),
        ("waiting", waiting),
    ];
    review::review(PageId::Clipboard, states);
}

#[test]
fn the_app_an_item_came_from_is_a_way_to_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut world = World::new(Lang::Nl);
    world.clipboard = Some(ClipWorld::new(Lang::Nl, State::Full));
    let app = items(&world)[0].source_app().unwrap().to_owned();
    // The samples name plain programs, which need a window to be gone to.
    world.windows.push(crate::calls::OpenWindow {
        id: crate::calls::WindowId(9),
        process: app.clone(),
        title: app.clone(),
        class: String::new(),
    });
    let mut bench = Bench::open(&offscreen, world, PageId::Clipboard);
    assert!(bench.name(SOURCE).starts_with("Naar "));
    match bench.click(SOURCE).as_slice() {
        [Effect::GoToApp(target)] => assert_eq!(target.app_id, app),
        other => panic!("{other:?}"),
    }
    // Once it is gone the line only says where the item came from.
    bench.world.windows.clear();
    bench.draw();
    assert!(!bench.has(SOURCE));
}
