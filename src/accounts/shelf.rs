//! A calendar of an account as Notch keeps it: every event as the server
//! sent it, and what the user changed that the server does not have yet.
//!
//! The one copy that counts is with the owner of the calendars. A sync gets
//! it to look at and hands back [`Change`]s, which [`Shelf::apply`] puts in.
//! The user may have changed something meanwhile, so every change of theirs
//! has a number: what came of an earlier one does not touch a later one.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use crate::calendar::date::Date;
use crate::calendar::event::Event;
use crate::calendar::ical;
use crate::calendar::store::Draft;
use crate::calendar::zone::NamedZones;

/// The most events of one calendar that are kept.
pub const MAX_ITEMS: usize = 20_000;
/// The most of one calendar that is kept, in bytes. The file it is saved in
/// has to stay readable.
pub const MAX_SHELF_BYTES: usize = 10 * 1024 * 1024;

/// What the user did to an event.
#[derive(Clone, PartialEq, Eq)]
pub enum Act {
    /// It is to be this.
    Put(Arc<str>),
    Delete,
}

/// A change that waits for the server.
#[derive(Clone, PartialEq, Eq)]
pub struct Pending {
    /// Tells this change from a later one of the same event.
    pub edit: u64,
    pub act: Act,
}

/// An event, with its exceptions when it repeats.
#[derive(Clone, PartialEq, Eq)]
pub struct Item {
    pub uid: String,
    /// The version the server has. Empty when there is one whose name is not
    /// known: it is fetched before anything is changed.
    pub etag: String,
    /// What the server has. `None` for an event it was never sent.
    pub data: Option<Arc<str>>,
    pub pending: Option<Pending>,
}

/// Without what is in the event, which is the user's.
impl fmt::Debug for Item {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Item")
            .field("on_server", &self.data.is_some())
            .field("edit", &self.pending.as_ref().map(|pending| pending.edit))
            .finish_non_exhaustive()
    }
}

impl Item {
    /// What the user sees: their change, or else what the server has.
    pub fn shown(&self) -> Option<&Arc<str>> {
        match &self.pending {
            Some(pending) => match &pending.act {
                Act::Put(data) => Some(data),
                Act::Delete => None,
            },
            None => self.data.as_ref(),
        }
    }

    fn size(&self) -> usize {
        let put = match self.pending.as_ref().map(|pending| &pending.act) {
            Some(Act::Put(data)) => data.len(),
            _ => 0,
        };
        put + self.data.as_ref().map_or(0, |data| data.len())
    }
}

/// The state of a calendar on the server that a shelf is up to date with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub ctag: String,
    pub token: String,
    /// The first day whose events were asked for.
    pub from: Option<Date>,
}

/// What came of a sync for one event.
pub enum Change {
    /// The server took the change with this number.
    Kept {
        href: String,
        edit: u64,
        etag: String,
        data: Arc<str>,
    },
    /// The event is not on the server.
    Gone { href: String },
    /// The server did not take the change with this number: there is another
    /// version, or the user may not change it.
    Refused { href: String, edit: u64 },
    /// The server has this version.
    Fresh(Box<Fresh>),
}

pub struct Fresh {
    pub href: String,
    pub etag: String,
    pub data: Arc<str>,
    pub events: Vec<Event>,
    pub zones: NamedZones,
}

/// What [`Shelf::apply`] changes about what the user sees.
#[derive(Default)]
pub struct Shown {
    /// Events with these identifiers are to be replaced by `events`.
    pub uids: BTreeSet<String>,
    pub events: Vec<Event>,
    pub zones: NamedZones,
    /// What the user wrote that the server did not take. Nothing else has it
    /// any more.
    pub rescued: Vec<Event>,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Shelf {
    pub mark: Mark,
    /// The events, by their path on the server.
    pub items: BTreeMap<String, Item>,
    edits: u64,
}

impl fmt::Debug for Shelf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shelf")
            .field("items", &self.items.len())
            .finish_non_exhaustive()
    }
}

impl Shelf {
    pub fn from_parts(mark: Mark, items: BTreeMap<String, Item>) -> Self {
        let edits = items.values().filter_map(|item| item.pending.as_ref());
        let edits = edits.map(|pending| pending.edit).max().unwrap_or(0);
        Self { mark, items, edits }
    }

    /// How much the calendar takes, in bytes.
    pub fn size(&self) -> usize {
        self.items.values().map(Item::size).sum()
    }

    pub fn is_pending(&self) -> bool {
        self.items.values().any(|item| item.pending.is_some())
    }

    /// The path of the event with this identifier.
    pub fn find(&self, uid: &str) -> Option<&str> {
        let mut items = self.items.iter();
        let found = items.find(|(_, item)| item.uid == uid);
        found.map(|(href, _)| href.as_str())
    }

