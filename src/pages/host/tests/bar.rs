//! The band on top of the panel: the bubble under the pointer, and the
//! two buttons in the corner by pointer and by keyboard.

use super::super::corner::{PIN, SETTINGS};
use super::*;
use crate::pages::scenes::shelf;
use crate::settings::appearance::Bubble;
use crate::settings::general::Mode;
use crate::theme::pages::{BUBBLE_WIDTH, MARGIN};
use crate::theme::shell::OPEN_WIDTH;
use crate::ui::{Role, Value};

/// The middle of the tab of `page`.
fn middle(bench: &Bench<'_>, page: PageId) -> Point {
    bench.element(tab(page)).rect.center()
}

fn focus(bench: &mut Bench<'_>, id: Id) {
    bench.host.kit.interaction_mut().set_focus(Some(id), true);
    bench.draw();
}

#[test]
fn the_bubble_goes_along_with_the_pointer_and_then_everything_rests() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Calendar);
    assert!(bench.settle().is_idle());
    let at = middle(&bench, PageId::Notes);
    bench.act(Input::Move(at));
    assert!(bench.draw().animating);
    // The bubble settles, and then the tooltip of the tab comes up.
    bench.settle();
    assert!(bench.settle().is_idle());
    // The open page is still the chosen one.
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
    assert!(bench.element(tab(PageId::Calendar)).selected);
    bench.act(Input::Leave);
    assert!(bench.draw().animating);
    assert!(bench.settle().is_idle());
}

/// How bright each pixel of the row through the middle of the tab of
/// `page` is, as wide as the bubble at rest.
fn across(bench: &mut Bench<'_>, page: PageId) -> Vec<u8> {
    let at = middle(bench, page);
    let pixels = bench.pixels();
    let half = (BUBBLE_WIDTH / 2.0) as u32 - 2;
    let (x, y) = (at.x as u32, at.y as u32);
    (x - half..x + half)
        .filter_map(|x| pixels.get(x, y))
        .map(|pixel| pixel.g)
        .collect()
}

#[test]
fn the_icon_on_a_filled_bubble_is_dark_and_beside_it_light() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Calendar);
    bench.settle();
    let (bright, dark) = (200, 60);
    let on = across(&mut bench, PageId::Calendar);
    assert!(on.iter().filter(|level| **level > bright).count() > on.len() / 2);
    assert!(on.iter().any(|level| *level < dark));
    // Once it is elsewhere, the open page has its white icon again.
    let at = middle(&bench, PageId::Notes);
    bench.act(Input::Move(at));
    bench.settle();
    let left = across(&mut bench, PageId::Calendar);
    // The icon is half as wide as the bubble.
    assert!(left.iter().filter(|level| **level < dark).count() > left.len() / 3);
    assert!(left.iter().any(|level| *level > bright));
    // Glass leaves the panel dark under the icon.
    bench.host.set_bubble(Bubble::Glass);
    bench.act(Input::Leave);
    bench.settle();
    let on = across(&mut bench, PageId::Calendar);
    assert!(on.iter().filter(|level| **level < bright).count() > on.len() / 2);
}

#[test]
fn there_is_always_a_tab_under_a_pointer_that_goes_along_the_row() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Calendar);
    let (from, to) = (
        middle(&bench, PageId::Home),
        middle(&bench, PageId::Notes).x,
    );
    let mut x = from.x;
    while x <= to {
        bench.act(Input::Move(Point::new(x, from.y)));
        let hovered = bench.host.kit().interaction().hovered();
        let on = hovered.and_then(|id| switcher::page_of(id, bench.host.pages()));
        assert!(on.is_some(), "nothing at {x}");
        x += 1.0;
    }
}

