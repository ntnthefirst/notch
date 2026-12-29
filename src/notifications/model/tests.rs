use super::*;

pub(super) const MAIL: &str = "Microsoft.OutlookForWindows_8wekyb3d8bbwe!Mail";
pub(super) const CHAT: &str = "5319275A.WhatsAppDesktop_cv1g1ganwjh2r!App";

pub(super) fn note(id: u64, app_id: &str, arrived: u64) -> Notification {
    let app_name = match app_id {
        MAIL => "Outlook",
        CHAT => "WhatsApp",
        other => other,
    };
    Notification {
        id,
        app_id: app_id.to_owned(),
        app_name: app_name.to_owned(),
        title: Content::new(format!("title {id}")),
        body: Content::new(format!("body {id}")),
        arrived_unix_ms: arrived,
    }
}

/// A center that has already looked once, at nothing.
pub(super) fn primed() -> Center {
    let mut center = Center::new();
    assert!(center.sync(Vec::new(), Focus::Off).is_empty());
    center
}

pub(super) fn ids(arrivals: &[Arrival]) -> Vec<u64> {
    arrivals.iter().map(|arrival| arrival.id).collect()
}

/// Each group as its app name, its count and the ids of its lines.
pub(super) fn shape(center: &Center) -> Vec<(String, usize, Vec<u64>)> {
    center
        .groups()
        .into_iter()
        .map(|group| {
            let lines = match group.lines {
                Lines::Hidden => Vec::new(),
                Lines::Shown(lines) => lines.iter().map(|line| line.id).collect(),
            };
            (group.app_name.to_owned(), group.count, lines)
        })
        .collect()
}

pub(super) fn group(name: &str, lines: &[u64]) -> (String, usize, Vec<u64>) {
    (name.to_owned(), lines.len(), lines.to_vec())
}

#[test]
fn what_was_there_before_the_first_look_is_shown_but_not_new() {
    let mut center = Center::new();
    let arrivals = center.sync(vec![note(1, MAIL, 100), note(2, CHAT, 200)], Focus::Off);
    assert!(arrivals.is_empty());
    assert_eq!(center.count(), 2);

    let arrivals = center.sync(
        vec![note(1, MAIL, 100), note(2, CHAT, 200), note(3, MAIL, 300)],
        Focus::Off,
    );
    assert_eq!(
        arrivals,
        [Arrival {
            id: 3,
            app_id: MAIL.to_owned(),
            app_name: "Outlook".to_owned(),
            held: false,
        }]
    );
}

#[test]
fn notifications_are_grouped_by_app_newest_first() {
    let mut center = primed();
    let arrivals = center.sync(
        vec![
            note(1, MAIL, 100),
            note(4, MAIL, 400),
            note(2, CHAT, 200),
            note(3, CHAT, 300),
            note(5, "Discord", 250),
        ],
        Focus::Off,
    );
    // Told oldest first, whatever order Windows listed them in.
    assert_eq!(ids(&arrivals), [1, 2, 5, 3, 4]);
    assert_eq!(
        shape(&center),
        [
            group("Outlook", &[4, 1]),
            group("WhatsApp", &[3, 2]),
            group("Discord", &[5]),
        ]
    );

    let groups = center.groups();
    let first = groups.first().unwrap();
    assert_eq!(first.app_id, MAIL);
    assert_eq!(first.key, MAIL.to_lowercase());
    assert_eq!(first.newest_unix_ms, 400);
    let Lines::Shown(lines) = &first.lines else {
        panic!("content is shown");
    };
    assert_eq!(lines.first().unwrap().title.as_str(), "title 4");
    assert_eq!(lines.first().unwrap().body.as_str(), "body 4");
}

#[test]
fn apps_are_grouped_whatever_the_case_of_their_id() {
    let mut center = primed();
    center.sync(
        vec![
            note(1, "com.Example.App", 100),
            note(2, "COM.example.app", 200),
        ],
        Focus::Off,
    );
    assert_eq!(center.groups().len(), 1);
    assert_eq!(center.count(), 2);
}

#[test]
fn what_windows_drops_is_dropped_here_too() {
    let mut center = primed();
    center.sync(vec![note(1, MAIL, 100), note(2, CHAT, 200)], Focus::Off);
    let arrivals = center.sync(vec![note(2, CHAT, 200)], Focus::Off);
    assert!(arrivals.is_empty());
    assert_eq!(shape(&center), [group("WhatsApp", &[2])]);
}

#[test]
fn a_notification_listed_twice_counts_once() {
    let mut center = primed();
    let arrivals = center.sync(vec![note(1, MAIL, 100), note(1, MAIL, 100)], Focus::Off);
    assert_eq!(ids(&arrivals), [1]);
    assert_eq!(center.count(), 1);
}

#[test]
fn a_dismissed_notification_stays_away_while_windows_lists_it() {
    let mut center = primed();
    let listed = || vec![note(1, MAIL, 100), note(2, MAIL, 200), note(3, CHAT, 300)];
    center.sync(listed(), Focus::Off);

    assert!(center.dismiss(2));
    assert!(!center.dismiss(2));
    assert!(!center.dismiss(99));
    assert_eq!(
        shape(&center),
        [group("WhatsApp", &[3]), group("Outlook", &[1])]
    );

    assert!(center.sync(listed(), Focus::Off).is_empty());
    assert_eq!(center.count(), 2);
}

