//! Which reminders to show now, and when to look again.
//!
//! [`Agenda::reminders`] knows when every reminder is due. This adds what
//! the user did with them: a reminder that was shown is not shown again,
//! and one that was snoozed comes back when its snooze ends. [`read`] gives
//! the reminders to show at this moment and the one moment to set a timer
//! for, so nothing has to poll.
//!
//! A reminder that came due while nobody was looking, because the app was
//! closed or the PC asleep, is still shown as long as it is of use: until
//! its event has ended, or for a few minutes when the event is over
//! already. Older ones are dropped without a word.

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::fmt;

use super::agenda::{Agenda, CalendarId, Due, Entry};
use super::date::{Span, Timestamp};
use super::limits::{MAX_REMINDER_MARKS, REMINDER_GRACE_MINUTES, REMINDER_LOOKBACK_HOURS};

/// What tells one reminder from every other: its event, the occurrence it
/// is for and the moment it is due.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ReminderId {
    calendar: CalendarId,
    uid: String,
    /// When the occurrence starts.
    start: Timestamp,
    due: Timestamp,
}

impl ReminderId {
    fn of(due: &Due<'_, '_>) -> Self {
        Self {
            calendar: due.entry.calendar,
            uid: due.entry.event.uid.clone(),
            start: due.entry.start,
            due: due.at,
        }
    }
}

#[cfg(feature = "dev")]
impl ReminderId {
    /// One for the scenes and the tests of who shows reminders.
    pub fn sample(uid: &str, start: Timestamp) -> Self {
        Self {
            calendar: CalendarId::Own,
            uid: uid.to_owned(),
            start,
            due: start,
        }
    }
}

/// Without the identifier of the event, which a feed can put anything in.
impl fmt::Debug for ReminderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReminderId")
            .field("calendar", &self.calendar)
            .field("start", &self.start)
            .field("due", &self.due)
            .finish_non_exhaustive()
    }
}

/// What the user did with the reminders so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    shown: HashSet<ReminderId>,
    /// Until when each snoozed reminder sleeps.
    snoozed: HashMap<ReminderId, Timestamp>,
}

impl Shown {
    pub fn new() -> Self {
        Self::default()
    }

    /// The reminder was shown, or is no longer wanted: it does not come
    /// back, and a snooze of it ends.
    pub fn mark(&mut self, id: ReminderId) {
        self.snoozed.remove(&id);
        if self.shown.len() >= MAX_REMINDER_MARKS
            && let Some(first) = self.shown.iter().min_by_key(|shown| shown.due).cloned()
        {
            // Room is made by forgetting the one that came due first,
            // which is the least likely to matter still.
            self.shown.remove(&first);
        }
        self.shown.insert(id);
    }

    /// The reminder is to come back at `until`. Beyond a number of
    /// snoozes no sane use reaches, the snooze is not taken.
    pub fn snooze(&mut self, id: ReminderId, until: Timestamp) {
        if self.snoozed.len() < MAX_REMINDER_MARKS || self.snoozed.contains_key(&id) {
            self.snoozed.insert(id, until);
        }
    }

    /// Forgets what can no longer matter at `now`: reminders that are too
    /// old to be shown in any case. Call it now and then, such as when the
    /// agenda is rebuilt, to keep this small.
    pub fn tidy(&mut self, now: Timestamp) {
        let oldest = oldest(now);
        self.shown.retain(|id| id.due >= oldest);
        self.snoozed.retain(|_, until| *until >= oldest);
    }
}

/// A reminder to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending<'s, 'a> {
    pub id: ReminderId,
    /// When it came due: as set on the event, or the end of its snooze.
    pub at: Timestamp,
    pub entry: &'s Entry<'a>,
}

/// The reminders at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading<'s, 'a> {
    /// To show now, in the order they came due. Each is to be marked as
    /// shown, or it is handed out again.
    pub due: Vec<Pending<'s, 'a>>,
    /// When the next reminder of this agenda comes due: the moment to call
    /// [`read`] again. `None` when the agenda has no more.
    pub wake: Option<Timestamp>,
}

/// Reminders that came due before this are too old to show.
fn oldest(now: Timestamp) -> Timestamp {
    now.plus(-Span::hours(REMINDER_LOOKBACK_HOURS))
}

/// Whether a reminder that came due at `at` is still worth showing at
/// `now`: not too old, and its event still going on or only just over.
fn of_use(at: Timestamp, entry: &Entry<'_>, now: Timestamp) -> bool {
    let grace = at.plus(Span::minutes(REMINDER_GRACE_MINUTES));
    at >= oldest(now) && now < entry.end.max(grace)
}

/// The reminders of an agenda to show at `now`, given what was shown and
/// snoozed, and when to look again.
pub fn read<'s, 'a>(agenda: &'s Agenda<'a>, shown: &Shown, now: Timestamp) -> Reading<'s, 'a> {
    let mut due = Vec::new();
    let mut wake: Option<Timestamp> = None;
    let mut later = |at: Timestamp| wake = Some(wake.map_or(at, |wake| wake.min(at)));
    // Every reminder of the agenda: one that was snoozed can have come due
    // long before the moment it comes back.
    let all = Timestamp::from_unix_seconds(i64::MIN)..Timestamp::from_unix_seconds(i64::MAX);
    for reminder in agenda.reminders(all.start, all.end) {
        let id = ReminderId::of(&reminder);
        let at = match shown.snoozed.get(&id) {
            Some(until) => *until,
            None if shown.shown.contains(&id) => continue,
            None => reminder.at,
        };
        if at > now {
            later(at);
        } else if of_use(at, reminder.entry, now) {
            due.push(Pending {
                id,
                at,
                entry: reminder.entry,
            });
        }
    }
    due.sort_by_key(|pending| pending.at);
    Reading { due, wake }
}
