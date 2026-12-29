use super::*;
use crate::strings::Lang;
use crate::theme::clock::{HOUR_MS, MINUTE_MS, SECOND_MS};

const MIN: u64 = MINUTE_MS;
/// Sessions in these tests start a while after the clock's zero.
const START: u64 = 7 * HOUR_MS;

fn at(minutes: u64) -> u64 {
    START + minutes * MIN
}

fn session(minutes: u64) -> Session {
    let rules = NudgeRules::new(&["discord.exe"], MIN, 10 * MIN);
    Session::start(minutes * MIN, rules, START)
}

fn held(app: &str, id: u64) -> HeldNotification {
    HeldNotification {
        app: app.to_owned(),
        id,
    }
}

enum Step {
    Look,
    Pause,
    Resume,
    Extend(u64),
}

#[test]
fn an_undisturbed_session_runs_its_length() {
    let session = session(25);
    assert_eq!(session.length_ms(), 25 * MIN);
    assert_eq!(session.phase(at(0)), Phase::Running);
    assert_eq!(session.progress(at(0)), 0.0);
    assert_eq!(session.remaining_ms(at(10)), 15 * MIN);
    assert_eq!(session.progress(at(10)), 0.4);
    assert_eq!(session.ends_at_ms(), Some(at(25)));
    assert_eq!(session.phase(at(25)), Phase::Done);
    assert_eq!(session.progress(at(25)), 1.0);

    let ended = session.finish(at(25));
    assert!(ended.released.is_empty());
    assert_eq!(
        ended.summary,
        Summary {
            planned_ms: 25 * MIN,
            focused_ms: 25 * MIN,
            completed: true,
            pauses: 0,
            paused_ms: 0,
            held: 0,
            held_by_app: Vec::new(),
            nudges: 0,
        }
    );
}

#[test]
fn a_timeline_with_pauses_and_an_extension() {
    use Phase::{Done, Paused, Running};
    use Step::{Extend, Look, Pause, Resume};
    let mut session = session(25);
    // Minute, what happens, then: phase, minutes focused, minutes left, and
    // the minute it will end at if nothing else happens.
    let timeline = [
        (0, Look, Running, 0, 25, Some(25)),
        (10, Pause, Paused, 10, 15, None),
        (14, Look, Paused, 10, 15, None),
        (15, Resume, Running, 10, 15, Some(30)),
        (20, Look, Running, 15, 10, Some(30)),
        (22, Pause, Paused, 17, 8, None),
        (23, Extend(5), Paused, 17, 13, None),
        (30, Resume, Running, 17, 13, Some(43)),
        (40, Extend(2), Running, 27, 5, Some(45)),
        (44, Look, Running, 31, 1, Some(45)),
        (45, Look, Done, 32, 0, Some(45)),
        (50, Look, Done, 32, 0, Some(45)),
    ];
    for (minute, step, phase, focused, left, ends) in timeline {
        let now = at(minute);
        match step {
            Look => {}
            Pause => assert!(session.pause(now), "minute {minute}"),
            Resume => assert!(session.resume(now), "minute {minute}"),
            Extend(minutes) => session.extend(minutes * MIN, now),
        }
        assert_eq!(session.phase(now), phase, "minute {minute}");
        assert_eq!(session.remaining_ms(now), left * MIN, "minute {minute}");
        assert_eq!(session.ends_at_ms(), ends.map(at), "minute {minute}");
        let planned = session.length_ms();
        assert_eq!(planned - session.remaining_ms(now), focused * MIN);
        let ring = (focused * MIN) as f32 / planned as f32;
        assert!(
            (session.progress(now) - ring).abs() < 1e-6,
            "minute {minute}"
        );
    }

    let summary = session.finish(at(50)).summary;
    assert_eq!(summary.planned_ms, 32 * MIN);
    assert_eq!(summary.focused_ms, 32 * MIN);
    assert!(summary.completed);
    assert_eq!(summary.pauses, 2);
    assert_eq!(summary.paused_ms, (5 + 8) * MIN);
}

#[test]
fn the_ring_never_runs_backwards_except_when_the_session_grows() {
    let mut session = session(30);
    let mut previous = 0.0;
    for second in 0..=40 * 60 {
        let now = START + second * SECOND_MS;
        match second {
            600 => assert!(session.pause(now)),
            900 => assert!(session.resume(now)),
            _ => {}
        }
        let ring = session.progress(now);
        assert!((0.0..=1.0).contains(&ring), "second {second}: {ring}");
        assert!(ring >= previous, "second {second}: {ring} after {previous}");
        if (601..=900).contains(&second) {
            assert_eq!(ring, previous, "the ring moved during the pause");
        }
        previous = ring;
    }
    assert_eq!(previous, 1.0);
    session.extend(10 * MIN, at(40));
    assert_eq!(session.progress(at(40)), 0.75);
}

