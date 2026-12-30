//! What the settings window does with the calendars that were added by
//! their link.

use std::sync::Arc;

use super::Calendars;
use super::desk::Job;
use crate::calendar::store::StoreError;
use crate::platform::protect::SecretLink;

impl Calendars {
    /// Adds a calendar by its link, which is fetched at the next tick. A
    /// calendar without a name takes the one its feed gives itself.
    pub fn subscribe(
        &mut self,
        name: &str,
        colour: u8,
        link: SecretLink,
    ) -> Result<u32, StoreError> {
        let id = Arc::make_mut(&mut self.store).subscribe(name, colour)?;
        self.links.set(id, link.clone());
        if let Some(feeds) = &mut self.feeds {
            feeds.add(id, link);
        }
        self.save_list();
        Ok(id)
    }

    /// Takes a calendar out, with its link and everything kept of it.
    pub fn unsubscribe(&mut self, id: u32) -> Result<(), StoreError> {
        Arc::make_mut(&mut self.store).unsubscribe(id)?;
        self.links.remove(id);
        self.failures.remove(&id);
        if let Some(feeds) = &mut self.feeds {
            feeds.remove(id);
        }
        self.save_list();
        self.desk.send(Job::Forget(id));
        Ok(())
    }

    /// Gives a calendar another name or colour.
    pub fn restyle(&mut self, id: u32, name: &str, colour: u8) -> Result<(), StoreError> {
        let store = Arc::make_mut(&mut self.store);
        store.rename(id, name)?;
        store.recolour(id, colour)?;
        self.save_list();
        Ok(())
    }

    fn save_list(&mut self) {
        self.revision += 1;
        if !self.is_locked {
            let job = Job::SaveList(Arc::clone(&self.store), self.links.clone());
            self.desk.send(job);
        }
    }
}
