//! Which widgets stand on the page, where they lead, and what their own
//! controls ask for.

use super::super::card::{link_id, widget_id};
use super::super::{clipboard, clock, focus, notes, tray};
use super::*;
use crate::geometry::Point;
use crate::pages::Input;
use crate::pages::clipboard::ClipEffect;
use crate::pages::focus::FocusEffect;
use crate::pages::notes::NotesEffect;
use crate::pages::tray::TrayEffect;
use crate::settings::pages::Page as Enabled;
use crate::theme::home::{HOLD_MS, LINGER_MS};
use crate::ui::{Key, Value};

fn shown(bench: &Bench<'_>) -> Vec<Widget> {
    let all = Widget::ALL.iter().copied();
    let mut shown: Vec<Widget> = all.filter(|widget| bench.has(widget_id(*widget))).collect();
    shown.sort_by(|one, other| {
        let left = |widget: &Widget| bench.element(widget_id(*widget)).rect.left();
        left(one).total_cmp(&left(other))
    });
    shown
}

fn nothing(lang: Lang) -> World {
    World::quiet(lang)
}

#[test]
fn only_what_there_is_has_a_place() {
    let offscreen = Offscreen::new().unwrap();
    let widgets = |world| shown(&open(&offscreen, world));
    let world = || World::new(Lang::Nl);
    assert_eq!(widgets(world()), [Widget::Music, Widget::Calendar]);
    assert_eq!(widgets(nothing(Lang::Nl)), [Widget::Clock]);
    let mut silent = world();
    silent.media = None;
    assert_eq!(widgets(silent), [Widget::Clock, Widget::Calendar]);
    let busy = filled(Lang::Nl).with_focus(State::Full);
    assert_eq!(
        widgets(busy),
        [Widget::Music, Widget::Calendar, Widget::Focus]
    );
    let soon = World::before_meeting(Lang::Nl);
    assert_eq!(
        widgets(soon),
        [Widget::Music, Widget::Calendar, Widget::Now]
    );
}

#[test]
fn fixed_widgets_stand_where_they_were_put_whatever_there_is() {
    let offscreen = Offscreen::new().unwrap();
    for places in THIRDS {
        for world in [nothing(Lang::Nl), filled(Lang::Nl)] {
            let bench = open(&offscreen, world.with_fixed(places));
            assert_eq!(shown(&bench), places);
        }
    }
}

#[test]
fn every_widget_leads_to_its_page_by_pointer_and_by_keyboard() {
    let offscreen = Offscreen::new().unwrap();
    let pages = [
        [PageId::Media, PageId::Calendar, PageId::Calendar],
        [PageId::Calendar, PageId::Focus, PageId::Notes],
        [PageId::Clipboard, PageId::Tray, PageId::Focus],
    ];
    for (places, pages) in THIRDS.into_iter().zip(pages) {
        for (widget, page) in places.into_iter().zip(pages) {
            let world = || filled(Lang::Nl).with_fixed(places);
            let link = link_id(widget);
            // The corner of the widget: its controls are elsewhere.
            let mut bench = open(&offscreen, world());
            let corner = bench.element(link).rect;
            let at = Point::new(corner.right() - 1.0, corner.top() + 1.0);
            bench.click_at(at);
            assert_eq!(bench.host.current(), Some(page), "{widget:?}");

            let mut bench = open(&offscreen, world());
            for _ in 0..40 {
                if bench.focused() == Some(link) {
                    break;
                }
                bench.key(Key::Tab);
                bench.draw();
            }
            assert_eq!(bench.focused(), Some(link), "{widget:?}");
            bench.key(Key::Enter);
            assert_eq!(bench.host.current(), Some(page), "{widget:?}");
        }
    }
}

#[test]
fn nothing_leads_to_a_page_that_is_switched_off() {
    let offscreen = Offscreen::new().unwrap();
    let mut world = filled(Lang::Nl).with_fixed(THIRDS[1]);
    world.home = world.home.without(Enabled::Notes);
    let bench = open(&offscreen, world);
    assert!(!bench.has(link_id(Widget::Notes)) && bench.has(link_id(Widget::Focus)));
    let mut world = nothing(Lang::Nl);
    world.home = world.home.without(Enabled::Notes);
    let bench = open(&offscreen, world);
    assert!(!bench.has(clock::NEW_NOTE) && bench.has(clock::NEW_FOCUS));
}

#[test]
fn a_source_only_runs_for_a_widget_on_the_page() {
    let offscreen = Offscreen::new().unwrap();
    let wants = |world: World| open(&offscreen, world).wants();
    let lists = wants(filled(Lang::Nl).with_fixed(THIRDS[2]));
    assert!(lists.has(Want::Keepsakes) && lists.has(Want::Clippings));
    assert!(!lists.has(Want::Artwork) && !lists.has(Want::Agenda));
    let week = wants(filled(Lang::Nl).with_fixed(THIRDS[0]));
    assert!(week.has(Want::Artwork) && week.has(Want::Agenda));
    assert!(!week.has(Want::Keepsakes) && !week.has(Want::Clippings));
}

