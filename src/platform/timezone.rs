//! The time zones Windows knows, for the calendar.
//!
//! A zone is found by its Windows name (`Romance Standard Time`, which is
//! what Outlook writes into a calendar) or by its IANA name
//! (`Europe/Brussels`, which is what everyone else writes). IANA names are
//! translated by ICU when Windows has it, and otherwise by a table of the
//! common ones. The offsets come from the per-year data in the registry, so
//! a year in which the rules were different is still right.

mod dynamic;
mod iana;
mod icu;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use windows::Win32::System::Time::DYNAMIC_TIME_ZONE_INFORMATION;

use crate::calendar::date::Timestamp;
use crate::calendar::zone::{UtcOffset, YearOffsets, Zones, offset_by_year};

/// A calendar can name any number of made-up zones. Beyond this many names
/// the answers are no longer remembered, only worked out again.
const MAX_REMEMBERED_NAMES: usize = 512;
/// Years of zone data to remember before starting over.
const MAX_REMEMBERED_YEARS: usize = 4_096;

/// The name of the zone the user has set in Windows, such as
/// `Romance Standard Time`. [`SystemZones`] knows it.
pub fn local_zone() -> Option<String> {
    let name = dynamic::key_name(&dynamic::current_zone()?);
    (!name.is_empty()).then_some(name)
}

/// The zones of this Windows installation.
#[derive(Default)]
pub struct SystemZones {
    icu: OnceLock<Option<icu::Icu>>,
    /// Every zone with the name Windows keeps it under, read from the
    /// registry on first use.
    zones: OnceLock<Vec<(String, DYNAMIC_TIME_ZONE_INFORMATION)>>,
    remembered: Mutex<Remembered>,
}

/// What has been worked out so far. An agenda asks about the same few zones
/// and years again and again.
#[derive(Default)]
struct Remembered {
    /// For each name asked about: where its zone sits in the list of zones,
    /// or `None` when Windows has no such zone.
    names: HashMap<String, Option<usize>>,
    years: HashMap<(usize, i32), Option<YearOffsets>>,
}

impl SystemZones {
    pub fn new() -> Self {
        Self::default()
    }

    fn zones(&self) -> &[(String, DYNAMIC_TIME_ZONE_INFORMATION)] {
        self.zones.get_or_init(|| {
            dynamic::all_zones()
                .into_iter()
                .map(|zone| (dynamic::key_name(&zone), zone))
                .collect()
        })
    }

    /// Where the zone with this Windows name sits in the list. Case does
    /// not matter.
    fn position(&self, windows_name: &str) -> Option<usize> {
        self.zones()
            .iter()
            .position(|(name, _)| name.eq_ignore_ascii_case(windows_name))
    }

    /// The Windows name for an IANA zone name.
    fn windows_name(&self, iana: &str) -> Option<String> {
        self.icu
            .get_or_init(icu::Icu::load)
            .as_ref()
            .and_then(|icu| icu.windows_name(iana))
            .or_else(|| iana::windows_name(iana).map(str::to_owned))
    }

    /// Where the zone with this Windows or IANA name sits in the list.
    fn index_of(&self, remembered: &mut Remembered, name: &str) -> Option<usize> {
        if let Some(known) = remembered.names.get(name) {
            return *known;
        }
        let index = self
            .position(name)
            .or_else(|| self.position(&self.windows_name(name)?));
        if remembered.names.len() < MAX_REMEMBERED_NAMES {
            remembered.names.insert(name.to_owned(), index);
        }
        index
    }

    fn year(&self, remembered: &mut Remembered, index: usize, year: i32) -> Option<YearOffsets> {
        if let Some(known) = remembered.years.get(&(index, year)) {
            return *known;
        }
        let (_, zone) = self.zones().get(index)?;
        let offsets = dynamic::year_offsets(zone, year);
        if remembered.years.len() >= MAX_REMEMBERED_YEARS {
            remembered.years.clear();
        }
        remembered.years.insert((index, year), offsets);
        offsets
    }
}

impl Zones for SystemZones {
    fn offset_at(&self, zone: &str, at: Timestamp) -> Option<UtcOffset> {
        // A panic elsewhere cannot leave this data half written: every
        // entry is inserted whole.
        let mut remembered = self
            .remembered
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let index = self.index_of(&mut remembered, zone)?;
        offset_by_year(at, |year| self.year(&mut remembered, index, year))
    }
}
