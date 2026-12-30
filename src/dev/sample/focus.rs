//! Focus: a session that runs with notifications held back, one that is
//! paused, and the summary of a long one that just ended.

use super::{Content, Moment, State};
use crate::focus::{Countdown, Nudge, NudgeRules, Session, Summary};
use crate::strings::Lang;
use crate::theme::focus::{NUDGE_AFTER_MS, NUDGE_INTERVAL_MS};

/// Waiting is a session that is paused. Nothing here can fail.
pub const STATES: &[State] = &[State::Full, State::Empty, State::Waiting, State::Busy];

const MS_PER_MINUTE: u64 = 60_000;
/// A session of fifty minutes that started eighteen minutes ago.
const LENGTH: u64 = 50;
const STARTED_AGO: u64 = 18;
/// When the paused session was paused, in minutes ago.
const PAUSED_AGO: u64 = 4;
/// A timer for the tea, in minutes: how long, and started how long ago.
const TEA: u64 = 5;
const TEA_AGO: u64 = 2;
/// A long session that ran out a moment ago: ninety minutes, begun this
/// long ago because of two breaks, each from when to when in minutes ago.
const LONG_LENGTH: u64 = 90;
const LONG_STARTED_AGO: u64 = 99;
const BREAKS: [(u64, u64); 2] = [(80, 74), (31, 28)];
/// The app that drew the viewer away during the long session, from when
/// to when in minutes ago.
const DISTRACTION: &str = "discord.exe";
const DISTRACTED: (u64, u64) = (58, 44);
const WORK: &str = "Code.exe";

/// The apps whose notifications were held back, each with how many.
const HELD: [(&str, u64); 2] = [("ms-teams.exe", 2), ("WhatsApp.exe", 1)];
const HELD_LONG: [(&str, u64); 6] = [
    ("ms-teams.exe", 14),
    ("olk.exe", 9),
    ("slack.exe", 23),
    ("WhatsApp.exe", 6),
    ("Spotify.exe", 2),
    ("explorer.exe", 1),
];

pub struct Sample {
    /// The session that runs or is paused.
    pub session: Option<Session>,
    /// What a session that just ended came to.
    pub ended: Option<Summary>,
    /// A timer beside the session.
    pub timer: Option<Countdown>,
    /// The hint that an app has been in front for a while.
    pub nudge: Option<Nudge>,
    lang: Lang,
}