#[test]
fn pages_that_go_while_the_pointer_is_on_them_leave_no_trace() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Calendar);
    let at = middle(&bench, PageId::Notes);
    bench.act(Input::Move(at));
    bench.draw();
    let left = only(&[PageId::Home, PageId::Calendar]);
    bench.host.set_pages(&left);
    bench.draw();
    bench.act(Input::Leave);
    assert!(bench.settle().is_idle());
    // And with one page there is no row at all.
    bench.host.set_pages(&only(&[PageId::Calendar]));
    assert!(bench.settle().is_idle());
    assert!(bench.has(PIN) && bench.has(SETTINGS));
}

#[test]
fn the_corner_asks_for_the_settings_and_the_pin() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Calendar);
    assert_eq!(bench.name(SETTINGS), "Instellingen");
    assert_eq!(bench.click(SETTINGS), [Effect::ShowSettings]);
    assert_eq!(bench.element(PIN).value, Value::Toggle(false));
    assert_eq!(bench.click(PIN), [Effect::Pin(true)]);
    // It is the app that says when it is so.
    assert_eq!(bench.element(PIN).value, Value::Toggle(false));
    bench.host.set_pinned(Mode::AlwaysVisible);
    bench.settle();
    assert_eq!(bench.element(PIN).value, Value::Toggle(true));
    assert_eq!(bench.name(PIN), "Notch vastzetten");
    let frame = bench.host.kit().frame();
    assert_eq!(frame.detail(frame.get(PIN).unwrap()), "Notch losmaken");
    assert_eq!(bench.click(PIN), [Effect::Pin(false)]);
}

#[test]
fn the_keyboard_gets_to_the_corner_and_back() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Calendar);
    focus(&mut bench, tab(PageId::Calendar));
    bench.key(Key::Tab);
    assert_eq!(bench.focused(), Some(SETTINGS));
    assert_eq!(bench.key(Key::Enter), [Effect::ShowSettings]);
    bench.key(Key::Right);
    assert_eq!(bench.focused(), Some(PIN));
    assert_eq!(bench.key(Key::Space), [Effect::Pin(true)]);
    // Past the end there is nothing, and no page is turned.
    bench.key(Key::Right);
    assert_eq!(bench.focused(), Some(PIN));
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
    bench.key(Key::Left);
    bench.key(Key::BackTab);
    assert_eq!(bench.focused(), Some(tab(PageId::Calendar)));
}

/// The tooltip of `id`, once the pointer has rested there.
fn tooltip(bench: &mut Bench<'_>, id: Id) -> Rect {
    let at = bench.element(id).rect.center();
    bench.act(Input::Leave);
    bench.settle();
    bench.act(Input::Move(at));
    bench.settle();
    bench.settle();
    let elements = bench.host.kit().frame().elements();
    let shown = elements.iter().find(|found| found.role == Role::Tooltip);
    shown.unwrap().rect
}

#[test]
fn every_tooltip_of_the_band_stays_on_the_panel() {
    let offscreen = Offscreen::new().unwrap();
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for (lang, text) in [
            (Lang::Nl, 1.0),
            (Lang::En, 1.0),
            (Lang::Nl, 2.25),
            (Lang::En, 2.25),
        ] {
            let mut host = Host::with_pages(&shelf()).unwrap();
            host.set_text_scale(text);
            host.open(Some(PageId::Calendar));
            let mut bench = Bench::with_host(&offscreen, World::new(lang), host, scale);
            bench.settle();
            let mut ids = vec![SETTINGS, PIN];
            ids.extend(bench.host.pages().iter().map(|page| tab(*page)));
            // The pin once more, for what it says while it is in.
            ids.push(PIN);
            for (index, id) in ids.iter().enumerate() {
                if index + 1 == ids.len() {
                    bench.host.set_pinned(Mode::AlwaysVisible);
                }
                let tip = tooltip(&mut bench, *id);
                let what = format!("{id:?} {lang:?} text {text} at {scale}: {tip:?}");
                assert!(tip.left() >= MARGIN, "{what}");
                assert!(tip.right() <= OPEN_WIDTH - MARGIN, "{what}");
                assert!(tip.bottom() <= PANEL.bottom(), "{what}");
            }
        }
    }
}
