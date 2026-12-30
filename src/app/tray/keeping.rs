//! The list of kept files: what the disk says about them, and saving it.

use std::path::{Path, PathBuf};

use super::{Moment, News, TrayApp};
use crate::shelf::model::{Facts, Item, Kept};
use crate::shelf::{disk, store};
use crate::strings::Text;

/// Files and what the disk says about them.
pub(super) type Looked = Vec<(PathBuf, Option<Facts>)>;

impl TrayApp {
    /// Puts files on the list, once the disk said what they are.
    pub(super) fn keep(&self, files: Vec<PathBuf>) {
        let post = self.post.clone();
        self.worker.run(move || post.send(News::Keep(look(files))));
    }

    pub(super) fn kept(&mut self, files: Looked, now: Moment) {
        // The list is there: it is read before anything else is asked.
        let Some(shelf) = &mut self.shelf else {
            return;
        };
        let Kept {
            added,
            known,
            not_found,
            over_limit,
        } = shelf.keep(files, now.unix_ms);
        // What just arrived is what the user goes on with.
        let arrived: Vec<_> = added.iter().chain(&known).copied().collect();
        shelf.select(&arrived);
        let problem = if over_limit > 0 {
            Some(Text::ShelfFull)
        } else if not_found > 0 {
            Some(Text::FileNotFound)
        } else {
            None
        };
        if let Some(problem) = problem {
            self.problem = Some(problem.get(self.lang).to_owned());
        }
        if !added.is_empty() {
            self.save();
        }
    }

    /// Looks whether the kept files are still there.
    pub(super) fn refresh(&self) {
        let Some(shelf) = self.shelf.as_ref().filter(|shelf| !shelf.is_empty()) else {
            return;
        };
        let files = shelf.items().iter().map(|item| item.path.clone()).collect();
        let post = self.post.clone();
        self.worker
            .run(move || post.send(News::Refreshed(look(files))));
    }

    pub(super) fn refreshed(&mut self, files: &Looked) -> bool {
        let Some(shelf) = &mut self.shelf else {
            return false;
        };
        let before: Vec<_> = shelf.items().to_vec();
        // A file that was kept after the look is as it was.
        let changed = shelf.refresh(|path| {
            let known = files.iter().find(|(looked, _)| looked == path);
            known.map_or_else(|| facts_of(&before, path), |(_, facts)| *facts)
        });
        for (item, old) in shelf.items().iter().zip(&before) {
            if item != old {
                self.album.forget(&item.path);
            }
        }
        changed
    }

    pub(super) fn save(&mut self) {
        let Some(shelf) = self.shelf.clone() else {
            return;
        };
        if self.is_unread {
            self.problem = Some(store::save_failed_sentence(self.lang).to_owned());
            return;
        }
        let (data, post) = (self.data.clone(), self.post.clone());
        self.worker.run(move || {
            if store::save(&data, &shelf).is_err() {
                post.send(News::NotSaved);
            }
        });
    }
}

/// Asks the disk about each of `files`. Slow: only on the worker.
fn look(files: Vec<PathBuf>) -> Looked {
    let looked = files.into_iter().map(|file| {
        let facts = disk::look(&file);
        (file, facts)
    });
    looked.collect()
}

/// What was known about the file at `path`.
fn facts_of(items: &[Item], path: &Path) -> Option<Facts> {
    let item = items.iter().find(|item| item.path == path)?;
    (!item.missing).then_some(Facts {
        folder: item.size.is_none(),
        size: item.size,
    })
}
