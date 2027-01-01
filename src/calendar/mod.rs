//! The calendar engine. It is pure: no clock, no files, no network and no
//! Windows calls. The time comes in as an argument and time zone data
//! through [`zone::Zones`]. The two parts that are not say so: [`saved`]
//! keeps the calendars on disk and the worker of [`sync`] fetches feeds on
//! a thread of its own, through a network that is handed to it.
//!
//! From the bottom up: [`date`] has the days and times, [`zone`] the time
//! zones, [`event`] what an event is and [`ical`] reads events from a feed.
//! [`rrule`] works out when events take place, [`store`] keeps the
//! calendars and [`agenda`] turns them into what a viewer sees on a day.
//! [`entry`] reads an event that is typed on one line, [`join`] finds the
//! link to its meeting, [`reminders`] says which reminders to show and
//! [`write`] turns events back into a calendar file.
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
pub mod reminders;
pub mod rrule;
pub mod saved;
pub mod store;
pub mod sync;
pub mod write;
pub mod zone;

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod todo_tests;