#[test]
fn pausing_twice_or_resuming_twice_changes_nothing() {
    let mut session = session(25);
    assert!(!session.resume(at(1)), "it already runs");
    assert!(session.pause(at(5)));
    assert!(!session.pause(at(6)));
    assert!(session.resume(at(8)));
    assert!(!session.resume(at(9)));
    let summary = session.finish(at(10)).summary;
    assert_eq!(summary.pauses, 1);
    assert_eq!(summary.paused_ms, 3 * MIN);
    assert_eq!(summary.focused_ms, 7 * MIN);
}

#[test]
fn a_session_whose_time_is_up_cannot_be_paused() {
    let mut session = session(25);
    assert!(!session.pause(at(26)));
    let summary = session.finish(at(26)).summary;
    assert_eq!(summary.pauses, 0);
    assert_eq!(summary.focused_ms, 25 * MIN);
}

#[test]
fn ending_early_says_so() {
    let summary = session(25).finish(at(10)).summary;
    assert!(!summary.completed);
    assert_eq!(summary.planned_ms, 25 * MIN);
    assert_eq!(summary.focused_ms, 10 * MIN);
}

#[test]
fn ending_during_a_pause_counts_that_pause() {
    let mut session = session(25);
    assert!(session.pause(at(10)));
    let summary = session.finish(at(14)).summary;
    assert!(!summary.completed);
    assert_eq!(summary.focused_ms, 10 * MIN);
    assert_eq!(summary.pauses, 1);
    assert_eq!(summary.paused_ms, 4 * MIN);
}

#[test]
fn time_after_the_end_is_not_focus_time() {
    // The host only noticed an hour late, for example after sleep.
    let summary = session(25).finish(at(85)).summary;
    assert!(summary.completed);
    assert_eq!(summary.focused_ms, 25 * MIN);
}

#[test]
fn the_length_stays_within_bounds() {
    let rules = NudgeRules::default;
    let shortest = Session::start(0, rules(), START);
    assert_eq!(shortest.length_ms(), tuning::SESSION_MIN_MS);
    let mut longest = Session::start(u64::MAX, rules(), START);
    assert_eq!(longest.length_ms(), tuning::SESSION_MAX_MS);
    longest.extend(HOUR_MS, at(1));
    assert_eq!(longest.length_ms(), tuning::SESSION_MAX_MS);

    let mut nearly = Session::start(tuning::SESSION_MAX_MS - MIN, rules(), START);
    nearly.extend(HOUR_MS, at(1));
    assert_eq!(nearly.length_ms(), tuning::SESSION_MAX_MS);
}

#[test]
fn extending_a_session_whose_time_is_up_runs_on_from_now() {
    let mut session = session(25);
    session.extend(5 * MIN, at(40));
    assert_eq!(session.phase(at(40)), Phase::Running);
    assert_eq!(session.remaining_ms(at(40)), 5 * MIN);
    assert_eq!(session.ends_at_ms(), Some(at(45)));
    let summary = session.finish(at(45)).summary;
    assert_eq!(summary.focused_ms, 30 * MIN);
    assert!(summary.completed);
}

#[test]
fn notifications_are_held_also_in_a_pause_and_come_back_in_order() {
    let mut session = session(25);
    session.hold("outlook.exe", 1);
    session.hold("WhatsApp.exe", 2);
    assert!(session.pause(at(5)));
    session.hold("outlook.exe", 3);
    assert!(session.resume(at(6)));
    session.hold("Teams.exe", 4);
    session.hold("OUTLOOK.EXE", 5);
    assert_eq!(session.held().total(), 5);

    let ended = session.finish(at(25));
    assert_eq!(ended.summary.held, 5);
    assert_eq!(
        ended.summary.held_by_app,
        [
            ("outlook".to_owned(), 3),
            ("whatsapp".to_owned(), 1),
            ("teams".to_owned(), 1),
        ]
    );
    assert_eq!(
        ended.released,
        [
            held("outlook", 1),
            held("whatsapp", 2),
            held("outlook", 3),
            held("teams", 4),
            held("outlook", 5),
        ]
    );
}

