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

/// The longest line that is read as an event typed by hand. A longer one
/// is kept as a title and nothing else.
pub const MAX_ENTRY_BYTES: usize = 512;
/// How long a typed event lasts when the line gives a start and no end.
pub const ENTRY_DEFAULT_MINUTES: i64 = 60;
/// The hour from which a reading on a 12-hour clock that names no half of
/// the day counts as morning: `half 8` is 07:30, `half 3` is 14:30.
pub const ENTRY_DAY_STARTS_HOUR: u8 = 7;
/// The longest length a typed event can be given, in days.
pub const MAX_ENTRY_DAYS: u32 = 366;
/// The largest "every so many" a typed repeat can have.
pub const MAX_ENTRY_INTERVAL: u32 = 99;

/// How long before a meeting starts its link is offered to join it.
pub const JOIN_LEAD_MINUTES: i64 = 5;

/// How often a calendar that is subscribed to is fetched again.
pub const SYNC_INTERVAL_MINUTES: i64 = 30;
/// How long to stay away from a calendar after a fetch that failed. The
/// wait doubles with every failure in a row.
pub const SYNC_RETRY_MINUTES: i64 = 2;
/// The longest wait after failures.
pub const SYNC_RETRY_MAX_MINUTES: i64 = 240;
/// How long one request for a calendar may take. A server that sends the
/// request on to another address starts a new one.
pub const SYNC_TIMEOUT_SECONDS: u64 = 30;
/// How long each step of a request may take, in milliseconds: finding the
/// server, connecting, sending, and every wait for more of the feed.
pub const SYNC_STEP_MS: u32 = 10_000;
/// Bytes kept of what a server calls a version of its feed.
pub const MAX_VALIDATOR_BYTES: usize = 256;

/// How long a reminder that was missed is still shown after it came due,
/// when its event is over already.
pub const REMINDER_GRACE_MINUTES: i64 = 15;
/// How long a reminder that was put off stays away. Shorter than the
/// shortest warning there is to choose, so it comes back in time.
pub const REMINDER_SNOOZE_MINUTES: i64 = 5;
/// Reminders that came due longer ago than this are never shown.
pub const REMINDER_LOOKBACK_HOURS: i64 = 24;
/// Reminders remembered as shown, and as snoozed.
pub const MAX_REMINDER_MARKS: usize = 4_096;
