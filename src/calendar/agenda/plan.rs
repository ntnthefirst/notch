//! An agenda that can be kept. Working one out takes time, so that is
//! done away from the window; a [`Plan`] is what comes back, and gives
//! the agenda for a frame in no time.

use std::fmt;
use std::sync::Arc;

use super::{Agenda, Entry, Source};
use crate::calendar::date::{Date, DateTime, Timestamp};
use crate::calendar::event::Event;
use crate::calendar::store::Store;
use crate::calendar::zone::Zones;

/// One occurrence, with its event named by its place in the store.
#[derive(Clone, Copy)]
struct Planned {
    source: usize,
    event: usize,
    all_day: bool,
    start: Timestamp,
    end: Timestamp,
    local_start: DateTime,
    local_end: DateTime,
}

/// The agenda of a store over a stretch of days, together with the store
/// as it was then.
#[derive(Clone)]
pub struct Plan {
    store: Arc<Store>,
    first: Date,
    bounds: Vec<Timestamp>,
    entries: Vec<Planned>,
}

impl Plan {
    /// Works out the agenda, as [`Agenda::build`] does.
    pub fn build(
        store: Arc<Store>,
        zones: &dyn Zones,
        viewer: &str,
        first: Date,
        days: u32,
    ) -> Self {
        let (bounds, entries) = {
            let sources = store.sources();
            let agenda = Agenda::build(&sources, zones, viewer, first, days);
            let entries = agenda.entries.iter();
            let entries = entries.filter_map(|entry| planned(&sources, entry));
            (agenda.bounds.clone(), entries.collect())
        };
        Self {
            store,
            first,
            bounds,
            entries,
        }
    }

    /// The first day, and how many there are.
    pub fn first_day(&self) -> Date {
        self.first
    }

    pub fn day_count(&self) -> usize {
        self.bounds.len().saturating_sub(1)
    }

    /// The agenda, to be looked at for a moment.
    pub fn agenda(&self) -> Agenda<'_> {
        let sources = self.store.sources();
        let entries = self.entries.iter().filter_map(|planned| {
            let source = sources.get(planned.source)?;
            Some(Entry {
                calendar: source.calendar,
                colour: source.colour,
                event: source.events.get(planned.event)?,
                all_day: planned.all_day,
                start: planned.start,
                end: planned.end,
                local_start: planned.local_start,
                local_end: planned.local_end,
            })
        });
        Agenda {
            first: self.first,
            bounds: self.bounds.clone(),
            entries: entries.collect(),
        }
    }
}

/// Counts, and never what is in the calendar.
impl fmt::Debug for Plan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Plan")
            .field("first", &self.first)
            .field("days", &self.day_count())
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

fn planned(sources: &[Source<'_>], entry: &Entry<'_>) -> Option<Planned> {
    let is_source = |source: &Source<'_>| source.calendar == entry.calendar;
    let source = sources.iter().position(is_source)?;
    Some(Planned {
        source,
        event: place_of(sources.get(source)?.events, entry.event)?,
        all_day: entry.all_day,
        start: entry.start,
        end: entry.end,
        local_start: entry.local_start,
        local_end: entry.local_end,
    })
}

/// Where in `events` the very event `event` is. It is told by its place
/// in memory: two events can be the same in everything they say.
fn place_of(events: &[Event], event: &Event) -> Option<usize> {
    let from = events.as_ptr() as usize;
    let at = std::ptr::from_ref(event) as usize;
    let index = at.checked_sub(from)? / size_of::<Event>();
    (index < events.len()).then_some(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::entry::{self, Context, DateOrder};
    use crate::calendar::event::ZoneRef;
    use crate::calendar::testing::{BRUSSELS, at, date, zones};

    fn store(lines: &[&str]) -> Arc<Store> {
        let context = Context {
            now: at(2026, 11, 10, 10, 56),
            zone: ZoneRef::Named(BRUSSELS.to_owned()),
            order: DateOrder::DayMonthYear,
        };
        let mut store = Store::new();
        for line in lines {
            store.create(entry::read(line, &context).draft).unwrap();
        }
        Arc::new(store)
    }

    #[test]
    fn a_plan_gives_the_agenda_it_was_made_from() {
        // The two lunches say the same: each still is its own event.
        let store = store(&[
            "elke dag 9u stand-up",
            "vandaag 12u lunch",
            "vandaag 12u lunch",
            "verjaardag Mila 15 november",
        ]);
        let (zones, first) = (zones(), date(2026, 11, 9));
        let plan = Plan::build(Arc::clone(&store), &zones, BRUSSELS, first, 21);
        let agenda = Agenda::build(&store.sources(), &zones, BRUSSELS, first, 21);
        assert_eq!(plan.agenda().entries(), agenda.entries());
        assert_eq!(plan.agenda().bounds, agenda.bounds);
        assert_eq!(plan.day_count(), 21);
        let same = |one: &Entry<'_>, other: &Entry<'_>| std::ptr::eq(one.event, other.event);
        let planned = plan.agenda();
        assert!(
            planned
                .entries()
                .iter()
                .zip(agenda.entries())
                .all(|(one, other)| same(one, other))
        );
    }

    #[test]
    fn a_plan_keeps_its_store_when_the_calendar_goes_on() {
        let mut current = store(&["vandaag 12u lunch"]);
        let plan = Plan::build(
            Arc::clone(&current),
            &zones(),
            BRUSSELS,
            date(2026, 11, 9),
            7,
        );
        let uid = current.own_events()[0].uid.clone();
        Arc::make_mut(&mut current).delete(&uid).unwrap();
        assert_eq!(plan.agenda().entries().len(), 1);
        assert!(!format!("{plan:?}").contains("lunch"));
    }
}
