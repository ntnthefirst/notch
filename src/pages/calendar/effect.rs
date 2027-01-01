//! What the calendar page asks the app for.

use std::fmt;

use crate::calendar::agenda::{CalendarId, Entry};
use crate::calendar::date::Date;
use crate::calendar::event::{Reminder, When};
use crate::calendar::reminders::ReminderId;
use crate::calendar::store::Draft;

#[derive(Clone, Debug, PartialEq)]
pub enum CalendarEffect {
    /// The user looks at this day: have the days around it ready.
    Look(Date),
    /// Put this in the calendar that new events go to.
    Add(Box<Draft>),
    /// Make this of an event the user may change.
    Change(Uid, Box<Draft>),
    /// Take an event the user may change out, with every time it
    /// repeats. It can be put back for a moment.
    Delete(Uid),
    /// Take out only the time that starts then. The same way back.
    Skip(Uid, When),
    /// Tick off one of the user's own to-dos, or open it again.
    Tick(Uid),
    /// Put back what was just taken out.
    Undo,
    /// Warn this long before the event, or not at all.
    Remind(Uid, Option<Reminder>),
    /// This reminder has been seen. It does not come back.
    Seen(ReminderId),
    /// This reminder is to come back in a while.
    Snooze(ReminderId),
    /// Fetch the calendars now.
    Refresh,
    /// Show the settings of the calendars, where links are added.
    Settings,
}

/// Which event of which calendar.
#[derive(Clone, PartialEq, Eq)]
pub struct Uid {
    uid: String,
    calendar: CalendarId,
}

impl Uid {
    pub fn of(entry: &Entry<'_>) -> Self {
        Self {
            uid: entry.event.uid.clone(),
            calendar: entry.calendar,
        }
    }

    pub fn as_str(&self) -> &str {
        &self.uid
    }

    pub const fn calendar(&self) -> CalendarId {
        self.calendar
    }
}

/// One of the user's own.
impl From<&str> for Uid {
    fn from(uid: &str) -> Self {
        Self {
            uid: uid.to_owned(),
            calendar: CalendarId::Own,
        }
    }
}

/// Left out: an identifier from a file can hold anything.
impl fmt::Debug for Uid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Uid(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::event::EventTime;

    #[test]
    fn what_the_user_wrote_never_shows_up_in_debug_output() {
        let start = Date::new(2026, 11, 10).unwrap();
        let end = start.add_days(1);
        let draft = Draft::new("geheim", EventTime::AllDay { start, end });
        for effect in [
            CalendarEffect::Add(Box::new(draft.clone())),
            CalendarEffect::Change("geheim".into(), Box::new(draft)),
            CalendarEffect::Delete("geheim".into()),
        ] {
            assert!(!format!("{effect:?}").contains("geheim"));
        }
    }
}
