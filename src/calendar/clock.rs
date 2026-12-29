//! Ties the clock readings of events to instants, for one viewer.
//!
//! Events say when they happen as a reading of the clock in some zone, or
//! in no zone at all. A [`Clock`] knows the zones and where the viewer is,
//! and always has an answer: a zone nobody knows is read as the viewer's
//! own, and a viewer zone nobody knows as UTC. An agenda that is an hour
//! off is better than an empty one.

use super::date::{Date, DateTime, Timestamp};
use super::event::{ZoneRef, ZonedTime};
use super::zone::{LocalTime, UtcOffset, Zones};

#[derive(Clone, Copy)]
pub struct Clock<'a> {
    zones: &'a dyn Zones,
    viewer: &'a str,
}

impl<'a> Clock<'a> {
    /// A clock for a viewer in the named zone.
    pub fn new(zones: &'a dyn Zones, viewer: &'a str) -> Self {
        Self { zones, viewer }
    }

    /// The same viewer, looking zones up somewhere else. A calendar that
    /// brings its own zone definitions is read with those added.
    pub fn with_zones<'b>(&self, zones: &'b dyn Zones) -> Clock<'b>
    where
        'a: 'b,
    {
        Clock {
            zones,
            viewer: self.viewer,
        }
    }

    /// The instant a reading stands for.
    pub fn instant(&self, time: &ZonedTime) -> Timestamp {
        self.instant_in(&time.zone, time.local)
    }

    /// The instant at which the clocks of a zone show `local`. A reading
    /// the clocks skip counts as if they had not jumped yet; one they show
    /// twice is the first of the two.
    pub fn instant_in(&self, zone: &ZoneRef, local: DateTime) -> Timestamp {
        let named = match zone {
            ZoneRef::Utc => return Timestamp::from_utc(local),
            ZoneRef::Named(id) => self.zones.to_utc(id, local),
            ZoneRef::Floating => None,
        };
        named
            .or_else(|| self.zones.to_utc(self.viewer, local))
            .map_or(Timestamp::from_utc(local), LocalTime::instant)
    }

    /// What the clocks of a zone show at an instant.
    pub fn reading(&self, zone: &ZoneRef, at: Timestamp) -> DateTime {
        let named = match zone {
            ZoneRef::Utc => return at.utc(),
            ZoneRef::Named(id) => self.zones.offset_at(id, at),
            ZoneRef::Floating => None,
        };
        named
            .or_else(|| self.zones.offset_at(self.viewer, at))
            .unwrap_or(UtcOffset::UTC)
            .local(at)
    }

    /// What the viewer's clock shows at an instant.
    pub fn local(&self, at: Timestamp) -> DateTime {
        self.reading(&ZoneRef::Floating, at)
    }

    /// The day it is for the viewer at an instant.
    pub fn day(&self, at: Timestamp) -> Date {
        self.local(at).date()
    }

    /// The instant at which a day starts for the viewer.
    pub fn day_start(&self, day: Date) -> Timestamp {
        self.instant_in(&ZoneRef::Floating, day.midnight())
    }
}
