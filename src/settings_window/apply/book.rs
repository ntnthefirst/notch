//! The subscribed calendars, as the window's requests reach them.

use crate::app::calendar::{AccountAct, AccountEntry, Calendars, JoinState};
use crate::calendar::store::StoreError;
use crate::platform::protect::SecretLink;
use crate::settings_window::CalendarEntry;
use crate::strings::Text;

pub trait Book {
    fn entries(&self) -> Vec<CalendarEntry>;
    fn add(&mut self, name: &str, colour: u8, link: SecretLink) -> Result<(), StoreError>;
    fn change(&mut self, id: u32, name: &str, colour: u8) -> Result<(), StoreError>;
    fn remove(&mut self, id: u32) -> Result<(), StoreError>;
    fn accounts(&self) -> Vec<AccountEntry> {
        Vec::new()
    }
    fn joining(&self) -> JoinState {
        JoinState::Idle
    }
    fn manage(&mut self, _: AccountAct) -> Result<(), Text> {
        Err(Text::CalendarSyncFailed)
    }
    fn sync(&mut self) {}
}

impl Book for Calendars {
    fn entries(&self) -> Vec<CalendarEntry> {
        let entries = self.listed().into_iter().map(|one| CalendarEntry {
            id: one.id,
            name: one.name,
            host: one.host,
            colour: one.colour,
            stale: one.stale,
        });
        entries.collect()
    }

    fn add(&mut self, name: &str, colour: u8, link: SecretLink) -> Result<(), StoreError> {
        self.subscribe(name, colour, link).map(drop)
    }

    fn change(&mut self, id: u32, name: &str, colour: u8) -> Result<(), StoreError> {
        self.restyle(id, name, colour)
    }

    fn remove(&mut self, id: u32) -> Result<(), StoreError> {
        self.unsubscribe(id)
    }

    fn accounts(&self) -> Vec<AccountEntry> {
        self.accounts()
    }

    fn joining(&self) -> JoinState {
        self.joining()
    }

    fn manage(&mut self, act: AccountAct) -> Result<(), Text> {
        self.manage(act)
    }

    fn sync(&mut self) {
        self.sync_now();
    }
}
