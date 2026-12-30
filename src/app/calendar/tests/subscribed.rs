//! Calendars that are added by their link.

use super::*;

#[test]
fn a_calendar_is_fetched_named_and_kept_with_its_link_sealed() {
    let mut fixture = Fixture::new("calendars-link");
    fixture.network.answer(ok(FEED));
    let id = fixture.subscribe();
    assert_eq!(fixture.network.asked(), [LINK]);
    assert_eq!(fixture.titles(), ["Weekoverleg"]);
    let listed = fixture.calendars.listed.clone();
    assert_eq!((listed[0].name.as_str(), listed[0].id), ("Werk", id));
    assert_eq!(listed[0].standing, Standing::Fresh);

    // Offline after a restart: what was there still shows, and why it is
    // old is told.
    let fixture = fixture.restart();
    assert_eq!(fixture.titles(), ["Weekoverleg"]);
    let listed = &fixture.calendars.listed;
    assert_eq!(listed[0].name, "Werk");
    assert!(matches!(listed[0].standing, Standing::Failed(_)));
    let folder = fixture.dir.data_dir().root().join("calendar");
    let names = TestDir::names_in(&folder);
    assert!(names.contains(&"calendars.json".to_owned()), "{names:?}");
    for name in names {
        let bytes = std::fs::read(folder.join(name)).unwrap();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        assert!(!text.contains("private-secret"));
    }
    let lent = fixture.calendars.lend();
    let shown = format!("{:?} {:?}", lent.planner(), lent.state());
    for secret in ["private-secret", "Weekoverleg", "Werk"] {
        assert!(!shown.contains(secret));
    }
}

#[test]
fn a_calendar_that_is_removed_leaves_nothing_behind() {
    let mut fixture = Fixture::new("calendars-remove");
    fixture.network.answer(ok(FEED));
    let id = fixture.subscribe();
    fixture.calendars.restyle(id, "Kantoor", 5).unwrap();
    fixture.settle();
    assert_eq!(fixture.calendars.listed[0].colour, 5);
    fixture.calendars.unsubscribe(id).unwrap();
    fixture.settle();
    assert!(fixture.titles().is_empty());
    let fixture = fixture.restart();
    assert!(fixture.calendars.listed.is_empty());
    let left = TestDir::names_in(&fixture.dir.data_dir().root().join("calendar"));
    assert!(!left.iter().any(|name| name.contains("feed-")), "{left:?}");
}

#[test]
fn a_calendar_that_is_too_large_fails_with_a_sentence() {
    let mut fixture = Fixture::new("calendars-large");
    fixture.network.answer(ok("not a calendar"));
    fixture.subscribe();
    let listed = &fixture.calendars.listed;
    let Standing::Failed(failure) = listed[0].standing else {
        panic!("{listed:?}");
    };
    assert!(!failure.sentence(Lang::Nl).is_empty());
    // Asking again fetches at once, within the size a feed may have.
    fixture.network.answer(ok(FEED));
    fixture.take(CalendarEffect::Refresh);
    assert_eq!(fixture.titles(), ["Weekoverleg"]);
    let requests = fixture.network.requests();
    assert!(requests.iter().all(|it| it.max_bytes == MAX_FEED_BYTES));
}

#[test]
fn only_the_settings_are_left_to_the_app() {
    let mut fixture = Fixture::new("calendars-settings");
    assert_eq!(fixture.take(CalendarEffect::Settings), Asked::Settings);
    assert_eq!(fixture.take(CalendarEffect::Refresh), Asked::Nothing);
}