#[test]
fn a_whole_app_or_everything_can_be_dismissed() {
    let mut center = primed();
    let listed = || vec![note(1, MAIL, 100), note(2, MAIL, 200), note(3, CHAT, 300)];
    center.sync(listed(), Focus::Off);

    assert_eq!(center.dismiss_app(&MAIL.to_uppercase()), 2);
    assert_eq!(shape(&center), [group("WhatsApp", &[3])]);
    assert_eq!(center.dismiss_all(), 1);
    assert_eq!(center.dismiss_all(), 0);
    assert!(center.groups().is_empty());

    center.sync(listed(), Focus::Off);
    assert_eq!(center.count(), 0);
    // Something new from the same app is shown again.
    let mut more = listed();
    more.push(note(4, MAIL, 400));
    assert_eq!(ids(&center.sync(more, Focus::Off)), [4]);
    assert_eq!(shape(&center), [group("Outlook", &[4])]);
}

#[test]
fn dismissals_are_forgotten_once_windows_drops_the_notification() {
    let mut center = primed();
    center.sync(vec![note(1, MAIL, 100)], Focus::Off);
    center.dismiss(1);
    center.sync(Vec::new(), Focus::Off);
    assert!(center.dismissed.is_empty());
}

#[test]
fn a_muted_app_is_dropped_and_never_taken_in() {
    let mut center = primed();
    let key = MAIL.to_lowercase();
    center.sync(vec![note(1, MAIL, 100), note(2, CHAT, 200)], Focus::Off);

    assert!(center.set_muted(&key, true));
    assert!(center.is_muted(MAIL));
    assert_eq!(center.muted().collect::<Vec<_>>(), [key.as_str()]);
    assert_eq!(shape(&center), [group("WhatsApp", &[2])]);

    let arrivals = center.sync(
        vec![note(1, MAIL, 100), note(2, CHAT, 200), note(3, MAIL, 300)],
        Focus::On,
    );
    assert!(arrivals.is_empty());
    assert_eq!(center.count(), 1);
    assert_eq!(center.held_count(), 0);
}

#[test]
fn an_unmuted_app_comes_back_without_being_announced() {
    let mut center = primed();
    center.set_muted(MAIL, true);
    let listed = || vec![note(1, MAIL, 100), note(2, MAIL, 200)];
    center.sync(listed(), Focus::Off);
    assert_eq!(center.count(), 0);

    assert!(center.set_muted(MAIL, false));
    assert!(!center.is_muted(MAIL));
    assert!(center.sync(listed(), Focus::Off).is_empty());
    assert_eq!(shape(&center), [group("Outlook", &[2, 1])]);
}

#[test]
fn an_app_without_an_id_is_muted_by_its_name() {
    let mut center = primed();
    let unnamed = |id, arrived| Notification {
        app_id: String::new(),
        app_name: "Some Tool".to_owned(),
        ..note(id, "", arrived)
    };
    center.sync(vec![unnamed(1, 100)], Focus::Off);
    let key = center.groups().first().unwrap().key.to_owned();
    assert_eq!(key, "some tool");
    assert!(center.set_muted(&key, true));
    assert!(
        center
            .sync(vec![unnamed(1, 100), unnamed(2, 200)], Focus::Off)
            .is_empty()
    );
    assert_eq!(center.count(), 0);
    // An app with no name at all cannot be muted.
    assert!(!center.set_muted("", true));
}

#[test]
fn only_so_many_apps_can_be_muted() {
    let mut center = Center::new();
    for index in 0..limits::MUTED_MAX {
        assert!(center.set_muted(&format!("app{index}"), true));
    }
    assert!(!center.set_muted("one.too.many", true));
    assert!(center.set_muted("app0", true));
    assert!(center.set_muted("app0", false));
    assert!(center.set_muted("one.too.many", true));
    assert_eq!(center.muted().count(), limits::MUTED_MAX);
}

#[test]
fn hide_content_mode_shows_the_app_and_the_count_only() {
    let mut center = primed();
    center.sync(vec![note(1, MAIL, 100), note(2, MAIL, 200)], Focus::Off);
    center.set_hide_content(true);
    assert!(center.hides_content());

    let groups = center.groups();
    let group = groups.first().unwrap();
    assert_eq!(group.app_name, "Outlook");
    assert_eq!(group.count, 2);
    assert_eq!(group.lines, Lines::Hidden);
    // The words are not merely hidden, they are gone.
    assert!(
        center
            .entries
            .iter()
            .all(|entry| entry.note.title.is_empty())
    );
    assert!(
        center
            .entries
            .iter()
            .all(|entry| entry.note.body.is_empty())
    );

    center.sync(
        vec![note(1, MAIL, 100), note(2, MAIL, 200), note(3, CHAT, 300)],
        Focus::Off,
    );
    assert!(
        center
            .entries
            .iter()
            .all(|entry| entry.note.title.is_empty())
    );
    assert_eq!(center.count(), 3);
}

#[test]
fn the_words_come_back_with_the_next_list_after_hiding_ends() {
    let mut center = primed();
    center.set_hide_content(true);
    center.sync(vec![note(1, MAIL, 100)], Focus::Off);
    center.set_hide_content(false);
    assert!(center.sync(vec![note(1, MAIL, 100)], Focus::Off).is_empty());
    let groups = center.groups();
    let Lines::Shown(lines) = &groups.first().unwrap().lines else {
        panic!("content is shown again");
    };
    assert_eq!(lines.first().unwrap().title.as_str(), "title 1");
}

#[test]
fn the_whole_center_is_formatted_without_a_word_of_content() {
    let mut center = primed();
    center.sync(vec![note(1, MAIL, 100)], Focus::Off);
    let text = format!("{center:?} {:?}", center.groups());
    assert!(text.contains("Outlook"));
    assert!(!text.contains("title 1"));
    assert!(!text.contains("body 1"));
}