#[test]
fn an_empty_page_has_something_to_start_with() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, nothing(Lang::Nl));
    assert_eq!(
        bench.click(clock::NEW_FOCUS),
        [Effect::Focus(FocusEffect::Start(25 * 60_000))]
    );
    assert_eq!(
        bench.click(clock::NEW_NOTE),
        [Effect::Notes(NotesEffect::New)]
    );
    assert_eq!(bench.host.current(), Some(PageId::Notes));
}

#[test]
fn a_session_is_paused_and_stopped_from_its_widget() {
    let offscreen = Offscreen::new().unwrap();
    let asks = |effect| [Effect::Focus(effect)];
    let mut bench = open(&offscreen, nothing(Lang::Nl).with_focus(State::Full));
    assert_eq!(bench.click(focus::PAUSE), asks(FocusEffect::Pause));
    assert_eq!(bench.click(focus::STOP), asks(FocusEffect::Stop));
    let mut bench = open(&offscreen, nothing(Lang::Nl).with_timer(true));
    assert_eq!(bench.click(focus::PAUSE), asks(FocusEffect::ResumeTimer));
    assert_eq!(bench.click(focus::STOP), asks(FocusEffect::StopTimer));
    let mut bench = open(&offscreen, nothing(Lang::Nl).with_fixed(THIRDS[1]));
    assert!(matches!(
        bench.click(focus::START).as_slice(),
        [Effect::Focus(FocusEffect::Start(ms))] if *ms > 0
    ));
}

#[test]
fn what_was_copied_is_pasted_with_a_click() {
    let offscreen = Offscreen::new().unwrap();
    let world = filled(Lang::Nl).with_fixed(THIRDS[2]);
    let clip = world.clipboard.as_ref().unwrap();
    let id = clip.sample.history.items()[0].id();
    let mut bench = open(&offscreen, world);
    let asked = bench.click(clipboard::item_id(id));
    assert_eq!(
        asked,
        [crate::pages::clipboard::wish(ClipEffect::Paste {
            id,
            plain: false
        })]
    );
}

#[test]
fn a_kept_file_opens_with_a_click_and_can_be_dragged_out() {
    let offscreen = Offscreen::new().unwrap();
    let world = filled(Lang::Nl).with_fixed(THIRDS[2]);
    let kept = world.tray.as_ref().unwrap().shelf.shelf.items();
    let last = kept.iter().rev().find(|file| !file.missing).unwrap();
    let (id, path) = (tray::file_id(last.id), last.path.clone());
    let mut bench = open(&offscreen, world);
    assert_eq!(
        bench.click(id),
        [Effect::Tray(TrayEffect::Open(path.clone()))]
    );
    match bench.pull(id, 30.0, 30.0).as_slice() {
        [Effect::Carry(carried)] => assert_eq!(carried.files, [path]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_item_is_ticked_in_place() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, filled(Lang::Nl).with_fixed(THIRDS[1]));
    let task = (0..20).map(notes::task_id).find(|id| bench.has(*id));
    let task = task.unwrap();
    assert_eq!(bench.element(task).value, Value::Toggle(false));
    assert!(matches!(
        bench.click(task).as_slice(),
        [Effect::Notes(NotesEffect::Tick(..))]
    ));
}

#[test]
fn a_widget_that_goes_leaves_no_gap_and_comes_back_to_rest() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let before = bench.element(widget_id(Widget::Calendar)).rect;
    bench.world.media = None;
    assert!(bench.draw().animating);
    assert!(!bench.has(widget_id(Widget::Music)));
    let needs = bench.settle();
    assert!(!needs.animating);
    assert_eq!(shown(&bench), [Widget::Clock, Widget::Calendar]);
    assert_ne!(bench.element(widget_id(Widget::Calendar)).rect, before);
}

#[test]
fn nothing_moves_while_the_pointer_holds_something() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    let link = link_id(Widget::Calendar);
    let rect = bench.element(link).rect;
    let at = Point::new(rect.right() - 1.0, rect.top() + 1.0);
    bench.act(Input::Move(at));
    bench.act(Input::Down {
        at,
        shift: false,
        ctrl: false,
    });
    bench.world = World::new(Lang::Nl).with_focus(State::Full);
    bench.settle();
    assert_eq!(bench.element(link).rect, rect);
    bench.act(Input::Cancel);
    bench.settle();
    assert!(shown(&bench).contains(&Widget::Focus));
    assert_ne!(bench.element(link).rect, rect);
}

#[test]
fn a_page_that_waits_to_choose_again_says_when() {
    // The rules are tested where they are; here only that time wakes it.
    const { assert!(HOLD_MS > LINGER_MS) };
    let offscreen = Offscreen::new().unwrap();
    let mut world = filled(Lang::Nl);
    (world.media, world.tray) = (None, None);
    let mut bench = open(&offscreen, world);
    assert!(shown(&bench).contains(&Widget::Notes));
    bench.world.notes = None;
    let wake = bench.draw().wake_at.unwrap();
    let now = bench.world.now_ms() as f64 / 1_000.0;
    assert!(wake - now <= LINGER_MS as f64 / 1_000.0);
}
