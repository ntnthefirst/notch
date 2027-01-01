//! What can be done with an event: opening, changing, deleting and
//! putting it back, being warned of it, and joining it.

use super::*;

/// Opens the first event of the user's own on the day `by` days from now.
fn open_event(bench: &mut Bench<'_>, by: i32) {
    if by != 0 {
        wheel(bench, sheet::DAYS, by);
    }
    let event = own_event(bench);
    bring_into_view(bench, event);
    bench.click(event);
    bench.settle();
    assert!(bench.has(detail::DETAIL));
}

#[test]
fn an_event_of_the_user_is_changed_by_typing_and_deleted_in_one_click() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    open_event(&mut bench, 0);
    bench.click(detail::EDIT);
    bench.settle();
    assert_eq!(bench.focused(), Some(entry::FIELD));
    assert!(bench.has(entry::PREVIEW));
    bench.key(Key::End);
    bench.enter(" af");
    let effects = asked(&bench.key(Key::Enter));
    let [CalendarEffect::Change(_, draft)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert!(draft.summary.ends_with("af"), "the words went elsewhere");
    open_event(&mut bench, 0);
    let effects = asked(&bench.click(detail::DELETE));
    assert!(matches!(effects[..], [CalendarEffect::Delete(_)]));
    bench.settle();
    assert!(!bench.has(detail::DETAIL));
}

#[test]
fn deleting_something_that_repeats_asks_which() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    // Swimming, every Thursday.
    open_event(&mut bench, 2);
    assert!(asked(&bench.click(detail::DELETE)).is_empty());
    bench.settle();
    // Escape takes the question away and leaves the event open.
    bench.key(Key::Escape);
    bench.settle();
    assert!(!bench.has(detail::ALL));
    bench.click(detail::DELETE);
    bench.settle();
    let effects = asked(&bench.click(detail::ONLY_THIS));
    assert!(matches!(effects[..], [CalendarEffect::Skip(..)]));
}

#[test]
fn a_reminder_is_one_click() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::new(Lang::Nl));
    open_event(&mut bench, 0);
    let effects = asked(&bench.click(detail::REMIND.item(2)));
    let [CalendarEffect::Remind(_, reminder)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(*reminder, words::reminder_at(false, 2));
}

#[test]
fn a_meeting_that_is_about_to_start_is_joined_from_its_row() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::before_meeting(Lang::Nl));
    assert_eq!(bench.element(agenda::JOIN).role, Role::Button);
    let effects = bench.click(agenda::JOIN);
    assert!(matches!(effects[..], [Effect::OpenLink(_)]));
    // It belongs to another calendar: it can be looked at, not changed.
    bench.world = World::new(Lang::Nl);
    bench.settle();
    assert!(!bench.has(agenda::JOIN));
}

#[test]
fn what_is_over_is_dimmed_and_what_goes_on_keeps_its_place_on_top() {
    let offscreen = Offscreen::new().unwrap();
    let world = World::new(Lang::Nl).at(minutes(120));
    let mut bench = open(&offscreen, world);
    bench.settle();
    let now = bench.world.wall().instant();
    let agenda = bench.world.calendar.agenda();
    let items = agenda::items(&agenda, today(), today(), now);
    let first = items
        .iter()
        .position(|item| item.phase != Phase::Past && !item.fills_day());
    let list = bench.element(CALENDAR.child("agenda")).rect;
    let row = bench.element(agenda::event_id(first.unwrap())).rect;
    assert!(row.bottom() <= list.bottom() + 1.0 && row.top() >= list.top() - 1.0);
}

#[test]
fn the_calendars_lead_to_their_settings_and_can_be_fetched_again() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, World::quiet(Lang::Nl));
    assert!(!bench.has(sources::REFRESH));
    let effects = asked(&bench.click(sources::SOURCES));
    assert_eq!(effects, [CalendarEffect::Settings]);
    bench.world = World::new(Lang::Nl).with_calendar(State::Failing);
    bench.settle();
    let told = bench.name(sources::SOURCES).to_owned();
    assert_eq!(told, Failure::Offline.sentence(Lang::Nl));
    let effects = asked(&bench.click(sources::REFRESH));
    assert_eq!(effects, [CalendarEffect::Refresh]);
}

#[test]
fn what_was_deleted_can_be_put_back() {
    let offscreen = Offscreen::new().unwrap();
    let mut world = World::new(Lang::Nl);
    world.notice = Some(Notice::Deleted("Boodschappen"));
    let mut bench = open(&offscreen, world);
    let effects = asked(&bench.click(notice::UNDO));
    assert_eq!(effects, [CalendarEffect::Undo]);
}

#[test]
fn the_question_what_to_delete_has_room() {
    let offscreen = Offscreen::new().unwrap();
    for lang in Lang::ALL {
        for text in review::TEXTS {
            let mut bench = open(&offscreen, World::new(lang));
            bench.host.set_text_scale(text);
            open_event(&mut bench, 2);
            bench.click(detail::DELETE);
            bench.settle();
            assert!(bench.has(detail::ALL));
            let at = format!("{lang:?}, text {text}");
            review::check(&bench, PageId::Calendar, lang, &at);
        }
    }
}