    /// The user made an event or changed one.
    pub fn put(&mut self, href: &str, uid: &str, data: String) {
        self.edits += 1;
        let item = self.items.entry(href.to_owned());
        let item = item.or_insert_with(|| Item {
            uid: uid.to_owned(),
            etag: String::new(),
            data: None,
            pending: None,
        });
        item.pending = Some(Pending {
            edit: self.edits,
            act: Act::Put(data.into()),
        });
    }

    /// The user deleted an event. It goes from the server at the next sync.
    pub fn delete(&mut self, href: &str) {
        self.edits += 1;
        if let Some(item) = self.items.get_mut(href) {
            item.pending = Some(Pending {
                edit: self.edits,
                act: Act::Delete,
            });
        }
    }

    /// Puts an event back as it was before the user deleted it.
    pub fn restore(&mut self, href: &str, before: Item) {
        self.edits += 1;
        let pending = before.pending.map(|pending| Pending {
            edit: self.edits,
            ..pending
        });
        if let Some(item) = self.items.get_mut(href) {
            item.pending = pending;
        }
    }

    /// Everything the user wrote that the server does not have. For when the
    /// calendar leaves Notch.
    pub fn unsent(&self) -> Vec<Event> {
        let pending = self.items.values().filter_map(|item| item.pending.as_ref());
        pending.flat_map(|pending| written(&pending.act)).collect()
    }

    /// Takes in what came of a sync.
    pub fn apply(&mut self, changes: Vec<Change>) -> Shown {
        let mut shown = Shown::default();
        for change in changes {
            match change {
                Change::Kept {
                    href,
                    edit,
                    etag,
                    data,
                } => self.kept(&href, edit, etag, data),
                Change::Gone { href } => {
                    if let Some(item) = self.items.remove(&href) {
                        // Changed here and deleted there.
                        let act = item.pending.iter().map(|pending| &pending.act);
                        shown.rescued.extend(act.flat_map(written));
                        shown.uids.insert(item.uid);
                    }
                }
                Change::Refused { href, edit } => self.refused(&href, edit, &mut shown),
                Change::Fresh(fresh) => self.fresh(*fresh, &mut shown),
            }
        }
        shown
    }

    fn kept(&mut self, href: &str, edit: u64, etag: String, data: Arc<str>) {
        if let Some(item) = self.items.get_mut(href) {
            item.etag = etag;
            item.data = Some(data);
            item.pending.take_if(|pending| pending.edit == edit);
        }
    }

    fn refused(&mut self, href: &str, edit: u64, shown: &mut Shown) {
        let Some(item) = self.items.get_mut(href) else {
            return;
        };
        // A later change was made to the same version, which the server no
        // longer has: it meets the same answer.
        let Some(pending) = item.pending.take_if(|pending| pending.edit >= edit) else {
            return;
        };
        shown.rescued.extend(written(&pending.act));
        shown.uids.insert(item.uid.clone());
        // Whatever the server has, its name is not known any more.
        item.etag.clear();
        match &item.data {
            Some(data) => shown.events.extend(events(data)),
            None => {
                self.items.remove(href);
            }
        }
    }

    fn fresh(&mut self, fresh: Fresh, shown: &mut Shown) {
        let Some(first) = fresh.events.first() else {
            return;
        };
        let uid = first.uid.clone();
        let known = self.items.contains_key(&fresh.href);
        if !known && self.items.len() >= MAX_ITEMS {
            return;
        }
        let item = self.items.entry(fresh.href).or_insert_with(|| Item {
            uid: uid.clone(),
            etag: String::new(),
            data: None,
            pending: None,
        });
        // The name of the version was all that was missing when it is the
        // event that was sent: the next change of the user still holds.
        let same = item.etag.is_empty()
            && item
                .data
                .as_ref()
                .is_some_and(|data| is_same(&events(data), &fresh.events));
        if !same && let Some(pending) = item.pending.take() {
            shown.rescued.extend(written(&pending.act));
        }
        shown
            .uids
            .insert(std::mem::replace(&mut item.uid, uid.clone()));
        shown.uids.insert(uid);
        item.etag = fresh.etag;
        item.data = Some(fresh.data);
        match item.pending {
            Some(_) => {
                let data = item.shown().cloned();
                shown
                    .events
                    .extend(data.iter().flat_map(|data| events(data)));
            }
            None => shown.events.extend(fresh.events),
        }
        shown.zones.extend(fresh.zones);
    }
}

fn written(act: &Act) -> Vec<Event> {
    match act {
        Act::Put(data) => events(data),
        Act::Delete => Vec::new(),
    }
}

/// The events in a file from the server or from here.
pub fn events(data: &str) -> Vec<Event> {
    ical::parse(data.as_bytes()).map_or_else(|_| Vec::new(), |feed| feed.events)
}

/// Whether two versions say the same to the user. A server may write an
/// event in another way than it was sent.
fn is_same(one: &[Event], other: &[Event]) -> bool {
    let drafts = |events: &[Event]| events.iter().map(Draft::of).collect::<Vec<_>>();
    drafts(one) == drafts(other)
}
