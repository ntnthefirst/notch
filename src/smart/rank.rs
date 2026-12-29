//! Picks what the small notch and the contextual tile on the home page show.
//!
//! Every topic gets a score from the signals of this moment; the scores and
//! their table are in [`crate::theme::smart`]. The small notch takes the
//! best topic and the tile the best of the rest, so the two never show the
//! same thing while a second topic asks for a place.
//!
//! A slot does not follow the scores blindly, or it would flicker:
//!
//! - A topic keeps its slot until a challenger scores higher by more than
//!   a margin, and never sooner than a minimum hold time.
//! - An urgent challenger (a question, a meeting about to start) skips both
//!   and takes over the moment it scores higher.
//! - A topic whose signal ends leaves at once. Only a call and music stay
//!   for a short grace, because their signals are sensed from other
//!   programs and drop out for a moment, as between two tracks.

use std::cmp::Reverse;

use crate::theme::smart as tuning;

#[cfg(test)]
mod flicker_tests;
#[cfg(test)]
mod hysteresis_tests;
#[cfg(test)]
mod replay;
#[cfg(test)]
mod tests;

/// Something the small notch or the contextual tile can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Topic {
    /// An AI tool waits for an answer from the user.
    Question,
    Meeting,
    Call,
    /// A conversion, download or AI task that has finished.
    FinishedJob,
    Focus,
    Music,
    /// The fallback, always available.
    Clock,
}

impl Topic {
    /// Every topic. Between equal scores the earlier one wins.
    pub const ALL: [Self; 7] = [
        Self::Question,
        Self::Meeting,
        Self::Call,
        Self::FinishedJob,
        Self::Focus,
        Self::Music,
        Self::Clock,
    ];

    /// Whether the signal behind this topic is sensed from other programs
    /// and can drop out for a moment without the thing itself being over.
    const fn may_drop_out(self) -> bool {
        matches!(self, Self::Call | Self::Music)
    }
}

/// Music as the media session reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Music {
    Playing,
    Paused { for_ms: u64 },
}

/// Everything the ranking looks at, as it is right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signals {
    /// An AI tool asked the user something and has no answer yet.
    pub question_waiting: bool,
    /// Time until the next meeting starts; negative once it has started.
    pub meeting_in_ms: Option<i64>,
    pub call_active: bool,
    /// Time since the latest conversion, download or AI task finished.
    pub finished_job_age_ms: Option<u64>,
    pub focus_running: bool,
    pub music: Option<Music>,
}

/// How strongly a topic asks for a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rating {
    pub score: u8,
    /// Urgent topics take over at once instead of waiting out the hold.
    pub urgent: bool,
}

impl Rating {
    const fn calm(score: u8) -> Self {
        Self {
            score,
            urgent: false,
        }
    }

    const fn urgent(score: u8) -> Self {
        Self {
            score,
            urgent: true,
        }
    }
}

impl Signals {
    /// How strongly `topic` asks for a slot, or `None` when nothing calls
    /// for it right now.
    pub fn rating(&self, topic: Topic) -> Option<Rating> {
        match topic {
            Topic::Question => self
                .question_waiting
                .then_some(Rating::urgent(tuning::SCORE_QUESTION)),
            Topic::Meeting => self.meeting_rating(),
            Topic::Call => self.call_active.then_some(Rating::calm(tuning::SCORE_CALL)),
            Topic::FinishedJob => self.finished_job_age_ms.and_then(job_rating),
            Topic::Focus => self
                .focus_running
                .then_some(Rating::calm(tuning::SCORE_FOCUS)),
            Topic::Music => self.music.and_then(music_rating),
            Topic::Clock => Some(Rating::calm(tuning::SCORE_CLOCK)),
        }
    }

    fn meeting_rating(&self) -> Option<Rating> {
        let starts_in = self.meeting_in_ms?;
        let distance = starts_in.unsigned_abs();
        if starts_in < 0 {
            // A call during a meeting that has started is that meeting, and
            // the call tells the user more than a reminder would.
            let over = self.call_active || distance > tuning::MEETING_STARTED_GRACE_MS;
            return (!over).then_some(Rating::urgent(tuning::SCORE_MEETING_NOW));
        }
        if distance <= tuning::MEETING_URGENT_MS {
            return Some(Rating::urgent(tuning::SCORE_MEETING_NOW));
        }
        (distance <= tuning::MEETING_SOON_MS).then(|| {
            Rating::calm(ramp(
                distance,
                (tuning::MEETING_SOON_MS, tuning::SCORE_MEETING_FAR),
                (tuning::MEETING_URGENT_MS, tuning::SCORE_MEETING_NEAR),
            ))
        })
    }
}

fn job_rating(age_ms: u64) -> Option<Rating> {
    (age_ms <= tuning::JOB_EXPIRY_MS).then(|| {
        Rating::calm(ramp(
            age_ms,
            (tuning::JOB_FRESH_MS, tuning::SCORE_JOB_FRESH),
            (tuning::JOB_STALE_MS, tuning::SCORE_JOB_STALE),
        ))
    })
}

fn music_rating(music: Music) -> Option<Rating> {
    match music {
        Music::Playing => Some(Rating::calm(tuning::SCORE_MUSIC_PLAYING)),
        Music::Paused { for_ms } => (for_ms <= tuning::PAUSED_MUSIC_EXPIRY_MS)
            .then_some(Rating::calm(tuning::SCORE_MUSIC_PAUSED)),
    }
}

