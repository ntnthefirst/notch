//! The notifications page as a whole, off screen.

use super::apps::APP;
use super::lines::{CLEAR, DETAIL, LINE, MUTE, OPEN, TROUBLE, UNMUTE, age};
use super::*;
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::notifications::{OpenError, app_key};
use crate::pages::Input;
use crate::pages::input::Wheel;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::Bench;
use crate::pages::scenes::review::{self, review};
use crate::strings::Lang;
use crate::theme::clock::MINUTE_MS;
use crate::ui::Key;

fn full(lang: Lang) -> World {
    World::quiet(lang).with_notifications(State::Full)
}

fn busy(lang: Lang) -> World {
    let mut world = World::quiet(lang).with_notifications(State::Busy);
    if let Some(listed) = &mut world.notifications {
        listed.mute(2);
        listed.trouble = Some(NotificationsTrouble::Open(OpenError::Failed(5)));
    }
    world
}

const STATES: &[review::State] = &[
    ("full", full),
    ("busy", busy),
    ("empty", |lang| {
        World::quiet(lang).with_notifications(State::Empty)
    }),
    ("ask", |lang| {
        World::quiet(lang).with_notifications(State::Waiting)
    }),
    ("denied", |lang| {
        World::quiet(lang).with_notifications(State::Failing)
    }),
    ("loading", |lang| {
        let mut world = World::quiet(lang).with_notifications(State::Empty);
        if let Some(listed) = &mut world.notifications {
            listed.loading = true;
        }
        world
    }),
    ("hidden", |lang| {
        let mut world = full(lang);
        if let Some(listed) = &mut world.notifications {
            listed.center.set_hide_content(true);
        }
        world
    }),
    ("only muted", |lang| {
        let mut world = full(lang);
        if let Some(listed) = &mut world.notifications {
            while listed.center.count() > 0 {
                listed.mute(0);
            }
        }
        world
    }),
    ("nothing lent", World::quiet),
];

fn open(offscreen: &Offscreen, world: World) -> Bench<'_> {
    Bench::open(offscreen, world, PageId::Notifications)
}

/// The key of the group at `index`, and the id of its newest line.
fn group(bench: &Bench<'_>, index: usize) -> (String, String) {
    let listed = bench.world.notifications.as_ref().unwrap();
    let groups = listed.center.groups();
    (
        groups[index].key.to_owned(),
        groups[index].app_id.to_owned(),
    )
}

fn asked(effects: &[Effect]) -> &NotificationsEffect {
    match effects {
        [Effect::Notifications(effect)] => effect,
        other => panic!("one wish of the page, not {other:?}"),
    }
}

#[test]
fn nothing_overlaps_or_sticks_out_in_any_state() {
    review(PageId::Notifications, STATES);
}

#[test]
fn the_newest_app_is_shown_and_another_is_chosen_by_its_row() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, full(Lang::Nl));
    let (_, first) = group(&bench, 0);
    assert_eq!(*asked(&bench.click(OPEN)), NotificationsEffect::Open(first));
    let (key, second) = group(&bench, 1);
    assert!(bench.click(APP.child(&key)).is_empty());
    assert_eq!(
        *asked(&bench.click(OPEN)),
        NotificationsEffect::Open(second)
    );
    let mute = NotificationsEffect::Mute {
        app: key.clone(),
        muted: true,
    };
    assert_eq!(*asked(&bench.click(MUTE)), mute);
    assert_eq!(*asked(&bench.click(CLEAR)), NotificationsEffect::Clear(key));
}

#[test]
fn a_button_never_acts_on_an_app_that_took_the_place_of_another() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, full(Lang::Nl));
    let at = bench.element(MUTE).rect.center();
    let (shown, _) = group(&bench, 0);
    bench
        .world
        .notifications
        .as_mut()
        .unwrap()
        .center
        .dismiss_app(&shown);
    assert!(bench.click_at(at).is_empty());
}

#[test]
fn a_muted_app_can_be_shown_again() {
    let offscreen = Offscreen::new().unwrap();
    let mut world = full(Lang::En);
    let listed = world.notifications.as_mut().unwrap();
    listed.mute(0);
    let key = listed.muted[0].key.clone();
    assert_eq!(app_key(&key, ""), key);
    let mut bench = open(&offscreen, world);
    bench.click(PAGE_MUTED.child(&key));
    let unmute = NotificationsEffect::Mute {
        app: key,
        muted: false,
    };
    assert_eq!(*asked(&bench.click(UNMUTE)), unmute);
}

