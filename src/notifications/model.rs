//! The notifications the notch shows: grouped by app, newest first.
//!
//! The host passes in what Windows lists, every time that changes. The
//! model keeps a bounded part of it in memory and nowhere else: nothing is
//! written to disk, and what a notification says cannot be formatted into
//! a log. Windows stays the owner of the notifications; dismissing one
//! here only hides it in the notch.
//!
//! During a focus session new notifications are held: they are kept but
//! not shown, and come back in order when the session hands them back.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::item::{Content, Notification, app_key};
use crate::focus::HeldNotification;
use crate::theme::notifications as limits;

#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod tests;

/// Whether a focus session is holding notifications back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Off,
    On,
}

/// A notification that is new since the last look, or that a focus session
/// has just let go. It names the app only, never what was said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub id: u64,
    pub app_id: String,
    pub app_name: String,
    /// Held back for the focus session. Pass `app_name` and `id` on to
    /// [`crate::focus::Session::hold`] and show nothing yet.
    pub held: bool,
}

#[derive(Clone, Debug)]
struct Entry {
    note: Notification,
    /// The app it is grouped under, see [`app_key`].
    key: String,
    held: bool,
}

impl Entry {
    fn arrival(&self) -> Arrival {
        Arrival {
            id: self.note.id,
            app_id: self.note.app_id.clone(),
            app_name: self.note.app_name.clone(),
            held: self.held,
        }
    }
}

/// One app with its notifications.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group<'a> {
    /// The name to mute or dismiss this app by.
    pub key: &'a str,
    pub app_id: &'a str,
    pub app_name: &'a str,
    pub count: usize,
    pub newest_unix_ms: u64,
    pub lines: Lines<'a>,
}

