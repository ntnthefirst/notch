//! The host as a whole, off screen: paging, the keyboard between pages,
//! what pages keep and let go of, and what is wanted while they show.

mod bar;
mod drops;
mod keyboard;
mod probe;
mod relevant;

use super::*;
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::geometry::Point;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::{Bench, NOTCH, PANEL};
use crate::pages::small::NOTCH as SMALL_NOTCH;
use crate::pages::{ARTWORK, Effect, Input, Typing, Wheel};
use crate::settings::pages::Opens;
use crate::shelf::payload::Offer;
use crate::strings::Lang;
use crate::theme::media::WHEEL_NOTCH;
use crate::ui::{Id, Key, Stroke};
use probe::{CLOSE, FIELD, HOME_LINK, ROW_BOTTOM, SHELF as PROBES};

/// A panel with the home page and two probes, open on `page`.
fn open(offscreen: &Offscreen, page: PageId) -> Bench<'_> {
    let host = Host::with_pages(PROBES).unwrap();
    let mut bench = Bench::with_host(offscreen, World::new(Lang::Nl), host, 1.0);
    bench.host.open(Some(page));
    bench.settle();
    bench
}

const fn tab(page: PageId) -> Id {
    switcher::tab_id(page)
}

/// Settings that show only `pages`, in the usual order.
fn only(pages: &[PageId]) -> PageSettings {
    let mut settings = PageSettings::default();
    for page in PageId::ALL {
        settings.set_enabled(*page, pages.contains(page));
    }
    settings
}

#[test]
fn the_switcher_goes_to_a_page_and_marks_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Home);
    assert_eq!(bench.name(tab(PageId::Notes)), "Notities");
    assert!(bench.element(tab(PageId::Home)).selected);
    assert!(bench.click(tab(PageId::Notes)).is_empty());
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Notes));
    assert!(bench.element(tab(PageId::Notes)).selected);
    assert!(!bench.element(tab(PageId::Home)).selected);
}

#[test]
fn a_host_with_one_page_has_no_switcher() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Home);
    bench.host.set_pages(&only(&[PageId::Home]));
    bench.settle();
    assert!(!bench.has(tab(PageId::Home)));
    // And nothing to go to.
    bench.key(Key::Right);
    assert_eq!(bench.host.current(), Some(PageId::Home));
}

#[test]
fn the_settings_order_the_pages_and_the_open_one_stays_open() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Notes);
    bench
        .host
        .set_pages(&only(&[PageId::Notes, PageId::Calendar]));
    assert_eq!(bench.host.pages(), [PageId::Calendar, PageId::Notes]);
    assert_eq!(bench.host.current(), Some(PageId::Notes));
    // The page that is open is hidden: one that is left takes its place.
    bench.host.set_pages(&only(&[PageId::Calendar]));
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
    // Only pages that do not exist yet: there is always one to show.
    bench.host.set_pages(&only(&[PageId::Widgets]));
    assert_eq!(bench.host.pages().len(), 1);
}

#[test]
fn the_panel_opens_on_the_page_from_the_settings() {
    let mut host = Host::new().unwrap();
    let mut settings = PageSettings {
        opens: Opens(Some(PageId::Media)),
        ..PageSettings::default()
    };
    host.set_pages(&settings);
    host.open(host.current());
    assert_eq!(host.current(), Some(PageId::Media));
    // Another page was asked for this once, and not for the next time.
    host.open(Some(PageId::Notes));
    host.hide();
    assert_eq!(host.current(), Some(PageId::Media));
    // Switched off, it is no page to open on.
    settings.set_enabled(PageId::Media, false);
    host.set_pages(&settings);
    assert_eq!(host.current(), Some(PageId::Home));
}

#[test]
fn a_swipe_on_the_page_turns_it_and_a_short_one_does_not() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Calendar);
    let drag = |bench: &mut Bench<'_>, by: f32| {
        let start = Point::new(360.0, 170.0);
        bench.act(down(start));
        for step in 1..=10 {
            bench.world.wait(0.02);
            let at = Point::new(start.x + by * step as f32 / 10.0, start.y);
            bench.act(Input::Move(at));
            bench.draw();
        }
        bench.world.wait(0.3);
        let at = Point::new(start.x + by, start.y);
        bench.act(Input::Move(at));
        bench.act(Input::Up(at));
        bench.settle();
    };
    drag(&mut bench, -60.0);
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
    drag(&mut bench, -500.0);
    assert_eq!(bench.host.current(), Some(PageId::Notes));
    drag(&mut bench, 500.0);
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
}