const PAGE_MUTED: Id = super::apps::MUTED;

#[test]
fn hidden_content_leaves_the_app_and_how_many_there_are() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, full(Lang::Nl));
    let hide = NotificationsEffect::HideContent(true);
    assert_eq!(*asked(&bench.click(PRIVACY)), hide);
    let listed = bench.world.notifications.as_mut().unwrap();
    listed.center.set_hide_content(true);
    bench.draw();
    assert!(bench.has(DETAIL) && bench.has(OPEN));
    let count = listed_count(&bench);
    assert_eq!(count, 2);
    assert!(bench.name(DETAIL).starts_with("Inhoud verborgen"));
}

fn listed_count(bench: &Bench<'_>) -> usize {
    let listed = bench.world.notifications.as_ref().unwrap();
    listed.center.groups()[0].count
}

#[test]
fn access_is_asked_for_by_the_one_button() {
    let offscreen = Offscreen::new().unwrap();
    let world = World::quiet(Lang::Nl).with_notifications(State::Waiting);
    let mut bench = open(&offscreen, world);
    assert_eq!(bench.name(ALLOW), "Toegang geven");
    assert_eq!(*asked(&bench.click(ALLOW)), NotificationsEffect::Ask);
}

#[test]
fn an_app_that_would_not_open_says_why() {
    let offscreen = Offscreen::new().unwrap();
    let bench = open(&offscreen, busy(Lang::Nl));
    let sentence = OpenError::Failed(5).sentence(Lang::Nl);
    assert_eq!(bench.name(TROUBLE), sentence);
}

#[test]
fn the_keyboard_reaches_every_line_and_the_wheel_scrolls() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, busy(Lang::Nl));
    let listed = bench.world.notifications.as_ref().unwrap();
    let (key, ids) = listed
        .center
        .groups()
        .iter()
        .find_map(|group| match &group.lines {
            crate::notifications::Lines::Shown(lines) if lines.len() > 5 => {
                let ids: Vec<u64> = lines.iter().map(|line| line.id).collect();
                Some((group.key.to_owned(), ids))
            }
            _ => None,
        })
        .unwrap();
    bench.click(APP.child(&key));
    let first = LINE.item(ids[0]);
    for _ in 0..20 {
        if bench.focused() == Some(first) {
            break;
        }
        bench.key(Key::Tab);
    }
    assert_eq!(bench.focused(), Some(first));
    bench.key(Key::End);
    bench.settle();
    let last = LINE.item(*ids.last().unwrap());
    assert_eq!(bench.focused(), Some(last));
    assert!(bench.element(last).visible.height() > 0.0);
    assert!(matches!(
        asked(&bench.key(Key::Enter)),
        NotificationsEffect::Open(_)
    ));

    let before = bench.element(last).rect.top();
    let at = bench.element(last).rect.center();
    bench.act(Input::Wheel(Wheel { at, dx: 0, dy: 240 }));
    bench.settle();
    assert!(bench.element(last).rect.top() > before);
}

#[test]
fn a_list_at_rest_draws_nothing_and_ages_by_the_minute() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, full(Lang::Nl));
    let needs = bench.draw();
    assert!(!needs.animating && needs.wake_at.is_some());
    assert_eq!(age(Lang::Nl, 1), "nu");
    assert_eq!(age(Lang::Nl, 12 * MINUTE_MS + 1), "12 min");
}

#[test]
fn the_icon_of_an_app_opens_it_and_its_row_still_chooses_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut world = full(Lang::Nl);
    let listed = world.notifications.as_ref().unwrap();
    let groups = listed.center.groups();
    let (key, app) = (groups[1].key.to_owned(), groups[1].app_id.to_owned());
    // The samples name plain programs, which need a window to be gone to.
    world.windows.push(crate::calls::OpenWindow {
        id: crate::calls::WindowId(9),
        process: app.clone(),
        title: app.clone(),
        class: String::new(),
    });
    let mut bench = Bench::open(&offscreen, world, PageId::Notifications);
    let row = APP.child(&key);
    match bench.click(crate::pages::badge::id(row)).as_slice() {
        [Effect::Notifications(NotificationsEffect::Open(opened))] => assert_eq!(*opened, app),
        other => panic!("{other:?}"),
    }
    assert!(bench.click(row).is_empty());
}
