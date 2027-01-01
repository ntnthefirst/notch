//! The widgets page off screen: what each state shows, what its controls
//! ask for, and the whole way from a click through the sources to a card.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::body::element;
use super::*;
use crate::ai::hub::Hub;
use crate::app::widgets::WidgetSources;
use crate::calendar::date::{Date, Time};
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::net::testing::{FakeFetcher, ok};
use crate::pages::input::Wheel;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::{Bench, PANEL};
use crate::pages::scenes::review::{self, review, review_after};
use crate::pages::{Effect, Input};
use crate::storage::testing::TestDir;
use crate::strings::Lang;
use crate::system::meters::fake::FakeMeters;
use crate::widgets::local::system::Memory;

const STATES: &[review::State] = &[
    ("not read yet", World::new),
    ("full", |lang| World::new(lang).with_widgets(State::Full)),
    ("empty", |lang| World::new(lang).with_widgets(State::Empty)),
    ("waiting", |lang| {
        World::new(lang).with_widgets(State::Waiting)
    }),
    ("failing", |lang| {
        World::new(lang).with_widgets(State::Failing)
    }),
    ("busy", |lang| World::new(lang).with_widgets(State::Busy)),
];

const TILES: &[review::State] = &[
    ("nothing added", |lang| {
        World::new(lang).with_widgets(State::Empty)
    }),
    ("all added", |lang| {
        World::new(lang).with_widgets(State::Full)
    }),
];

fn tile(name: &str) -> Id {
    WIDGETS.child("tile").child(name)
}

fn open(offscreen: &Offscreen, state: State) -> Bench<'_> {
    let world = World::new(Lang::Nl).with_widgets(state);
    Bench::open(offscreen, world, PageId::Widgets)
}

#[test]
fn nothing_overlaps_or_sticks_out_in_any_state() {
    review(PageId::Widgets, STATES);
}

#[test]
fn the_gallery_and_its_forms_fit() {
    let (empty, full) = TILES.split_at(1);
    review_after(PageId::Widgets, full, &[GALLERY]);
    review_after(PageId::Widgets, empty, &[PICK]);
    for name in ["weather", "countdown", "github-stars"] {
        review_after(PageId::Widgets, empty, &[PICK, tile(name)]);
    }
}

#[test]
fn every_control_on_a_card_asks_for_what_it_says() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, State::Busy);
    let cards = bench.world.widgets.clone().unwrap().cards;
    let mut used = 0;
    loop {
        for card in &cards {
            let view = View {
                data: card.data.as_ref(),
                ticks: &card.ticks,
                lang: Lang::Nl,
                fahrenheit: false,
            };
            let id = WIDGETS.child("card").child(card.widget.id.as_str());
            let hits = layout(&card.widget, &view).hits;
            for (index, hit) in hits.iter().enumerate() {
                let control = element(id, &hit.action, index);
                if !bench.has(control) {
                    continue;
                }
                let effects = bench.click(control);
                used += 1;
                let [effect] = effects.as_slice() else {
                    panic!("one effect, not {effects:?}");
                };
                assert!(matches!(
                    (&hit.action, effect),
                    (HitAction::Open(_), Effect::OpenLink(_))
                        | (
                            HitAction::Report(_),
                            Effect::Widgets(WidgetsEffect::Report { .. })
                        )
                        | (
                            HitAction::Toggle(_),
                            Effect::Widgets(WidgetsEffect::Tick { .. })
                        )
                ));
            }
        }
        if !bench.has(NEXT) || bench.element(NEXT).disabled {
            break;
        }
        bench.click(NEXT);
    }
    assert!(used >= 3, "the cards have controls");
}

#[test]
fn the_wheel_and_the_arrows_turn_to_more_cards() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, State::Full);
    let weather = WIDGETS.child("card").child("weather");
    let stars = WIDGETS.child("card").child("github-stars");
    assert!(bench.has(weather) && !bench.has(stars));
    let at = PANEL.center();
    bench.act(Input::Wheel(Wheel {
        at,
        dx: 0,
        dy: -120,
    }));
    bench.draw();
    assert!(bench.has(stars) && !bench.has(weather));
    bench.key(Key::Up);
    assert!(bench.has(weather));
    bench.key(Key::Down);
    assert!(bench.has(stars));
}

#[test]
fn a_bad_value_is_named_and_nothing_is_added() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, State::Empty);
    bench.click(PICK);
    bench.click(tile("countdown"));
    let date = WIDGETS.child("field").item(1);
    bench.click(date);
    bench.enter("x");
    assert!(bench.click(WIDGETS.child("form-add")).is_empty());
    assert!(bench.has(WIDGETS.child("form-note")));
    bench.key(Key::Escape);
    assert!(bench.has(tile("countdown")), "back in the gallery");
    bench.key(Key::Escape);
    assert!(bench.has(PICK), "back on the empty page");
}

