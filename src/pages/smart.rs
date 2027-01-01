//! What the small notch and the tile of the home page show: the choice
//! of the ranking, turned into the thing there is a model for.

use std::cmp::Reverse;

use super::context::{CalendarState, Context};
use super::notice::ForApp;
use super::tray::model::Finished;
use crate::ai::hub::QuestionView;
use crate::calendar::agenda::Entry;
use crate::calendar::event::Status as EventStatus;
use crate::calls::Call;
use crate::focus::{Countdown, Phase, Session as FocusSession};
use crate::media::{Session as MediaSession, Status as MediaStatus};
use crate::smart::context::Offer;
use crate::smart::rank::{Music, Shown, Signals, Topic, rank};
use crate::theme::clock::SECOND_MS;
use crate::theme::smart::{
    JOB_EXPIRY_MS, JOB_FRESH_MS, JOB_STALE_MS, MEETING_SOON_MS, MEETING_STARTED_GRACE_MS,
    PAUSED_MUSIC_EXPIRY_MS,
};

/// An event of the calendar that is about to start or has just started.
#[derive(Clone, Copy, Debug)]
pub struct Meeting<'a> {
    pub entry: &'a Entry<'a>,
    /// Milliseconds until it starts; negative once it has.
    pub starts_in_ms: i64,
}

/// What one of the two places shows.
#[derive(Clone, Copy, Debug)]
pub enum Showing<'a> {
    /// A tool waits for an answer. The answers are on the AI page only.
    Question(&'a QuestionView),
    Meeting(Meeting<'a>),
    Call(&'a Call),
    Focus(&'a FocusSession),
    Timer(&'a Countdown),
    /// A conversion that has ended.
    Job(Finished<'a>),
    Music(&'a MediaSession),
    /// What can be done for the app in front.
    Offers(ForApp<'a>),
    /// Nothing asks for the place: the time.
    Clock,
}

impl Showing<'_> {
    const fn is_music(&self) -> bool {
        matches!(self, Self::Music(_))
    }

    /// Whether this makes room for what fits the app in front. The app of
    /// a call does: the user is there already, so going back to it says
    /// nothing, and muting does.
    fn leaves_room(&self, offers: &[Offer]) -> bool {
        match self {
            Self::Clock | Self::Music(_) => true,
            Self::Call(_) => offers.contains(&Offer::MuteMicrophone),
            _ => false,
        }
    }
}

/// The event nearest to now among those that have a time: the first one
/// still to start, or one that started a short while ago.
fn nearest_meeting<'a>(cx: &Context<'a>) -> Option<Meeting<'a>> {
    let CalendarState::Ready { agenda, .. } = cx.models.calendar else {
        return None;
    };
    let now = cx.wall.instant();
    let into_second = i64::try_from(cx.wall.unix_ms % SECOND_MS).unwrap_or(0);
    let second = i64::try_from(SECOND_MS).unwrap_or(i64::MAX);
    let grace = i64::try_from(MEETING_STARTED_GRACE_MS).unwrap_or(i64::MAX);
    agenda
        .entries()
        .iter()
        .filter(|entry| !entry.all_day && entry.event.status != EventStatus::Cancelled)
        .filter(|entry| entry.event.task.is_none())
        .filter(|entry| entry.end > now || entry.start >= now)
        .map(|entry| Meeting {
            entry,
            starts_in_ms: entry
                .start
                .since(now)
                .as_seconds()
                .saturating_mul(second)
                .saturating_sub(into_second),
        })
        .filter(|meeting| meeting.starts_in_ms >= -grace)
        // The one the ranking makes most of; of two that count the same,
        // the one still to start, and then the nearest.
        .min_by_key(|meeting| {
            let alone = Signals {
                meeting_in_ms: Some(meeting.starts_in_ms),
                call_active: cx.models.call.is_some(),
                ..Signals::default()
            };
            let score = alone
                .rating(Topic::Meeting)
                .map_or(0, |rating| rating.score);
            (
                Reverse(score),
                meeting.starts_in_ms < 0,
                meeting.starts_in_ms.abs(),
            )
        })
}

/// The session that counts as music for the ranking, and how it sounds.
fn music<'a>(cx: &Context<'a>) -> Option<(&'a MediaSession, Music)> {
    let session = cx.models.media?.current()?;
    let state = match session.playback().status {
        // Between two tracks the music is not over.
        MediaStatus::Playing | MediaStatus::Changing => Music::Playing,
        MediaStatus::Paused => Music::Paused {
            for_ms: cx.now_ms().saturating_sub(session.active_ms()),
        },
        MediaStatus::Closed | MediaStatus::Opened | MediaStatus::Stopped => return None,
    };
    Some((session, state))
}

fn focus<'a>(cx: &Context<'a>) -> Option<&'a FocusSession> {
    let now = cx.now_ms();
    cx.models
        .focus
        .filter(|session| session.phase(now) != Phase::Done)
}

fn timer<'a>(cx: &Context<'a>) -> Option<&'a Countdown> {
    let now = cx.now_ms();
    cx.models
        .timer
        .filter(|timer| timer.phase(now) != Phase::Done)
}