#[test]
fn a_page_can_be_pulled_at_and_the_control_under_the_press_lets_go() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Calendar);
    let from = bench.element(HOME_LINK).rect.center();
    assert!(from.y < ROW_BOTTOM);
    bench.act(Input::Down {
        at: from,
        shift: false,
        ctrl: false,
    });
    let at = |x: f32| Point::new(from.x + x, from.y);
    assert!(bench.act(Input::Move(at(4.0))).is_empty());
    assert!(bench.act(Input::Move(at(20.0))).is_empty());
    // From where it began to pull it follows the pointer one to one.
    bench.world.wait(0.1);
    let told = bench.act(Input::Move(at(70.0)));
    assert_eq!(told, [Effect::SetVolume(50.0)]);
    // It is thrown at the speed of the pointer, and nothing is clicked.
    let thrown = bench.act(Input::Up(at(70.0)));
    assert!(matches!(thrown[..], [Effect::SetVolume(speed)] if (speed - 500.0).abs() < 1.0));
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
    // The next press is a click again.
    bench.click(HOME_LINK);
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Home));
}

#[test]
fn a_sideways_wheel_turns_one_page_and_only_when_the_page_has_no_use_for_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Home);
    let wheel = |bench: &mut Bench<'_>, dx: i32, dy: i32| {
        for _ in 0..8 {
            bench.world.wait(0.01);
            let at = Point::new(360.0, 100.0);
            bench.act(Input::Wheel(Wheel { at, dx, dy }));
        }
        bench.settle();
    };
    wheel(&mut bench, 0, -WHEEL_NOTCH);
    assert_eq!(bench.host.current(), Some(PageId::Home));
    wheel(&mut bench, WHEEL_NOTCH, 0);
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
    // The probe takes the wheel while it can still move.
    wheel(&mut bench, WHEEL_NOTCH, 0);
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
    wheel(&mut bench, WHEEL_NOTCH, 0);
    assert_eq!(bench.host.current(), Some(PageId::Notes));
}

#[test]
fn a_page_sends_the_user_elsewhere_and_asks_the_app_for_the_rest() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Calendar);
    assert_eq!(bench.click(CLOSE), [Effect::Close]);
    assert!(bench.click(HOME_LINK).is_empty(), "the host goes itself");
    assert_eq!(bench.host.current(), Some(PageId::Home));
}

#[test]
fn a_page_keeps_what_the_user_left_in_it_until_the_panel_closes() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Notes);
    bench.enter("melk");
    assert_eq!(probe::typed(&bench), 4);
    bench.click(tab(PageId::Home));
    bench.settle();
    bench.click(tab(PageId::Notes));
    bench.settle();
    assert_eq!(probe::typed(&bench), 4);
    bench.draw_small();
    bench.host.open(Some(PageId::Notes));
    bench.settle();
    assert_eq!(probe::typed(&bench), 0);
}

#[test]
fn pictures_are_let_go_of_with_the_page_that_shows_them() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Home);
    assert_eq!(bench.host.kit().pictures(), 1);
    bench.click(tab(PageId::Notes));
    bench.settle();
    assert_eq!(bench.host.kit().pictures(), 0);
    bench.click(tab(PageId::Home));
    bench.settle();
    assert_eq!(bench.host.kit().pictures(), 1);
    bench.host.hide();
    assert_eq!(bench.host.kit().pictures(), 0);
    assert_eq!(bench.wants(), Wants::NONE);
}

#[test]
fn what_is_wanted_follows_what_is_on_screen() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Home);
    assert!(bench.wants().has(Want::Artwork) && !bench.wants().has(Want::Waveform));
    bench.draw_small();
    assert!(bench.wants().has(Want::Artwork) && bench.wants().has(Want::Waveform));
    bench.host.open(Some(PageId::Calendar));
    bench.settle();
    assert_eq!(bench.wants(), Wants::NONE.with(Want::Agenda));
    // While one page slides out and the other in, both count.
    bench.click(tab(PageId::Home));
    bench.world.wait(0.05);
    bench.draw();
    assert!(bench.wants().has(Want::Artwork) && bench.wants().has(Want::Agenda));
}

