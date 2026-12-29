//! How much the calendar engine accepts and how much work it will do.
//!
//! Feeds come from the network and can hold anything. Every list, text and
//! loop in the engine is bounded by one of these, so no input can make it
//! run or grow without end.

/// The largest feed that is parsed at all.
pub const MAX_FEED_BYTES: usize = 16 * 1024 * 1024;
/// The longest line after unfolding. Longer ones are attachments, not
/// anything an agenda shows, and are dropped.
pub const MAX_LINE_BYTES: usize = 256 * 1024;
/// Events kept from one feed.
pub const MAX_EVENTS: usize = 50_000;
/// How deep components may nest before the rest is ignored.
pub const MAX_NESTING: usize = 8;

/// Characters kept of a title or a place.
pub const MAX_TITLE_CHARS: usize = 512;
/// Characters kept of a description.
pub const MAX_DESCRIPTION_CHARS: usize = 16_384;
/// Characters kept of a link, an identifier or a zone name.
pub const MAX_ID_CHARS: usize = 2_048;

/// Extra dates and excluded dates kept per event, each.
pub const MAX_RECURRENCE_DATES: usize = 2_048;
/// Reminders kept per event.
pub const MAX_REMINDERS: usize = 8;
/// Values kept in one list of a repeat rule, such as the weekdays.
pub const MAX_RULE_LIST: usize = 64;
/// Time zone definitions kept from one feed.
pub const MAX_ZONES: usize = 128;
/// Rules kept per time zone definition.
pub const MAX_OBSERVANCES: usize = 512;

/// Periods (days, weeks, months or years) a repeat rule is followed through
/// in one expansion. Rules that end after a number of occurrences have to
/// be counted from their start; this is more than 500 years of days.
pub const MAX_PERIODS: i64 = 200_000;
/// Occurrences one event yields in one expansion.
pub const MAX_OCCURRENCES: usize = 4_096;
/// Periods all the repeat rules of one calendar are followed through
/// together when its occurrences are worked out.
pub const MAX_TOTAL_PERIODS: i64 = 8_000_000;
/// Occurrences one calendar yields for one stretch of days.
pub const MAX_CALENDAR_OCCURRENCES: usize = 100_000;
/// The longest stretch of days an agenda is built for.
pub const MAX_AGENDA_DAYS: u32 = 800;

/// Calendars the user can subscribe to.
pub const MAX_CALENDARS: usize = 32;
