//! Which pages stand in the row: those with a use, the one that is open,
//! and those that were asked for.

use super::*;

/// The pages the user starts something on, in the order of the settings.
const ALWAYS: [PageId; 4] = [PageId::Home, PageId::Calendar, PageId::Notes, PageId::Focus];

/// A panel with every page and nothing going on, open on the page the
/// settings say.
fn arrive<'a>(offscreen: &'a Offscreen, settings: &PageSettings) -> Bench<'a> {
    let mut bench = Bench::new(offscreen, World::quiet(Lang::Nl));
    bench.host.set_pages(settings);
    begin(&mut bench);
    bench
}

fn begin(bench: &mut Bench<'_>) {
    let host = &mut bench.host;
    bench.world.lend(1.0, |cx| host.arrive(cx));
    bench.settle();
}

fn play(bench: &mut Bench<'_>) {
    bench.world.media = World::new(Lang::Nl).media;
    bench.settle();
}

fn fall_silent(bench: &mut Bench<'_>) {
    bench.world.media = None;
    bench.settle();
}

fn shows(bench: &Bench<'_>, page: PageId) -> bool {
    bench.host.pages().contains(&page)
}

#[test]
fn only_the_pages_with_a_use_stand_in_the_row() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = arrive(&offscreen, &PageSettings::default());
    assert_eq!(bench.host.pages(), ALWAYS);
    assert!(!bench.has(tab(PageId::Media)));
    // At rest nothing is drawn for it.
    assert!(!bench.draw().animating);
}

#[test]
fn switched_off_every_page_stands_in_the_row() {
    let offscreen = Offscreen::new().unwrap();
    let settings = PageSettings {
        only_useful: false,
        ..PageSettings::default()
    };
    let bench = arrive(&offscreen, &settings);
    assert_eq!(bench.host.pages(), PageId::ALL);
}

#[test]
fn a_page_that_appears_does_not_move_the_strip_off_the_open_one() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = arrive(&offscreen, &PageSettings::default());
    bench.click(tab(PageId::Notes));
    bench.settle();
    play(&mut bench);
    assert!(shows(&bench, PageId::Media));
    assert_eq!(bench.host.current(), Some(PageId::Notes));
    assert!(bench.element(tab(PageId::Notes)).selected);
}

#[test]
fn the_open_page_stays_until_the_user_leaves_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = arrive(&offscreen, &PageSettings::default());
    play(&mut bench);
    bench.click(tab(PageId::Media));
    bench.settle();
    fall_silent(&mut bench);
    assert_eq!(bench.host.current(), Some(PageId::Media));
    assert!(shows(&bench, PageId::Media));
    // A click on a tab is not asking for the page: it goes once left.
    bench.click(tab(PageId::Home));
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Home));
    assert!(!shows(&bench, PageId::Media));
}

#[test]
fn a_page_asked_for_before_opening_shows_and_stays_until_the_panel_closes() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = Bench::new(&offscreen, World::quiet(Lang::Nl));
    // A shortcut, a notice on the small notch, the pipe.
    bench.host.open(Some(PageId::Tray));
    begin(&mut bench);
    assert_eq!(bench.host.current(), Some(PageId::Tray));
    bench.click(tab(PageId::Home));
    bench.settle();
    assert!(shows(&bench, PageId::Tray));
    bench.host.hide();
    begin(&mut bench);
    assert!(!shows(&bench, PageId::Tray));
}

#[test]
fn going_to_a_page_without_a_use_gives_it_a_tab() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = arrive(&offscreen, &PageSettings::default());
    // A tile on home, or a part of the app, while the panel is open.
    let host = &mut bench.host;
    bench.world.lend(1.0, |cx| host.go_to(PageId::Widgets, cx));
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Widgets));
    assert!(bench.element(tab(PageId::Widgets)).selected);
    bench.click(tab(PageId::Notes));
    bench.settle();
    assert!(shows(&bench, PageId::Widgets));
}

#[test]
fn a_page_that_is_switched_off_is_not_shown_for_anyone() {
    let offscreen = Offscreen::new().unwrap();
    let mut settings = PageSettings::default();
    settings.set_enabled(PageId::Tray, false);
    let mut bench = arrive(&offscreen, &settings);
    let files = Offer::Files(Vec::new());
    assert_eq!(bench.host.page_for(&files), None);
    let host = &mut bench.host;
    bench.world.lend(1.0, |cx| host.go_to(PageId::Tray, cx));
    bench.settle();
    assert!(!shows(&bench, PageId::Tray));
}

#[test]
fn files_dragged_over_the_open_panel_bring_out_the_tray() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = arrive(&offscreen, &PageSettings::default());
    let files = Offer::Files(Vec::new());
    assert_eq!(bench.host.page_for(&files), Some(PageId::Tray));
    bench.hover(&files, PANEL.center());
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Tray));
    assert!(shows(&bench, PageId::Tray));
}

#[test]
fn the_panel_opens_on_the_first_page_when_the_chosen_one_has_no_use() {
    let offscreen = Offscreen::new().unwrap();
    let settings = PageSettings {
        opens: Opens(Some(PageId::Media)),
        remember: false,
        ..PageSettings::default()
    };
    let mut bench = arrive(&offscreen, &settings);
    assert_eq!(bench.host.current(), Some(PageId::Home));
    bench.host.hide();
    bench.world = World::new(Lang::Nl);
    begin(&mut bench);
    assert_eq!(bench.host.current(), Some(PageId::Media));
}

#[test]
fn pages_that_all_wait_still_leave_one_to_look_at() {
    let offscreen = Offscreen::new().unwrap();
    let bench = arrive(&offscreen, &only(&[PageId::Media, PageId::Ai]));
    assert_eq!(bench.host.pages(), [PageId::Media]);
}

#[test]
fn the_panel_opens_again_on_the_page_that_was_open_last() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = arrive(&offscreen, &PageSettings::default());
    assert_eq!(bench.host.current(), Some(PageId::Home));
    bench.click(tab(PageId::Notes));
    bench.settle();
    bench.host.hide();
    assert_eq!(bench.host.last(), Some(PageId::Notes));
    // Nothing that happens while it is hidden makes it forget.
    bench.host.hide();
    bench.host.set_pages(&PageSettings::default());
    begin(&mut bench);
    assert_eq!(bench.host.current(), Some(PageId::Notes));
}

#[test]
fn a_last_page_without_a_use_makes_way_for_the_first() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = arrive(&offscreen, &PageSettings::default());
    play(&mut bench);
    bench.click(tab(PageId::Media));
    bench.settle();
    bench.host.hide();
    fall_silent(&mut bench);
    bench.host.hide();
    begin(&mut bench);
    assert_eq!(bench.host.current(), Some(PageId::Home));
}

#[test]
fn after_a_restart_the_settings_say_which_page_was_last() {
    let offscreen = Offscreen::new().unwrap();
    let mut settings = PageSettings {
        last: Opens(Some(PageId::Focus)),
        ..PageSettings::default()
    };
    let bench = arrive(&offscreen, &settings);
    assert_eq!(bench.host.current(), Some(PageId::Focus));
    settings.remember = false;
    let bench = arrive(&offscreen, &settings);
    assert_eq!(bench.host.current(), Some(PageId::Home));
}