#[test]
fn the_artwork_travels_as_one_picture() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Home);
    let target = offscreen.target(PANEL.size, 1.0).unwrap();
    let mut left = Vec::new();
    for progress in [0.05, 0.5, 0.95] {
        let between = Between {
            small: NOTCH,
            open: PANEL,
            body: PANEL,
            progress,
        };
        let host = &mut bench.host;
        host.hide();
        host.open(Some(PageId::Home));
        let world = &bench.world;
        let drawn =
            target.draw(|canvas| world.lend(1.0, |cx| host.draw_between(canvas, cx, between)));
        drawn.unwrap();
        let elements = bench.host.kit().frame().elements();
        let shown = elements
            .iter()
            .filter(|element| element.id == ARTWORK.element());
        let places: Vec<_> = shown.map(|element| element.rect).collect();
        assert_eq!(places.len(), 1, "{places:?}");
        left.push(places[0]);
    }
    assert!(left[0].width() < left[1].width() && left[1].width() < left[2].width());
    assert!(left[0].left() > left[1].left() && left[1].left() > left[2].left());
}

#[test]
fn presses_mean_nothing_while_the_notch_grows() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = Bench::new(&offscreen, World::new(Lang::Nl));
    // Nothing was drawn at all yet.
    let at = NOTCH.center();
    assert!(bench.act(down(at)).is_empty());
    assert!(bench.act(Input::Up(at)).is_empty());
    bench.draw_small();
    assert_eq!(bench.host.input_at_rest(at, &bench.world), [Effect::Open]);
}

#[test]
fn a_page_asked_for_by_name_slides_in_on_an_open_panel() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Home);
    let host = &mut bench.host;
    bench.world.lend(1.0, |cx| host.go_to(PageId::Notes, cx));
    assert!(bench.draw().animating);
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Notes));
}

#[test]
fn a_press_is_held_by_what_it_is_on() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = Bench::new(&offscreen, World::new(Lang::Nl));
    bench.draw_small();
    // The notch itself leaves the press to the panel.
    bench.act(down(NOTCH.center()));
    assert!(!bench.host.is_held());
    bench.act(Input::Leave);

    let mut bench = open(&offscreen, PageId::Home);
    let tab = bench.element(tab(PageId::Notes)).rect.center();
    bench.act(down(tab));
    assert!(bench.host.is_held());
    bench.act(Input::Cancel);
    assert!(!bench.host.is_held());
    // Beside every control it is for the panel, until the pages go along.
    let beside = Point::new(3.0, 100.0);
    bench.act(down(beside));
    assert!(!bench.host.is_held());
    bench.act(Input::Move(Point::new(60.0, 100.0)));
    assert!(bench.host.is_held());
    bench.act(Input::Up(Point::new(60.0, 100.0)));
    assert!(!bench.host.is_held());
}

#[test]
fn the_panel_opens_on_the_page_the_window_names() {
    let offscreen = Offscreen::new().unwrap();
    let host = Host::with_pages(PROBES).unwrap();
    let world = World::quiet(Lang::Nl).with_calendar(State::Full);
    let mut bench = Bench::with_host(&offscreen, world, host, 1.0);
    bench.draw_small();
    assert!(bench.has(SMALL_NOTCH));
    let host = &mut bench.host;
    bench.world.lend(1.0, |cx| host.go_to(PageId::Notes, cx));
    bench.draw();
    assert_eq!(bench.host.current(), Some(PageId::Notes));
    // It is there at once: the panel does not open on a page that slides.
    assert!(bench.has(FIELD));
}

/// The main button going down with nothing held.
const fn down(at: Point) -> Input {
    Input::Down {
        at,
        shift: false,
        ctrl: false,
    }
}

impl Host {
    /// A click at `at`, for a face that is not the open panel.
    fn input_at_rest(&mut self, at: Point, world: &World) -> Vec<Effect> {
        world.lend(1.0, |cx| {
            self.input(down(at), cx);
            self.input(Input::Up(at), cx)
        })
    }
}

/// Types into whatever has the keyboard, without a frame after it.
fn paste(bench: &mut Bench<'_>, text: &str) -> Vec<Effect> {
    bench.act(Input::Text(Typing::Pasted(text.to_owned())))
}

const fn ctrl(key: Key) -> Stroke {
    let mut stroke = Stroke::new(key);
    stroke.ctrl = true;
    stroke
}
