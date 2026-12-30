//! A reminder in the world of the scenes.

use super::World;
use crate::calendar::date::{Span, Timestamp};
use crate::calendar::reminders::ReminderId;
use crate::pages::calendar::Reminder;

/// What the app keeps of a reminder while it shows.
pub(super) struct Remembered {
    id: ReminderId,
    title: String,
    start: Timestamp,
    all_day: bool,
}

impl Remembered {
    pub(super) fn lend(&self) -> Reminder<'_> {
        Reminder {
            id: &self.id,
            title: &self.title,
            start: self.start,
            all_day: self.all_day,
        }
    }
}

impl World {
    /// A reminder of `title`, which starts in `minutes`, or takes the
    /// whole day without them.
    #[must_use]
    pub fn with_reminder(mut self, title: &str, minutes: Option<i64>) -> Self {
        let start = self.wall().instant();
        let start = start.plus(Span::minutes(minutes.unwrap_or(0)));
        self.reminder = Some(Remembered {
            id: ReminderId::sample(title, start),
            title: title.to_owned(),
            start,
            all_day: minutes.is_none(),
        });
        self
    }
}