/// The page and its sources on fakes, as the run loop will join them.
struct Joined<'a> {
    bench: Bench<'a>,
    sources: WidgetSources,
    fetcher: FakeFetcher,
    meters: FakeMeters,
    woken: Receiver<()>,
    hub: Hub,
}

impl<'a> Joined<'a> {
    fn new(offscreen: &'a Offscreen, dir: &TestDir) -> Self {
        let fetcher = FakeFetcher::new(Vec::new());
        let (wake, woken) = channel();
        let wake = Mutex::new(wake);
        let sources = WidgetSources::new(
            dir.data_dir(),
            Lang::Nl,
            Arc::new(fetcher.clone()),
            Arc::new(move || {
                if let Ok(wake) = wake.lock() {
                    let _ = wake.send(());
                }
            }),
        );
        let meters = FakeMeters::new();
        meters.put_memory(Some(Memory {
            total_bytes: 16 << 30,
            free_bytes: 4 << 30,
        }));
        let world = World::new(Lang::Nl);
        let bench = Bench::open(offscreen, world, PageId::Widgets);
        Self {
            bench,
            sources,
            fetcher,
            meters,
            woken,
            hub: Hub::new(),
        }
    }

    /// What the run loop does between two frames.
    fn turn(&mut self, effects: &[Effect]) {
        let now = self.bench.world.now_ms();
        let wanted = self.bench.wants().has(Want::Widgets);
        self.sources.set_wanted(wanted, now);
        for effect in effects {
            if let Effect::Widgets(effect) = effect {
                self.sources.apply(effect, &mut self.hub, now);
            }
        }
        let date = Date::new(2026, 7, 14).and_then(|date| {
            let time = Time::new(9, 30, 0)?;
            Some(date.at(time))
        });
        self.sources.tick(now, date.unwrap(), &self.meters);
        self.lend();
    }

    fn lend(&mut self) {
        self.bench.world.widgets = self.sources.board().cloned();
        self.bench.draw();
    }

    fn click(&mut self, id: Id) {
        let effects = self.bench.click(id);
        self.turn(&effects);
    }

    fn answered(&mut self) {
        self.woken.recv_timeout(Duration::from_secs(10)).unwrap();
        let now = self.bench.world.now_ms();
        assert!(self.sources.poll(now));
        self.lend();
    }
}

#[test]
fn a_widget_goes_from_the_gallery_to_a_card_with_data_and_away_again() {
    let dir = TestDir::new("widgets-page-flow");
    let offscreen = Offscreen::new().unwrap();
    let mut joined = Joined::new(&offscreen, &dir);
    joined.turn(&[]);
    joined.click(PICK);
    joined.click(tile("system-health"));
    assert!(joined.fetcher.asked().is_empty());
    joined.click(tile("github-stars"));
    joined
        .fetcher
        .answer(ok(r#"{"stargazers_count": 1300, "forks_count": 96}"#));
    joined.click(WIDGETS.child("form-add"));
    joined.answered();
    assert_eq!(joined.fetcher.asked().len(), 1);
    joined.click(BACK);
    let board = joined.sources.board().unwrap();
    assert_eq!(board.cards.len(), 2);
    assert!(board.cards.iter().all(|card| card.data.is_some()));
    let stars = WIDGETS.child("card").child("github-stars");
    assert!(joined.bench.has(stars));

    joined.click(GALLERY);
    joined.click(tile("github-stars"));
    let board = joined.sources.board().unwrap();
    assert_eq!(board.cards.len(), 1);
    assert!(board.problem.is_none());
    // Moved to the trash, not deleted.
    let left = dir.data_dir().list("widgets/trash").unwrap();
    assert_eq!(left, ["github-stars.json"]);
}

#[test]
fn a_widget_of_the_users_own_goes_after_a_second_press() {
    let dir = TestDir::new("widgets-page-own");
    let offscreen = Offscreen::new().unwrap();
    let mut joined = Joined::new(&offscreen, &dir);
    let own = r#"{"version": 1, "id": "mine", "title": "Mine", "size": "small",
        "elements": [{"type": "text", "text": "Hello"}]}"#;
    crate::widgets::store::set(&dir.data_dir(), own, crate::strings::Lang::En).unwrap();
    joined.turn(&[]);
    joined.sources.reload(0);
    joined.turn(&[]);
    joined.click(GALLERY);
    joined.click(TIDY);
    let button = WIDGETS.child("remove").child("mine.json");
    joined.click(button);
    assert_eq!(joined.sources.board().unwrap().cards.len(), 1);
    joined.click(button);
    assert!(joined.sources.board().unwrap().is_empty());
    assert!(
        dir.data_dir()
            .path("widgets/trash/mine.json")
            .unwrap()
            .exists()
    );
}
