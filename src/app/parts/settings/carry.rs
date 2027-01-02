//! Carries out what the window asked for, and hands on what belongs to
//! other parts.

use super::Settings;
use crate::app::parts::ai::Ai;
use crate::app::parts::calendar::Calendar;
use crate::app::parts::mail::Mail;
use crate::app::parts::smart::Smart;
use crate::app::parts::{Ask, Part, With};
use crate::calendar::store::StoreError;
use crate::pages::{ClipEffect, Effect, Link};
use crate::platform::protect::SecretLink;
use crate::settings_window::apply::{Book, Handed};
use crate::settings_window::{CalendarEntry, SettingsEffect};

/// Stands in when the calendars could not be started.
pub(super) struct NoCalendars;

impl Book for NoCalendars {
    fn entries(&self) -> Vec<CalendarEntry> {
        Vec::new()
    }

    fn add(&mut self, _: &str, _: u8, _: SecretLink) -> Result<(), StoreError> {
        Err(StoreError::UnknownCalendar)
    }

    fn change(&mut self, _: u32, _: &str, _: u8) -> Result<(), StoreError> {
        Err(StoreError::UnknownCalendar)
    }

    fn remove(&mut self, _: u32) -> Result<(), StoreError> {
        Err(StoreError::UnknownCalendar)
    }
}

impl Settings {
    pub(super) fn carry(
        &mut self,
        effect: SettingsEffect,
        ai: &Ai,
        calendar: &mut Calendar,
        smart: &mut Smart,
        mail: &mut Mail,
        with: &mut With<'_>,
    ) {
        let Some(backend) = &mut self.backend else {
            return;
        };
        let of_calendars = matches!(
            effect,
            SettingsEffect::AddCalendar { .. }
                | SettingsEffect::ChangeCalendar { .. }
                | SettingsEffect::RemoveCalendar(_)
                | SettingsEffect::Account(_)
                | SettingsEffect::SyncCalendars
        );
        if of_calendars {
            // So they know what time it is.
            calendar.heard(with);
        }
        let outcome = match calendar.book() {
            Some(book) => backend.carry(effect, book),
            None => backend.carry(effect, &mut NoCalendars),
        };
        if let Some(window) = &self.window {
            if outcome.sentence.is_some() {
                window.say(outcome.sentence);
            }
            if outcome.added {
                window.calendar_added();
            }
        }
        match outcome.handed {
            Some(Handed::Changed(changes)) if !changes.is_empty() => {
                let now = backend.settings().clone();
                with.ask(Ask::Settings(Box::new(move |settings| *settings = now)));
            }
            Some(Handed::ClearClipboard) => {
                with.ask(Ask::Do(Effect::Clipboard(ClipEffect::ForgetAll)));
            }
            Some(Handed::ResetHabits) => smart.reset(),
            // The AI part does it: one thread writes the files of the tools.
            Some(Handed::Ai(effect)) => with.ask(Ask::Do(Effect::Ai(effect))),
            Some(Handed::Share(form)) => {
                if let Some(text) = ai.share(form) {
                    with.ask(Ask::Do(Effect::CopyText(text)));
                }
            }
            Some(Handed::Mail(wish)) => {
                let refused = mail.wish(&wish, with).err();
                if let (Some(window), Some(why)) = (&self.window, refused) {
                    window.say(Some(why.sentence(backend.lang()).to_owned()));
                }
            }
            Some(Handed::OpenLink(link)) => with.ask(Ask::Do(Effect::OpenLink(link))),
            Some(Handed::ShowPage(page)) => with.ask(Ask::Open(Some(page))),
            Some(Handed::OpenSite(site)) => {
                if let Some(link) = Link::parse(site) {
                    with.ask(Ask::Do(Effect::OpenLink(link)));
                }
            }
            Some(Handed::Copy(text)) => with.ask(Ask::Do(Effect::CopyText(text))),
            _ => {}
        }
        if of_calendars {
            // They fetch what is new and the panel shows it.
            calendar.heard(with);
            with.redraw();
        }
        self.stale = true;
    }
}
