//! What the settings window does with the calendars that were added by
//! their link.

use std::sync::Arc;

use super::Calendars;
use super::desk::Job;
use crate::calendar::store::StoreError;
use crate::net::{HttpsUrl, Purpose};
use crate::platform::protect::SecretLink;

/// One subscribed calendar, without its link.
pub struct Listed {
    pub id: u32,
    pub name: String,
    pub colour: u8,
    pub host: String,
    /// The last fetch failed.
    pub stale: bool,
}

fn host_of(link: &SecretLink) -> String {
    let url = HttpsUrl::parse(link.expose(), Purpose::Source);
    url.map(|url| url.host().to_owned()).unwrap_or_default()
}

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
        self.online.restyle(id, name, colour);
        self.save_list();
        Ok(())
    }

    /// The calendars added by their link, for the settings window. Of a
    /// link only the server is given out: the rest of it is a secret.
    pub fn listed(&self) -> Vec<Listed> {
        let subscriptions = self.store.subscriptions().iter();
        let by_link = subscriptions.filter(|one| !self.online.has(one.id));
        let listed = by_link.map(|one| Listed {
            id: one.id,
            name: one.name.clone(),
            colour: one.colour,
            host: self.links.get(one.id).map(host_of).unwrap_or_default(),
            stale: self.failures.contains_key(&one.id),
        });
        listed.collect()
    }

    pub(super) fn save_list(&mut self) {
        self.revision += 1;
        if !self.is_locked {
            let job = Job::SaveList(Arc::clone(&self.store), self.links.clone());
            self.desk.send(job);
        }
    }
}
