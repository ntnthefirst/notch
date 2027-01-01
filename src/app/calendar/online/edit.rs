//! What the user changes in the calendars of their accounts. It shows at
//! once, is kept on disk, and goes to the server at the next tick.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::accounts::patch::{Pen, is_single};
use crate::accounts::shelf::events;
use crate::app::calendar::Calendars;
use crate::app::calendar::changes::{Place, UNDO, Undo};
use crate::calendar::agenda::CalendarId;
use crate::calendar::date::Timestamp;
use crate::calendar::event::Event;
use crate::calendar::store::{Draft, StoreError, compose, revise};
use crate::calendar::zone::NamedZones;
use crate::net::{HttpsUrl, Purpose};
use crate::pages::calendar::CalendarEffect;
use crate::platform::random;

/// The random bytes in the identifier of a new event: enough for no two
/// PCs to ever make the same one.
const UID_BYTES: usize = 16;

impl Calendars {
    /// Carries out what is about a calendar of an account. Anything else is
    /// handed back.
    pub(in crate::app::calendar) fn take_online(
        &mut self,
        effect: CalendarEffect,
        now: Timestamp,
    ) -> Option<CalendarEffect> {
        let online = |calendar| match calendar {
            CalendarId::Subscribed(id) => Some(id),
            CalendarId::Own => None,
        };
        let about = match &effect {
            // A server of calendars has no place for a to-do: it stays here.
            CalendarEffect::Add(draft) if draft.task.is_some() => None,
            CalendarEffect::Add(_) => self.online.accounts.target,
            CalendarEffect::Change(uid, _)
            | CalendarEffect::Remind(uid, _)
            | CalendarEffect::Skip(uid, _)
            | CalendarEffect::Delete(uid) => online(uid.calendar()),
            CalendarEffect::Undo => {
                let place = self.undo.as_ref()?.online.as_ref();
                place.map(|place| place.calendar)
            }
            _ => None,
        };
        let Some(calendar) = about else {
            return Some(effect);
        };
        if !self.is_ready(now) {
            return None;
        }
        let done = match effect {
            CalendarEffect::Add(draft) => self.send_new(calendar, *draft, now),
            CalendarEffect::Change(uid, draft) => {
                self.send_change(calendar, uid.as_str(), now, |_| *draft)
            }
            CalendarEffect::Remind(uid, reminder) => {
                self.send_change(calendar, uid.as_str(), now, |event| {
                    let mut draft = Draft::of(event);
                    draft.reminders = reminder.into_iter().collect();
                    draft
                })
            }
            CalendarEffect::Delete(uid) => self.send_away(calendar, uid.as_str(), now),
            CalendarEffect::Undo => {
                self.bring_back(now);
                Ok(())
            }
            // Only of an event that repeats, and those are not changed here.
            _ => Err(StoreError::ReadOnly),
        };
        if let Err(error) = done {
            self.tell(error.sentence(self.lang), now);
        }
        None
    }

    fn send_new(&mut self, calendar: u32, draft: Draft, now: Timestamp) -> Result<(), StoreError> {
        let linked = self.online.accounts.linked(calendar);
        let url = linked.map(|linked| linked.url.as_str()).unwrap_or_default();
        let url = HttpsUrl::parse(url, Purpose::Source).map_err(|_| StoreError::UnknownCalendar)?;
        let mut bytes = [0; UID_BYTES];
        random::fill(&mut bytes).map_err(|_| StoreError::UnknownCalendar)?;
        let digits: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let uid = format!("notch-{digits}");
        let event = compose(uid, draft)?;
        let pen = Pen {
            zones: &*self.zones,
            stamp: now,
        };
        let data = pen.create(&event);
        let href = format!("{}/{}.ics", url.target().trim_end_matches('/'), event.uid);
        self.put(calendar, &href, event, data)
    }