#[test]
fn a_cancelled_session_still_gives_the_notifications_back() {
    let mut session = session(25);
    session.hold("outlook.exe", 8);
    session.hold("whatsapp.exe", 9);
    assert_eq!(session.cancel(), [held("outlook", 8), held("whatsapp", 9)]);
}

#[test]
fn a_distracting_app_in_front_earns_a_nudge() {
    let mut session = session(25);
    assert_eq!(session.foreground(Some("code.exe"), at(0)), None);
    assert_eq!(session.next_nudge_at_ms(), None);
    assert_eq!(session.foreground(Some("Discord.exe"), at(3)), None);
    assert_eq!(session.next_nudge_at_ms(), Some(at(4)));
    let nudge = session.foreground(Some("Discord.exe"), at(4));
    assert_eq!(nudge.map(|nudge| nudge.app), Some("discord".to_owned()));
    // It stays in front: nothing more until the interval is over.
    assert_eq!(session.foreground(Some("Discord.exe"), at(9)), None);
    assert_eq!(session.next_nudge_at_ms(), Some(at(14)));
    assert!(session.foreground(Some("Discord.exe"), at(14)).is_some());
    assert_eq!(session.finish(at(25)).summary.nudges, 2);
}

#[test]
fn a_pause_is_free_time() {
    let mut session = session(25);
    assert_eq!(session.foreground(Some("discord.exe"), at(2)), None);
    assert!(session.pause(at(2)));
    assert_eq!(session.next_nudge_at_ms(), None);
    // Ten minutes of chat in the break: no nudge.
    for minute in 3..12 {
        assert_eq!(session.foreground(Some("discord.exe"), at(minute)), None);
        assert_eq!(session.next_nudge_at_ms(), None);
    }
    // Back to work with the chat still in front: the patience starts now.
    assert!(session.resume(at(12)));
    assert_eq!(session.foreground(Some("discord.exe"), at(12)), None);
    assert_eq!(session.next_nudge_at_ms(), Some(at(13)));
    assert!(session.foreground(Some("discord.exe"), at(13)).is_some());
    assert_eq!(session.finish(at(20)).summary.nudges, 1);
}

#[test]
fn nobody_is_nudged_once_the_time_is_up() {
    let mut session = session(25);
    assert_eq!(
        session.foreground(Some("discord.exe"), at(24) + 30 * SECOND_MS),
        None
    );
    assert_eq!(session.foreground(Some("discord.exe"), at(26)), None);
    assert_eq!(session.finish(at(26)).summary.nudges, 0);
}

#[test]
fn a_whole_session_from_start_to_summary() {
    let mut session = session(50);
    session.hold("outlook.exe", 101);
    assert_eq!(session.foreground(Some("code.exe"), at(1)), None);
    assert_eq!(session.foreground(Some("discord.exe"), at(12)), None);
    assert!(session.foreground(Some("discord.exe"), at(13)).is_some());
    assert_eq!(session.foreground(Some("code.exe"), at(14)), None);
    assert!(session.pause(at(25)));
    session.hold("whatsapp.exe", 102);
    assert!(session.resume(at(30)));
    session.extend(10 * MIN, at(31));
    session.hold("outlook.exe", 103);
    assert_eq!(session.phase(at(64)), Phase::Running);
    assert_eq!(session.phase(at(65)), Phase::Done);

    let ended = session.finish(at(65));
    let summary = &ended.summary;
    assert_eq!(summary.planned_ms, 60 * MIN);
    assert_eq!(summary.focused_ms, 60 * MIN);
    assert!(summary.completed);
    assert_eq!((summary.pauses, summary.paused_ms), (1, 5 * MIN));
    assert_eq!((summary.held, summary.nudges), (3, 1));
    assert_eq!(
        ended.released,
        [
            held("outlook", 101),
            held("whatsapp", 102),
            held("outlook", 103)
        ]
    );
    assert_eq!(
        summary.stats().map(|stat| stat.value),
        [
            StatValue::Duration(60 * MIN),
            StatValue::Count(1),
            StatValue::Count(3),
            StatValue::Count(1),
        ]
    );
    for lang in Lang::ALL {
        let labels = summary.stats().map(|stat| stat.label.get(lang));
        for (index, label) in labels.iter().enumerate() {
            assert!(!label.is_empty());
            assert!(!labels[..index].contains(label), "{label} is used twice");
        }
    }
}