/// The score at `at` on the straight line between two points, each a moment
/// with the score that holds there. Outside the two moments the nearest
/// score holds.
fn ramp(at: u64, (from, from_score): (u64, u8), (to, to_score): (u64, u8)) -> u8 {
    let (low, high) = (from.min(to), from.max(to));
    let span = (high - low).max(1);
    let at = at.clamp(low, high);
    let travelled = if from <= to { at - low } else { high - at };
    let step = |climb: u8| {
        let part = u64::from(climb) * travelled / span;
        u8::try_from(part).unwrap_or(climb)
    };
    if to_score >= from_score {
        from_score + step(to_score - from_score)
    } else {
        from_score - step(from_score - to_score)
    }
}

/// One of the two places that show a topic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub topic: Topic,
    /// When the topic took this slot.
    pub since_ms: u64,
    /// Since when the signal behind the topic has been gone while the slot
    /// bridges the gap. `None` while the signal is there.
    pub gone_since_ms: Option<u64>,
    /// When the slot changes although no signal does: the moment a waiting
    /// challenger may take over, or a bridged gap has lasted too long.
    pub recheck_at_ms: Option<u64>,
}

impl Slot {
    const fn taken(topic: Topic, now_ms: u64) -> Self {
        Self {
            topic,
            since_ms: now_ms,
            gone_since_ms: None,
            recheck_at_ms: None,
        }
    }

    /// The same topic in the same slot, with its signal there and
    /// `recheck_at_ms` as the moment a challenger takes over, if one waits.
    const fn kept(self, recheck_at_ms: Option<u64>) -> Self {
        Self {
            gone_since_ms: None,
            recheck_at_ms,
            ..self
        }
    }

    /// Whether the slot shows a topic whose signal dropped out a moment
    /// ago. The host keeps drawing the last state it knew.
    pub const fn is_bridging(&self) -> bool {
        self.gone_since_ms.is_some()
    }
}

/// What the two slots show. Pass it back in with the next call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub small: Slot,
    pub tile: Slot,
}

impl Shown {
    /// When to call [`rank`] again even if no signal changed, so the host
    /// can wait for that moment instead of asking again and again.
    pub fn recheck_at_ms(&self) -> Option<u64> {
        [self.small.recheck_at_ms, self.tile.recheck_at_ms]
            .into_iter()
            .flatten()
            .min()
    }
}

/// Decides what the small notch and the contextual tile show at `now_ms`,
/// given what they showed before. `previous` is `None` the first time.
///
/// The clock that `now_ms` comes from must not jump; a monotonic one is
/// best. While a slot is on screen, call again whenever a signal changes
/// and at [`Shown::recheck_at_ms`]. A meeting, a finished job and paused
/// music change with time alone: while one of them is in the signals,
/// refresh them about once a second.
pub fn rank(signals: &Signals, previous: Option<Shown>, now_ms: u64) -> Shown {
    let small = settle(signals, previous.map(|shown| shown.small), None, now_ms);
    let tile = settle(
        signals,
        previous.map(|shown| shown.tile),
        Some(small.topic),
        now_ms,
    );
    Shown { small, tile }
}

/// Decides one slot. `taken` is the topic the other slot already shows.
fn settle(signals: &Signals, current: Option<Slot>, taken: Option<Topic>, now_ms: u64) -> Slot {
    let (best, best_rating) = best_free(signals, taken);
    let Some(current) = current else {
        return Slot::taken(best, now_ms);
    };
    if current.topic == best {
        return current.kept(None);
    }
    if Some(current.topic) == taken {
        return Slot::taken(best, now_ms);
    }
    let Some(own) = signals.rating(current.topic) else {
        let gone_since = current.gone_since_ms.unwrap_or(now_ms);
        let bridges = current.topic.may_drop_out()
            && !best_rating.urgent
            && now_ms.saturating_sub(gone_since) < tuning::DROPOUT_GRACE_MS;
        return if bridges {
            Slot {
                gone_since_ms: Some(gone_since),
                recheck_at_ms: Some(gone_since.saturating_add(tuning::DROPOUT_GRACE_MS)),
                ..current
            }
        } else {
            Slot::taken(best, now_ms)
        };
    };
    match takeover_at(best_rating, own, current.since_ms) {
        Some(moment) if now_ms >= moment => Slot::taken(best, now_ms),
        waiting => current.kept(waiting),
    }
}

/// The highest rated topic that the other slot does not show. Only the
/// clock can be in both slots, when nothing else asks for one.
fn best_free(signals: &Signals, taken: Option<Topic>) -> (Topic, Rating) {
    Topic::ALL
        .into_iter()
        .filter(|topic| Some(*topic) != taken)
        .filter_map(|topic| signals.rating(topic).map(|rating| (topic, rating)))
        // `min_by_key` keeps the first of equal scores, as `Topic::ALL` asks.
        .min_by_key(|(_, rating)| Reverse(rating.score))
        .unwrap_or((Topic::Clock, Rating::calm(tuning::SCORE_CLOCK)))
}

/// The moment from which a challenger takes the slot from the topic that
/// has had it since `since_ms`. `None` while its lead is too small for that.
fn takeover_at(challenger: Rating, own: Rating, since_ms: u64) -> Option<u64> {
    if challenger.score <= own.score {
        return None;
    }
    if challenger.urgent {
        return Some(0);
    }
    let clear_lead = challenger.score > own.score.saturating_add(tuning::SWITCH_MARGIN);
    clear_lead.then(|| since_ms.saturating_add(tuning::HOLD_MS))
}