    fn send_change(
        &mut self,
        calendar: u32,
        uid: &str,
        now: Timestamp,
        draft: impl FnOnce(&Event) -> Draft,
    ) -> Result<(), StoreError> {
        let (href, data, old) = self.find(calendar, uid)?;
        let mut new = old.clone();
        revise(&mut new, draft(&old))?;
        let pen = Pen {
            zones: &*self.zones,
            stamp: now,
        };
        let data = pen.edit(&data, &old, &new).ok_or(StoreError::ReadOnly)?;
        self.put(calendar, &href, new, data)
    }

    /// Where an event is, the file it is in, and what that says. Only for one
    /// the user can change here.
    fn find(&self, calendar: u32, uid: &str) -> Result<(String, Arc<str>, Event), StoreError> {
        if !self.online.writes(calendar) {
            return Err(StoreError::ReadOnly);
        }
        let kept = self.online.shelves.get(&calendar);
        let shelf = &kept.ok_or(StoreError::UnknownCalendar)?.shelf;
        let href = shelf.find(uid).ok_or(StoreError::UnknownEvent)?;
        let data = shelf.items.get(href).and_then(|item| item.shown());
        let data = Arc::clone(data.ok_or(StoreError::UnknownEvent)?);
        let mut events = events(&data);
        if !is_single(&events) {
            return Err(StoreError::ReadOnly);
        }
        let event = events.pop().ok_or(StoreError::UnknownEvent)?;
        Ok((href.to_owned(), data, event))
    }

    fn put(
        &mut self,
        calendar: u32,
        href: &str,
        event: Event,
        data: String,
    ) -> Result<(), StoreError> {
        let kept = self.online.shelves.get_mut(&calendar);
        let kept = kept.ok_or(StoreError::UnknownCalendar)?;
        Arc::make_mut(&mut kept.shelf).put(href, &event.uid, data);
        self.undo = None;
        self.trouble = None;
        self.show(calendar, &event.uid.clone(), vec![event]);
        self.online.ask_for(calendar);
        Ok(())
    }

    /// Takes an event out. It goes from the server once it can no longer be
    /// put back.
    fn send_away(&mut self, calendar: u32, uid: &str, now: Timestamp) -> Result<(), StoreError> {
        let (href, _, event) = self.find(calendar, uid)?;
        let kept = self.online.shelves.get_mut(&calendar);
        let shelf = Arc::make_mut(&mut kept.ok_or(StoreError::UnknownCalendar)?.shelf);
        let before = shelf.items.get(&href).cloned();
        let before = before.ok_or(StoreError::UnknownEvent)?;
        shelf.delete(&href);
        self.trouble = None;
        self.undo = Some(Undo {
            event,
            until: now.plus(UNDO),
            online: Some(Place {
                calendar,
                href,
                before,
            }),
        });
        self.show(calendar, uid, Vec::new());
        Ok(())
    }

    /// Puts back what was deleted a moment ago.
    fn bring_back(&mut self, now: Timestamp) {
        let Some(Undo { event, online, .. }) = self.undo.take() else {
            return;
        };
        let Some(place) = online else {
            return;
        };
        let kept = self.online.shelves.get_mut(&place.calendar);
        let kept = kept.filter(|kept| kept.shelf.items.contains_key(&place.href));
        let Some(kept) = kept else {
            // It went from the server meanwhile, or the calendar is off.
            self.rescue(vec![event], now);
            return;
        };
        let shelf = Arc::make_mut(&mut kept.shelf);
        shelf.restore(&place.href, place.before);
        let shown = shelf.items.get(&place.href).and_then(|item| item.shown());
        let shown = shown.map(|data| events(data)).unwrap_or_default();
        self.show(place.calendar, &event.uid, shown);
    }

    /// Shows `events` in the place of what had this identifier, and has the
    /// calendar written.
    fn show(&mut self, calendar: u32, uid: &str, events: Vec<Event>) {
        let uids = BTreeSet::from([uid.to_owned()]);
        let store = Arc::make_mut(&mut self.store);
        // A shelf belongs to a calendar that is in the store.
        let _ = store.amend(calendar, &uids, events, NamedZones::new());
        self.revision += 1;
        self.save_shelf(calendar);
    }
}
