//! Keeps the calendars on disk, in the data folder of the app. Unlike the
//! rest of the calendar engine this reads and writes files.
//!
//! - `calendar/own.ics` holds the user's own events, as a calendar file
//!   that any calendar program opens: the backup is the export.
//! - `calendar/todos.ics` holds the user's to-dos. They have a file of
//!   their own so that a version from before them leaves them alone.
//! - `calendar/calendars.json` lists the calendars subscribed to: number,
//!   name, colour and link. The link is in there sealed for the signed-in
//!   user and in no other form (see [`protect`](crate::platform::protect)),
//!   so the file gives nobody access to a calendar.
//! - `calendar/feed-<number>.ics` is what a subscribed calendar sent last,
//!   as it came, so its events are there before the network is.
//!
//! Writing replaces a file in one step. A file that cannot be understood
//! is set aside by [`DataDir::load`] and reported, never thrown away.

mod list;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::{fs, io};

use self::list::Listed;
use super::date::Timestamp;
use super::ical::{self, Feed};
use super::store::{Store, Subscription};
use super::write;
use super::zone::NamedZones;
use crate::platform::protect::SecretLink;
use crate::storage::{DataDir, Note, StorageError};
use crate::strings::{Lang, Text};

const OWN_FILE: &str = "calendar/own.ics";
const TODOS_FILE: &str = "calendar/todos.ics";
const LIST_FILE: &str = "calendar/calendars.json";

/// The links of the calendars subscribed to, by the number of the
/// calendar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Links(BTreeMap<u32, SecretLink>);

impl Links {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, calendar: u32) -> Option<&SecretLink> {
        self.0.get(&calendar)
    }

    pub fn set(&mut self, calendar: u32, link: SecretLink) {
        self.0.insert(calendar, link);
    }

    pub fn remove(&mut self, calendar: u32) {
        self.0.remove(&calendar);
    }

    pub fn iter(&self) -> impl Iterator<Item = (u32, &SecretLink)> {
        self.0.iter().map(|(calendar, link)| (*calendar, link))
    }
}

/// Something that went wrong while the calendars were loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A file could not be understood. It was set aside and the app goes
    /// on without what was in it.
    Damaged,
    /// A file is there but could not be read.
    Unreadable,
    /// The link of this calendar does not open: it was sealed by another
    /// user or on another PC. The calendar is kept, without a link.
    LinkLost(u32),
}

impl Problem {
    /// A short sentence for the user.
    pub fn sentence(self, lang: Lang) -> &'static str {
        let text = match self {
            Self::Damaged => Text::CalendarFileDamaged,
            Self::Unreadable => Text::CalendarFileUnreadable,
            Self::LinkLost(_) => Text::CalendarLinkLost,
        };
        text.get(lang)
    }
}

/// Why the calendars were not saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// Windows would not seal a link. Nothing was written, so no link ends
    /// up on disk in the open.
    Seal,
    Storage(StorageError),
}

impl SaveError {
    /// A short sentence for the user.
    pub fn sentence(&self, lang: Lang) -> &'static str {
        Text::CalendarSaveFailed.get(lang)
    }
}

/// What was on disk.
#[derive(Debug, Default)]
pub struct Saved {
    /// The user's own events and the calendars subscribed to. Those come
    /// back empty; [`load_feed`] has what they last held.
    pub store: Store,
    pub links: Links,
    pub problems: Vec<Problem>,
}

/// Reads the calendars. Whatever is on disk, this gives a store to work
/// with: without files an empty one.
pub fn load(dir: &DataDir) -> Saved {
    let mut problems = Vec::new();
    let mut note = |note: Option<Note>| match note {
        Some(Note::Damaged { .. }) => problems.push(Problem::Damaged),
        Some(Note::Unreadable(_)) => problems.push(Problem::Unreadable),
        None => {}
    };
    let own = dir.load(OWN_FILE, |bytes| {
        ical::parse(bytes).ok().map(|feed| feed.events)
    });
    note(own.note);
    let todos = dir.load(TODOS_FILE, |bytes| {
        ical::parse(bytes).ok().map(|feed| feed.events)
    });
    note(todos.note);
    let list = dir.load(LIST_FILE, list::read);
    note(list.note);

    let mut links = Links::new();
    let mut subscriptions = Vec::new();
    for Listed {
        id,
        name,
        colour,
        sealed,
    } in list.value.calendars
    {
        match sealed.as_deref().map(SecretLink::open) {
            Some(Ok(link)) => links.set(id, link),
            Some(Err(_)) => problems.push(Problem::LinkLost(id)),
            None => {}
        }
        subscriptions.push(Subscription {
            id,
            name,
            colour,
            events: Arc::default(),
            zones: NamedZones::new(),
        });
    }
    Saved {
        store: Store::from_parts(
            [own.value, todos.value].concat(),
            list.value.serial,
            subscriptions,
        ),
        links,
        problems,
    }
}

/// Writes the user's own events and to-dos. `stamp` is the moment of
/// writing.
pub fn save_own(dir: &DataDir, store: &Store, stamp: Timestamp) -> Result<(), StorageError> {
    let events = store.own_events().iter().cloned();
    let (todos, events): (Vec<_>, Vec<_>) = events.partition(|event| event.task.is_some());
    // The to-dos first: one that was just made out of an event is in
    // both files for a moment rather than in none.
    // Without to-dos there is no file to start, only one to empty.
    if !todos.is_empty() || dir.path(TODOS_FILE)?.exists() {
        let file = write::write(&todos, None, stamp);
        dir.write(TODOS_FILE, file.as_bytes())?;
    }
    let file = write::write(&events, None, stamp);
    dir.write(OWN_FILE, file.as_bytes())
}

/// Writes the list of calendars subscribed to, each link sealed.
pub fn save_list(dir: &DataDir, store: &Store, links: &Links) -> Result<(), SaveError> {
    let mut calendars = Vec::new();
    for calendar in store.subscriptions() {
        let sealed = match links.get(calendar.id) {
            Some(link) => Some(link.seal().map_err(|_| SaveError::Seal)?),
            None => None,
        };
        calendars.push(Listed {
            id: calendar.id,
            name: calendar.name.clone(),
            colour: calendar.colour,
            sealed,
        });
    }
    let text = list::write(store.serial(), &calendars);
    dir.write(LIST_FILE, text.as_bytes())
        .map_err(SaveError::Storage)
}

fn feed_file(calendar: u32) -> String {
    format!("calendar/feed-{calendar}.ics")
}

/// Keeps what a subscribed calendar sent, as it came.
pub fn save_feed(dir: &DataDir, calendar: u32, body: &[u8]) -> Result<(), StorageError> {
    dir.write(&feed_file(calendar), body)
}

/// What a subscribed calendar sent last, if that was kept and still reads
/// as a calendar.
pub fn load_feed(dir: &DataDir, calendar: u32) -> Option<Feed> {
    let body = dir.read(&feed_file(calendar)).ok()??;
    ical::parse(&body).ok()
}

/// Removes what was kept of a calendar, when the user unsubscribes: the
/// next calendar to get this number must not start with these events.
pub fn forget_feed(dir: &DataDir, calendar: u32) -> Result<(), StorageError> {
    let name = feed_file(calendar);
    match fs::remove_file(dir.path(&name)?) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(StorageError::Io {
            name,
            kind: error.kind(),
        }),
        _ => Ok(()),
    }
}