/// The focus session that is going on, or else the timer.
pub fn counting<'a>(cx: &Context<'a>) -> Option<Showing<'a>> {
    let session = focus(cx).map(Showing::Focus);
    session.or_else(|| timer(cx).map(Showing::Timer))
}

fn job<'a>(cx: &Context<'a>) -> Option<Finished<'a>> {
    cx.models.tray?.finished
}

/// The oldest question that still waits for an answer.
fn question<'a>(cx: &Context<'a>) -> Option<&'a QuestionView> {
    cx.models.ai.and_then(|ai| ai.open(cx.now_ms()).next())
}

/// The signals of this moment, from the models a page is lent.
pub fn signals(cx: &Context<'_>) -> Signals {
    Signals {
        question_waiting: question(cx).is_some(),
        meeting_in_ms: nearest_meeting(cx).map(|meeting| meeting.starts_in_ms),
        call_active: cx.models.call.is_some(),
        finished_job_age_ms: job(cx).map(|job| cx.now_ms().saturating_sub(job.at_ms)),
        focus_running: counting(cx).is_some(),
        music: music(cx).map(|(_, state)| state),
    }
}

/// The thing behind `topic`, when its model is there.
fn behind<'a>(topic: Topic, cx: &Context<'a>) -> Option<Showing<'a>> {
    match topic {
        Topic::Meeting => nearest_meeting(cx).map(Showing::Meeting),
        Topic::Call => cx.models.call.map(Showing::Call),
        Topic::Focus => counting(cx),
        Topic::Music => music(cx).map(|(session, _)| Showing::Music(session)),
        Topic::Clock => Some(Showing::Clock),
        Topic::Question => question(cx).map(Showing::Question),
        Topic::FinishedJob => job(cx).map(Showing::Job),
    }
}

/// In how many milliseconds a job that ended `age_ms` ago counts for
/// less, or for nothing at all any more.
fn until_job_changes(age_ms: u64) -> Option<u64> {
    match age_ms {
        0..=JOB_FRESH_MS => Some(JOB_FRESH_MS - age_ms + 1),
        // Its score sinks with every second that passes.
        _ if age_ms < JOB_STALE_MS => Some(SECOND_MS),
        _ => (JOB_EXPIRY_MS + 1)
            .checked_sub(age_ms)
            .filter(|wait| *wait > 0),
    }
}

/// Whether the small notch has room for what fits the app in front.
pub fn has_room(cx: &Context<'_>) -> bool {
    let offers = cx.models.offers.map_or(&[][..], |app| app.offers);
    !offers.is_empty() && Ranking::default().small(cx).leaves_room(offers)
}

/// Keeps what the ranking showed last, so it does not flicker.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ranking {
    shown: Option<Shown>,
}

impl Ranking {
    /// Ranks the signals of this frame. Call it before asking what shows.
    pub fn update(&mut self, cx: &Context<'_>) -> Shown {
        let shown = rank(&signals(cx), self.shown, cx.now_ms());
        self.shown = Some(shown);
        shown
    }

