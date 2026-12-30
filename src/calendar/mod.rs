//! The calendar engine. It is pure: no clock, no files, no network and no
//! Windows calls. The time comes in as an argument and time zone data
//! through [`zone::Zones`]. The one part that is not says so: [`saved`]
//! keeps the calendars on disk.
//!
//! From the bottom up: [`date`] has the days and times, [`zone`] the time
//! zones, [`event`] what an event is and [`ical`] reads events from a feed.
//! [`rrule`] works out when events take place, [`store`] keeps the
//! calendars and [`agenda`] turns them into what a viewer sees on a day.
//! [`entry`] reads an event that is typed on one line and [`join`] finds
//! the link to its meeting.
//!
//! Nothing in here logs, and the `Debug` output of events and calendars
//! leaves out what people wrote in them.

pub mod agenda;
pub mod clock;
pub mod date;
pub mod entry;
pub mod event;
pub mod ical;
pub mod join;
pub mod limits;
pub mod rrule;
pub mod saved;
pub mod store;
pub mod write;
pub mod zone;

#[cfg(test)]
pub(crate) mod testing;