impl Sample {
    pub fn now_ms(&self) -> u64 {
        Moment::unix_ms()
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let held = self
            .session
            .iter()
            .flat_map(|session| session.held().by_app());
        let ended = self.ended.iter().flat_map(|summary| &summary.held_by_app);
        let apps = held.chain(ended).map(|(app, _)| app.clone());
        let stats = self.ended.iter().flat_map(Summary::stats);
        let labels = stats.map(|stat| stat.label.get(self.lang).to_owned());
        let nudge = self
            .nudge
            .iter()
            .flat_map(|nudge| [nudge.app.clone(), Nudge::TEXT.get(self.lang).to_owned()]);
        apps.chain(labels).chain(nudge).collect()
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let mut sample = Sample {
        session: None,
        ended: None,
        timer: None,
        nudge: None,
        lang,
    };
    match state {
        State::Empty => {}
        State::Full | State::Waiting => {
            let started = Moment::minutes_ago(STARTED_AGO);
            let mut session =
                Session::start(LENGTH * MS_PER_MINUTE, NudgeRules::default(), started);
            hold(&mut session, &HELD);
            if state == State::Waiting {
                session.pause(Moment::minutes_ago(PAUSED_AGO));
            } else {
                let tea = Countdown::start(TEA * MS_PER_MINUTE, Moment::minutes_ago(TEA_AGO));
                sample.timer = Some(tea);
            }
            sample.session = Some(session);
        }
        State::Busy => {
            let (ended, nudge) = long_session();
            sample.ended = Some(ended);
            sample.nudge = nudge;
        }
        State::Failing => return None,
    }
    Some(sample)
}

fn hold(session: &mut Session, apps: &[(&str, u64)]) {
    let mut id = 0;
    for (app, count) in apps {
        for _ in 0..*count {
            id += 1;
            session.hold(app, id);
        }
    }
}

/// Runs a long session through the real model: breaks, a stretch in a
/// distracting app, many notifications held back. Gives its summary and
/// the last hint it showed.
fn long_session() -> (Summary, Option<Nudge>) {
    let rules = NudgeRules::new(&[DISTRACTION], NUDGE_AFTER_MS, NUDGE_INTERVAL_MS);
    let started = Moment::minutes_ago(LONG_STARTED_AGO);
    let mut session = Session::start(LONG_LENGTH * MS_PER_MINUTE, rules, started);
    hold(&mut session, &HELD_LONG);
    let (first_break, second_break) = (BREAKS[0], BREAKS[1]);
    session.pause(Moment::minutes_ago(first_break.0));
    session.resume(Moment::minutes_ago(first_break.1));
    let mut nudge = None;
    for minute in (DISTRACTED.1..=DISTRACTED.0).rev() {
        let shown = session.foreground(Some(DISTRACTION), Moment::minutes_ago(minute));
        nudge = shown.or(nudge);
    }
    session.foreground(Some(WORK), Moment::minutes_ago(DISTRACTED.1));
    session.pause(Moment::minutes_ago(second_break.0));
    session.resume(Moment::minutes_ago(second_break.1));
    (session.finish(Moment::unix_ms()).summary, nudge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::focus::Phase;

    #[test]
    fn a_session_runs_with_notifications_held_back() {
        let sample = sample(State::Full, Lang::Nl).unwrap();
        let now = sample.now_ms();
        let session = sample.session.as_ref().unwrap();
        assert_eq!(session.phase(now), Phase::Running);
        assert_eq!(
            session.remaining_ms(now),
            (LENGTH - STARTED_AGO) * MS_PER_MINUTE
        );
        assert!((session.progress(now) - 0.36).abs() < 0.001);
        assert_eq!(session.held().total(), 3);
        let timer = sample.timer.as_ref().unwrap();
        assert_eq!(timer.remaining_ms(now), (TEA - TEA_AGO) * MS_PER_MINUTE);
    }

    #[test]
    fn a_paused_session_stands_still() {
        let sample = sample(State::Waiting, Lang::Nl).unwrap();
        let now = sample.now_ms();
        let session = sample.session.as_ref().unwrap();
        assert_eq!(session.phase(now), Phase::Paused);
        let left = (LENGTH - STARTED_AGO + PAUSED_AGO) * MS_PER_MINUTE;
        assert_eq!(session.remaining_ms(now), left);
        assert!(sample.timer.is_none());
    }

    #[test]
    fn a_long_session_ends_with_a_summary_of_everything() {
        for lang in Lang::ALL {
            let sample = sample(State::Busy, lang).unwrap();
            let summary = sample.ended.as_ref().unwrap();
            assert_eq!(summary.pauses, 2);
            assert_eq!(summary.paused_ms, 9 * MS_PER_MINUTE);
            assert_eq!(summary.held, 55);
            assert_eq!(summary.held_by_app.len(), HELD_LONG.len());
            assert!(summary.nudges >= 2);
            assert!(summary.completed);
            assert_eq!(summary.focused_ms, LONG_LENGTH * MS_PER_MINUTE);
            assert!(sample.nudge.is_some());
            assert_eq!(sample.texts().len(), HELD_LONG.len() + 4 + 2);
        }
        let empty = sample(State::Empty, Lang::Nl).unwrap();
        assert!(empty.session.is_none() && empty.ended.is_none());
        assert!(sample(State::Failing, Lang::Nl).is_none());
    }
}
