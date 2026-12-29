//! The app launcher: type a few letters, get the app.
//!
//! A [`Catalog`] holds the installed apps as Windows lists them, cleaned
//! once. Searching matches the way the clipboard search does, with the
//! same [`Needle`]: every typed word must be in the name, and case and
//! diacritics do not count.
//!
//! What is found comes in this order:
//!
//! 1. names in which every typed word starts the name or one of its
//!    words, before names in which a word only sits inside another;
//! 2. within each of those, the apps that were started most often lately;
//! 3. then a name that starts with what was typed before one in which it
//!    starts a later word;
//! 4. then by name.
//!
//! With nothing typed that puts the most used apps on top, which is what
//! the launcher shows when it opens.
//!
//! How often an app was started is handed in as plain counts; keeping
//! them is up to the host. Nothing here touches Windows either: the apps
//! are listed by [`crate::platform::apps`], and the one that is clicked
//! is opened by its id with [`crate::platform::app_launch`], which also
//! has the words for when that fails.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::ops::Range;

use crate::clipboard::search::{Needle, Rank};
use crate::notifications::launch::shell_name;
use crate::strings::Text;
use crate::theme::system::{LAUNCHER_NAME_MAX_BYTES, LAUNCHER_RESULTS_MAX};

/// The words in the empty search field.
pub const HINT: Text = Text::LauncherHint;
/// Shown when no app fits what was typed.
pub const NOTHING_FOUND: Text = Text::LauncherNothingFound;
/// Shown when Windows would not list the apps.
pub const LIST_FAILED: Text = Text::LauncherListFailed;

/// An installed app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    /// The name as the Start menu shows it.
    pub name: String,
    /// The app user model id Windows opens it by. Never shown.
    pub id: String,
}

/// One app a search shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit<'a> {
    pub app: &'a App,
    /// The parts of the name to highlight, as byte ranges in rising order
    /// that do not touch.
    pub ranges: Vec<Range<usize>>,
}

/// The installed apps, ordered by name and ready to be searched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    apps: Vec<App>,
}

impl Catalog {
    /// Takes the apps as Windows lists them. Entries that cannot be shown
    /// or opened are left out, and so is an app that is listed twice.
    pub fn new(listed: impl IntoIterator<Item = App>) -> Self {
        let mut seen = HashSet::new();
        let mut apps: Vec<App> = listed
            .into_iter()
            .filter_map(clean)
            .filter(|app| seen.insert(app.id.clone()))
            .collect();
        apps.sort_by_cached_key(|app| (app.name.to_lowercase(), app.name.clone(), app.id.clone()));
        Self { apps }
    }

    pub fn apps(&self) -> &[App] {
        &self.apps
    }

    pub fn len(&self) -> usize {
        self.apps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.apps.is_empty()
    }

    /// The apps that fit what was typed, best first, and never more than
    /// the launcher has room for. `launches` says how often the app with
    /// an id was started lately; 0 for one that never was.
    pub fn search(&self, typed: &str, launches: impl Fn(&str) -> u32) -> Vec<Hit<'_>> {
        let needle = Needle::new(typed);
        let mut scratch = String::new();
        let mut found: Vec<_> = self
            .apps
            .iter()
            .filter_map(|app| {
                let found = needle.find(&app.name, &mut scratch)?;
                let inside = found.rank == Rank::Inside;
                let order = (inside, Reverse(launches(&app.id)), found.rank);
                let ranges = found.ranges;
                Some((order, Hit { app, ranges }))
            })
            .collect();
        // A stable sort: apps that are otherwise equal stay in the order
        // of the catalog, which is by name.
        found.sort_by_key(|(order, _)| *order);
        found.truncate(LAUNCHER_RESULTS_MAX);
        found.into_iter().map(|(_, hit)| hit).collect()
    }
}

/// The app with its name and id trimmed, or `None` for one that cannot
/// be shown on a line or that the opener would refuse.
fn clean(app: App) -> Option<App> {
    let name = app.name.trim();
    let shown = !name.is_empty()
        && name.len() <= LAUNCHER_NAME_MAX_BYTES
        && !name.chars().any(char::is_control);
    let id = app.id.trim();
    (shown && shell_name(id).is_some()).then(|| App {
        name: name.to_owned(),
        id: id.to_owned(),
    })
}

#[cfg(test)]
mod tests;
