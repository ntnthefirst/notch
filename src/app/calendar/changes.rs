//! What the user changes in the calendar, the way back, and what is told
//! about it.

use std::sync::Arc;

use super::desk::Job;
use super::{Calendars, Timestamp};
use crate::calendar::date::Span;
use crate::calendar::event::Event;
use crate::calendar::limits::REMINDER_SNOOZE_MINUTES;
use crate::calendar::store::{Draft, Store, StoreError};
use crate::pages::Wall;
use crate::pages::calendar::{CalendarEffect, Notice};
use crate::strings::Text;

/// How long something that was deleted can be put back with one click.
const UNDO: Span = Span::seconds(10);
/// How long a sentence about what went wrong stays.
const TROUBLE: Span = Span::seconds(12);

/// What only the app can do about an effect of the calendar page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Nothing,
    /// Show the settings of the calendars.
    Settings,
}

/// The event as it was before it was deleted, or before one of its times
/// was.
pub(super) struct Undo {
    event: Event,
    until: Timestamp,
}

impl Calendars {
    /// Carries out what the calendar page asked for.
    pub fn take(&mut self, effect: CalendarEffect, wall: Wall) -> Asked {
        let now = wall.instant();
        match effect {
            CalendarEffect::Look(day) => self.look = day,
            CalendarEffect::Settings => return Asked::Settings,
            CalendarEffect::Refresh => self.sync_now(),
            CalendarEffect::Add(draft) => {
                self.change(now, |store| store.create(*draft).map(|_| ()));
            }
            CalendarEffect::Change(uid, draft) => {
                self.change(now, |store| store.edit(uid.as_str(), *draft).map(|_| ()));
            }
            CalendarEffect::Remind(uid, reminder) => {
                self.change(now, |store| {
                    let event = store.event(uid.as_str()).ok_or(StoreError::UnknownEvent)?;
                    let mut draft = Draft::of(event);
                    draft.reminders = reminder.into_iter().collect();
                    store.edit(uid.as_str(), draft).map(|_| ())
                });
            }
            CalendarEffect::Seen(id) => self.shown(id),
            CalendarEffect::Snooze(id) => {
                self.snooze(id, now.plus(Span::minutes(REMINDER_SNOOZE_MINUTES)));
            }
            CalendarEffect::Tick(uid) => {
                self.change(now, |store| store.tick(uid.as_str()));
            }
            CalendarEffect::Delete(uid) => {
                self.remove(uid.as_str(), now, |store| {
                    store.delete(uid.as_str()).map(|_| ())
                });
            }
            CalendarEffect::Skip(uid, start) => {
                self.remove(uid.as_str(), now, |store| store.skip(uid.as_str(), start));
            }
            CalendarEffect::Undo => {
                if let Some(undo) = self.undo.take() {
                    self.change(now, |store| store.restore(undo.event));
                }
            }
        }
        Asked::Nothing
    }

    /// Fetches everything that comes from somewhere else, now. Whatever
    /// asks for that comes through here.
    pub fn sync_now(&mut self) {
        if self.is_locked {
            // The file may have been let go of since.
            self.is_loaded = !self.desk.send(Job::Load);
        }
        if let Some(feeds) = &mut self.feeds {
            feeds.ask_all();
        }
    }

    /// Takes something out, and keeps the event as it was for a moment.
    fn remove(
        &mut self,
        uid: &str,
        now: Timestamp,
        remove: impl FnOnce(&mut Store) -> Result<(), StoreError>,
    ) {
        let before = self.store.event(uid).cloned();
        if self.change(now, remove) {
            self.undo = before.map(|event| Undo {
                event,
                until: now.plus(UNDO),
            });
        }
    }

    /// Changes the store and has it saved. What cannot be done is told.
    fn change(
        &mut self,
        now: Timestamp,
        change: impl FnOnce(&mut Store) -> Result<(), StoreError>,
    ) -> bool {
        if !self.is_loaded || self.is_locked {
            // What is on disk is not known: saving now would write over
            // events nobody has seen.
            self.tell(Text::CalendarFileUnreadable.get(self.lang), now);
            return false;
        }
        if let Err(error) = change(Arc::make_mut(&mut self.store)) {
            self.tell(error.sentence(self.lang), now);
            return false;
        }
        self.undo = None;
        self.trouble = None;
        self.revision += 1;
        let job = Job::Save(Arc::clone(&self.store), self.links.clone(), now);
        if !self.desk.send(job) {
            self.tell(Text::CalendarSaveFailed.get(self.lang), now);
        }
        true
    }

    /// Shows a sentence about what went wrong for a moment.
    pub(super) fn tell(&mut self, sentence: &'static str, now: Timestamp) {
        self.trouble = Some((sentence, now.plus(TROUBLE)));
    }

    /// Takes away what has been told long enough. Returns whether there
    /// was anything.
    pub(super) fn forget_notices(&mut self, now: Timestamp) -> bool {
        let before = self.notice().is_some();
        self.undo.take_if(|undo| undo.until <= now);
        self.trouble.take_if(|(_, until)| *until <= now);
        before != self.notice().is_some()
    }

    /// When the first of what is told is to go.
    pub(super) fn notices_end(&self) -> impl Iterator<Item = Timestamp> {
        let undo = self.undo.as_ref().map(|undo| undo.until);
        undo.into_iter().chain(self.trouble.map(|(_, until)| until))
    }

    /// What the page has to tell. What went wrong goes first.
    pub(super) fn notice(&self) -> Option<Notice<'_>> {
        let trouble = self.trouble.map(|(sentence, _)| Notice::Trouble(sentence));
        let undo = self.undo.as_ref();
        trouble.or_else(|| undo.map(|undo| Notice::Deleted(&undo.event.summary)))
    }
}
