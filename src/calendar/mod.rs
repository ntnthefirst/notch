//! The calendar engine. Everything in here is pure: no clock, no files, no
//! Windows calls. Time zone data comes in through [`zone::Zones`].

pub mod agenda;
pub mod clock;
pub mod date;
pub mod event;
pub mod ical;
pub mod limits;
pub mod rrule;
pub mod store;
pub mod zone;

#[cfg(test)]
pub(crate) mod testing;
