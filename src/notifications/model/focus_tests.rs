//! Holding notifications during a focus session, and staying within
//! bounds.

use super::tests::{CHAT, MAIL, group, ids, note, primed, shape};
use super::*;
use crate::focus::{NudgeRules, Session};
use crate::theme::clock::MINUTE_MS;

#[test]
fn a_focus_session_holds_what_arrives_and_gives_it_back_in_order() {
    let mut center = primed();
    center.sync(vec![note(1, MAIL, 100)], Focus::Off);
    let mut session = Session::start(25 * MINUTE_MS, NudgeRules::new::<&str>(&[], 0, 0), 1_000);

    let mut listed = vec![
        note(1, MAIL, 100),
        note(2, CHAT, 2_000),
        note(3, MAIL, 3_000),
    ];
    let arrivals = center.sync(listed.clone(), Focus::On);
    assert_eq!(ids(&arrivals), [2, 3]);
    assert!(arrivals.iter().all(|arrival| arrival.held));
    for arrival in &arrivals {
        session.hold(&arrival.app_name, arrival.id);
    }
    listed.push(note(4, CHAT, 4_000));
    for arrival in center.sync(listed.clone(), Focus::On) {
        session.hold(&arrival.app_name, arrival.id);
    }

    // Only what was there before the session is shown meanwhile.
    assert_eq!(shape(&center), [group("Outlook", &[1])]);
    assert_eq!(center.held_count(), 3);
    assert_eq!(center.count(), 1);

    let ended = session.finish(26 * MINUTE_MS);
    assert_eq!(ended.summary.held, 3);
    let released = center.release(&ended.released);
    assert_eq!(ids(&released), [2, 3, 4]);
    assert!(released.iter().all(|arrival| !arrival.held));
    assert_eq!(center.held_count(), 0);
    assert_eq!(
        shape(&center),
        [group("WhatsApp", &[4, 2]), group("Outlook", &[3, 1])]
    );
    assert!(center.release(&ended.released).is_empty());
}

#[test]
fn held_notifications_stay_held_from_one_look_to_the_next() {
    let mut center = primed();
    let listed = || vec![note(1, MAIL, 100)];
    assert_eq!(ids(&center.sync(listed(), Focus::On)), [1]);
    // The session is over, but nobody released anything yet.
    assert!(center.sync(listed(), Focus::Off).is_empty());
    assert_eq!(center.held_count(), 1);
    assert_eq!(center.count(), 0);
}

#[test]
fn release_also_lets_go_of_what_the_session_lost_count_of() {
    let mut center = primed();
    center.sync(
        vec![note(1, MAIL, 100), note(2, CHAT, 200), note(3, MAIL, 300)],
        Focus::On,
    );
    let handed_back = [HeldNotification {
        app: "outlook".to_owned(),
        id: 3,
    }];
    assert_eq!(ids(&center.release(&handed_back)), [3, 1, 2]);
    assert_eq!(center.held_count(), 0);
}

#[test]
fn what_windows_dropped_during_focus_is_not_given_back() {
    let mut center = primed();
    center.sync(vec![note(1, MAIL, 100), note(2, CHAT, 200)], Focus::On);
    center.sync(vec![note(2, CHAT, 200)], Focus::On);
    let handed_back = [1, 2].map(|id| HeldNotification {
        app: String::new(),
        id,
    });
    assert_eq!(ids(&center.release(&handed_back)), [2]);
}

#[test]
fn dismissing_everything_leaves_held_notifications_alone() {
    let mut center = primed();
    center.sync(vec![note(1, MAIL, 100)], Focus::Off);
    center.sync(vec![note(1, MAIL, 100), note(2, MAIL, 200)], Focus::On);
    assert_eq!(center.dismiss_all(), 1);
    assert_eq!(center.dismiss_app(MAIL), 0);
    assert_eq!(center.held_count(), 1);
    assert_eq!(ids(&center.release(&[])), [2]);
}

#[test]
fn memory_stays_bounded_under_a_flood() {
    let mut center = primed();
    let per_app = limits::ITEMS_PER_APP_MAX as u64;
    let flood: Vec<Notification> = (0..per_app + 30)
        .map(|id| note(id, MAIL, 1_000 + id))
        .collect();
    let arrivals = center.sync(flood, Focus::Off);
    assert_eq!(arrivals.len(), limits::ITEMS_PER_APP_MAX);
    // The newest are the ones that are kept.
    assert_eq!(ids(&arrivals).first(), Some(&30));
    assert_eq!(center.count(), limits::ITEMS_PER_APP_MAX);

    let many_apps: Vec<Notification> = (0..2 * limits::ITEMS_MAX as u64)
        .map(|id| note(10_000 + id, &format!("app{id}"), 50_000 + id))
        .collect();
    center.sync(many_apps, Focus::Off);
    assert_eq!(center.count(), limits::ITEMS_MAX);
    assert_eq!(center.groups().len(), limits::ITEMS_MAX);
}

#[test]
fn an_older_notification_that_moves_up_is_not_announced() {
    let mut center = primed();
    let per_app = limits::ITEMS_PER_APP_MAX as u64;
    let listed: Vec<Notification> = (0..per_app + 1)
        .map(|id| note(id, MAIL, 1_000 + id))
        .collect();
    center.sync(listed.clone(), Focus::Off);
    // The newest goes away in Windows, so the one that did not fit does.
    let without_newest: Vec<Notification> = listed
        .into_iter()
        .filter(|note| note.id != per_app)
        .collect();
    assert!(center.sync(without_newest, Focus::Off).is_empty());
    assert_eq!(center.count(), limits::ITEMS_PER_APP_MAX);
    assert!(center.entries.iter().any(|entry| entry.note.id == 0));
}

#[test]
fn only_so_many_dismissals_are_remembered() {
    let mut center = primed();
    for round in 0..(limits::DISMISSED_MAX as u64 / 10 + 5) {
        let listed: Vec<Notification> = (0..10)
            .map(|n| note(round * 10 + n, &format!("app{n}"), round))
            .collect();
        let mut all: Vec<Notification> = (0..round * 10).map(|id| note(id, "old", 0)).collect();
        all.extend(listed);
        center.sync(all, Focus::Off);
        center.dismiss_all();
    }
    assert_eq!(center.dismissed.len(), limits::DISMISSED_MAX);
}
