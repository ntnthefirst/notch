//! When a calendar is fetched again.

use crate::calendar::date::{Span, Timestamp};
use crate::calendar::limits::{SYNC_INTERVAL_MINUTES, SYNC_RETRY_MAX_MINUTES, SYNC_RETRY_MINUTES};

/// What is known about fetching one calendar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedState {
    /// When it was last tried, whatever came of it.
    pub tried: Option<Timestamp>,
    /// When it last worked: a feed came, or the news that it is unchanged.
    pub fetched: Option<Timestamp>,
    /// Tries that failed since the last one that worked.
    pub failures: u32,
    /// What the server called the version this calendar holds.
    pub etag: Option<String>,
    pub modified: Option<String>,
    /// The user asked for a refresh.
    pub asked: bool,
    /// A fetch is on its way.
    pub busy: bool,
}

/// When to fetch a calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    Now,
    At(Timestamp),
    /// Not until something changes: a fetch is on its way, or the PC is
    /// saving its battery.
    Waiting,
}

/// How long to stay away from a calendar after this many failures in a
/// row: twice as long each time, up to a cap.
pub fn backoff(failures: u32) -> Span {
    let doublings = failures.saturating_sub(1).min(i64::BITS - 2);
    let minutes = SYNC_RETRY_MINUTES
        .saturating_mul(1_i64 << doublings)
        .min(SYNC_RETRY_MAX_MINUTES);
    Span::minutes(minutes)
}

/// When a calendar is to be fetched. `saving` says the PC is saving its
/// battery and the caller wants nothing fetched meanwhile; a refresh the
/// user asked for goes ahead all the same.
pub fn due(state: &FeedState, now: Timestamp, saving: bool) -> Due {
    if state.busy {
        return Due::Waiting;
    }
    if state.asked {
        return Due::Now;
    }
    if saving {
        return Due::Waiting;
    }
    let Some(tried) = state.tried else {
        return Due::Now;
    };
    // A clock that was set back must not put a refresh off for as long as
    // it was set back.
    if tried > now {
        return Due::Now;
    }
    let wait = match state.failures {
        0 => Span::minutes(SYNC_INTERVAL_MINUTES),
        failures => backoff(failures),
    };
    let at = tried.plus(wait);
    if at <= now { Due::Now } else { Due::At(at) }
}

/// The moment to look at the calendars again: the earliest one at which
/// any of them is due. `None` when none is waiting for a moment, so there
/// is no timer to set.
pub fn wake<'a>(
    states: impl IntoIterator<Item = &'a FeedState>,
    now: Timestamp,
    saving: bool,
) -> Option<Timestamp> {
    states
        .into_iter()
        .filter_map(|state| match due(state, now, saving) {
            Due::Now => Some(now),
            Due::At(at) => Some(at),
            Due::Waiting => None,
        })
        .min()
}