    /// Forgets what showed, as when the panel hides: the next time
    /// starts fresh.
    pub fn reset(&mut self) {
        self.shown = None;
    }

    /// The topics to try, best first: what the ranking holds, then what
    /// it would pick without a past. The second covers a topic whose
    /// model went away while its place bridges the gap.
    fn topics(&self, cx: &Context<'_>) -> [Topic; 4] {
        let fresh = rank(&signals(cx), None, cx.now_ms());
        let held = self.shown.unwrap_or(fresh);
        [
            held.small.topic,
            held.tile.topic,
            fresh.small.topic,
            fresh.tile.topic,
        ]
    }

    /// What the small notch shows.
    pub fn small<'a>(&self, cx: &Context<'a>) -> Showing<'a> {
        let [held, _, fresh, _] = self.topics(cx);
        behind(held, cx)
            .or_else(|| behind(fresh, cx))
            .unwrap_or(Showing::Clock)
    }

    /// What the tile of the home page shows: the most important thing
    /// that is not the music, which has a zone of its own on that page,
    /// or else what fits the app in front.
    pub fn tile<'a>(&self, cx: &Context<'a>) -> Showing<'a> {
        let matter = self
            .topics(cx)
            .into_iter()
            .filter_map(|topic| behind(topic, cx))
            .find(|showing| !showing.is_music())
            .unwrap_or(Showing::Clock);
        match cx.models.offers {
            Some(app) if matter.leaves_room(app.offers) => Showing::Offers(app),
            _ => matter,
        }
    }

    /// When the ranking can change although no model does, on the clock
    /// of the app in seconds. The host draws again at that moment.
    pub fn wake_at(&self, cx: &Context<'_>) -> Option<f64> {
        let now_ms = cx.now_ms();
        let signals = signals(cx);
        let recheck = self.shown.and_then(|shown| shown.recheck_at_ms());
        let meeting = signals.meeting_in_ms.map(|starts_in| {
            let soon = i64::try_from(MEETING_SOON_MS).unwrap_or(i64::MAX);
            match u64::try_from(starts_in.saturating_sub(soon)) {
                // Not yet coming up: the moment it starts to.
                Ok(wait) if wait > 0 => now_ms.saturating_add(wait),
                // Its score changes with every second that passes.
                _ => now_ms.saturating_add(SECOND_MS),
            }
        });
        let paused = match signals.music {
            Some(Music::Paused { for_ms }) if for_ms <= PAUSED_MUSIC_EXPIRY_MS => {
                Some(now_ms.saturating_add(PAUSED_MUSIC_EXPIRY_MS - for_ms + 1))
            }
            _ => None,
        };
        let job = signals
            .finished_job_age_ms
            .and_then(until_job_changes)
            .map(|wait| now_ms.saturating_add(wait));
        let asked = question(cx)
            .zip(cx.models.ai)
            .map(|(question, ai)| now_ms.saturating_add(ai.remaining_ms(question, now_ms)));
        let at_ms = [recheck, meeting, paused, job, asked]
            .into_iter()
            .flatten()
            .min()?;
        let wait = at_ms.saturating_sub(now_ms) as f64 / SECOND_MS as f64;
        Some(cx.env.now + wait)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finished_job_asks_for_a_look_whenever_it_counts_for_less() {
        assert_eq!(until_job_changes(0), Some(JOB_FRESH_MS + 1));
        assert_eq!(until_job_changes(JOB_FRESH_MS), Some(1));
        assert_eq!(until_job_changes(JOB_FRESH_MS + 1), Some(SECOND_MS));
        let stale = until_job_changes(JOB_STALE_MS);
        assert_eq!(stale, Some(JOB_EXPIRY_MS + 1 - JOB_STALE_MS));
        assert_eq!(until_job_changes(JOB_EXPIRY_MS), Some(1));
        assert_eq!(until_job_changes(JOB_EXPIRY_MS + 1), None);
    }
}