/// What a group shows below its app and count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lines<'a> {
    /// Hide-content mode: the app and the count are all there is.
    Hidden,
    /// Newest first.
    Shown(Vec<Line<'a>>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line<'a> {
    pub id: u64,
    pub title: &'a Content,
    pub body: &'a Content,
    pub arrived_unix_ms: u64,
}

/// Everything the notifications page knows.
#[derive(Clone, Debug, Default)]
pub struct Center {
    /// Shown and held notifications, newest first.
    entries: Vec<Entry>,
    /// Notifications the user dismissed here that Windows still lists.
    dismissed: VecDeque<u64>,
    muted: BTreeSet<String>,
    hide_content: bool,
    /// The latest arrival time in any earlier list from Windows.
    seen_through_ms: u64,
    /// A first list has been taken in. What it held was there before the
    /// notch looked, so none of it counts as new.
    primed: bool,
}

impl Center {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes in what Windows lists now. Returns what is new since the last
    /// time, oldest first. With `focus` on, those are held.
    pub fn sync(&mut self, current: Vec<Notification>, focus: Focus) -> Vec<Arrival> {
        let listed: BTreeSet<u64> = current.iter().map(|note| note.id).collect();
        self.dismissed.retain(|id| listed.contains(id));
        let newest = current.iter().map(|note| note.arrived_unix_ms).max();

        let mut entries = self.admit(current);
        let mut arrivals = Vec::new();
        for entry in &mut entries {
            let known = self
                .entries
                .iter()
                .find(|known| known.note.id == entry.note.id);
            if let Some(known) = known {
                entry.held = known.held;
            } else if self.primed && entry.note.arrived_unix_ms > self.seen_through_ms {
                entry.held = focus == Focus::On;
                arrivals.push(entry.arrival());
            }
        }
        arrivals.reverse();
        self.entries = entries;
        self.seen_through_ms = self.seen_through_ms.max(newest.unwrap_or(0));
        self.primed = true;
        arrivals
    }

    /// What of a list from Windows is kept: not muted, not dismissed, cut
    /// to size, newest first.
    fn admit(&self, current: Vec<Notification>) -> Vec<Entry> {
        let mut seen = BTreeSet::new();
        let mut entries: Vec<Entry> = current
            .into_iter()
            .filter(|note| !self.dismissed.contains(&note.id) && seen.insert(note.id))
            .map(|note| self.entry(note))
            .filter(|entry| !self.muted.contains(&entry.key))
            .collect();
        entries.sort_by_key(|entry| Reverse((entry.note.arrived_unix_ms, entry.note.id)));
        let mut per_app: BTreeMap<String, usize> = BTreeMap::new();
        entries.retain(|entry| {
            let count = per_app.entry(entry.key.clone()).or_default();
            *count += 1;
            *count <= limits::ITEMS_PER_APP_MAX
        });
        entries.truncate(limits::ITEMS_MAX);
        entries
    }

    fn entry(&self, mut note: Notification) -> Entry {
        note.clip();
        if self.hide_content {
            note.wipe();
        }
        Entry {
            key: app_key(&note.app_id, &note.app_name),
            note,
            held: false,
        }
    }

    /// Lets go of everything that was held, at the end of a focus session.
    /// Returns it in the order to show it: first what the session hands
    /// back, in its order, then anything the session lost count of, oldest
    /// first. What Windows dropped in the meantime is left out.
    pub fn release(&mut self, handed_back: &[HeldNotification]) -> Vec<Arrival> {
        let mut released = Vec::new();
        for held in handed_back {
            let entry = self
                .entries
                .iter_mut()
                .find(|entry| entry.note.id == held.id);
            if let Some(entry) = entry.filter(|entry| entry.held) {
                entry.held = false;
                released.push(entry.arrival());
            }
        }
        for entry in self.entries.iter_mut().rev().filter(|entry| entry.held) {
            entry.held = false;
            released.push(entry.arrival());
        }
        released
    }

    /// The notifications to show, one group per app. The app with the
    /// newest notification comes first.
    pub fn groups(&self) -> Vec<Group<'_>> {
        let mut groups: Vec<Group<'_>> = Vec::new();
        // Entries are newest first, so a group opens with its newest one
        // and the groups come out in the right order by themselves.
        for entry in self.entries.iter().filter(|entry| !entry.held) {
            let position = groups.iter().position(|group| group.key == entry.key);
            let position = position.unwrap_or_else(|| {
                groups.push(self.open_group(entry));
                groups.len() - 1
            });
            if let Some(group) = groups.get_mut(position) {
                group.count += 1;
                if let Lines::Shown(lines) = &mut group.lines {
                    lines.push(Line {
                        id: entry.note.id,
                        title: &entry.note.title,
                        body: &entry.note.body,
                        arrived_unix_ms: entry.note.arrived_unix_ms,
                    });
                }
            }
        }
        groups
    }

    fn open_group<'a>(&self, newest: &'a Entry) -> Group<'a> {
        Group {
            key: &newest.key,
            app_id: &newest.note.app_id,
            app_name: &newest.note.app_name,
            count: 0,
            newest_unix_ms: newest.note.arrived_unix_ms,
            lines: if self.hide_content {
                Lines::Hidden
            } else {
                Lines::Shown(Vec::new())
            },
        }
    }

    /// Which of a list from Windows would be shown, by what is muted and
    /// cleared now. For a look on another thread.
    pub fn shows(&self) -> impl Fn(&Notification) -> bool + Send + 'static {
        let (muted, dismissed) = (self.muted.clone(), self.dismissed.clone());
        move |note| {
            !dismissed.contains(&note.id) && !muted.contains(&app_key(&note.app_id, &note.app_name))
        }
    }

    /// How many notifications are shown.
    pub fn count(&self) -> usize {
        self.entries.iter().filter(|entry| !entry.held).count()
    }

    /// How many are held for the focus session.
    pub fn held_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.held).count()
    }

    /// Hides one notification. Returns whether it was there.
    pub fn dismiss(&mut self, id: u64) -> bool {
        self.dismiss_where(|entry| entry.note.id == id) > 0
    }

    /// Hides every notification shown for one app. Returns how many.
    pub fn dismiss_app(&mut self, app: &str) -> usize {
        let key = app_key(app, "");
        self.dismiss_where(|entry| !entry.held && entry.key == key)
    }

    /// Hides everything that is shown. Returns how many.
    pub fn dismiss_all(&mut self) -> usize {
        self.dismiss_where(|entry| !entry.held)
    }

    fn dismiss_where(&mut self, gone: impl Fn(&Entry) -> bool) -> usize {
        let before = self.entries.len();
        let dismissed = &mut self.dismissed;
        self.entries.retain(|entry| {
            let goes = gone(entry);
            if goes {
                // Windows keeps listing it. Remembering the number keeps
                // it from coming back at the next look.
                dismissed.push_back(entry.note.id);
            }
            !goes
        });
        while self.dismissed.len() > limits::DISMISSED_MAX {
            self.dismissed.pop_front();
        }
        before - self.entries.len()
    }

    /// Mutes or unmutes an app, named by the key of its group. A muted app
    /// is dropped at once and never taken in. Returns whether it is now as
    /// asked; muting fails only when too many apps are muted already.
    pub fn set_muted(&mut self, app: &str, muted: bool) -> bool {
        let key = app_key(app, "");
        if !muted {
            self.muted.remove(&key);
            return true;
        }
        if key.is_empty() || (self.muted.len() >= limits::MUTED_MAX && !self.muted.contains(&key)) {
            return false;
        }
        self.entries.retain(|entry| entry.key != key);
        self.muted.insert(key);
        true
    }

    pub fn is_muted(&self, app: &str) -> bool {
        self.muted.contains(&app_key(app, ""))
    }

    /// The muted apps, for the settings to remember. These are names of
    /// apps, not anything a notification said.
    pub fn muted(&self) -> impl Iterator<Item = &str> {
        self.muted.iter().map(String::as_str)
    }

    /// Turns hide-content mode on or off. While it is on, what a
    /// notification says is not even kept. After turning it off, pass in
    /// the list from Windows again to get the words back.
    pub fn set_hide_content(&mut self, hide: bool) {
        self.hide_content = hide;
        if hide {
            self.entries.iter_mut().for_each(|entry| entry.note.wipe());
        }
    }

    pub const fn hides_content(&self) -> bool {
        self.hide_content
    }
}
