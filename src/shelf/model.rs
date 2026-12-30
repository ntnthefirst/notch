//! What is on the shelf and in which order.
//!
//! The shelf remembers where files are and nothing else. No function in
//! here opens, moves, changes or deletes a file: taking something off the
//! shelf forgets its path, and the file stays where it is. What the disk
//! says about a path is handed in by the caller, so everything here runs
//! without a disk.

use std::path::{Path, PathBuf};

use super::kind::Kind;
use super::select::{Mods, Move, Selection};
use crate::theme::shelf::MAX_ITEMS;

#[cfg(test)]
mod tests;

/// Names one file on the shelf for as long as the app runs. An id is
/// never given out twice, so a stale one simply finds nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(u64);

impl ItemId {
    /// The id as a number, to name what stands for the file on screen.
    pub const fn number(self) -> u64 {
        self.0
    }
}

/// What the disk says about a path that exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    pub folder: bool,
    /// Size in bytes. Folders have none.
    pub size: Option<u64>,
}

/// One kept file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: ItemId,
    pub path: PathBuf,
    /// The file name, for showing.
    pub name: String,
    pub kind: Kind,
    /// Size in bytes when it was last looked at. Folders have none.
    pub size: Option<u64>,
    /// When it was put on the shelf, in milliseconds since the Unix epoch.
    pub added_ms: u64,
    /// The file was not there when it was last looked for. It stays on
    /// the shelf, marked, until the user takes it off: it may be on a
    /// drive that is unplugged for now.
    pub missing: bool,
}

/// What putting files on the shelf did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// The new files, in the order they now stand on the shelf.
    pub added: Vec<ItemId>,
    /// Files that were on the shelf already. They stay where they were.
    pub known: Vec<ItemId>,
    /// Paths that are not there, or are not whole paths.
    pub not_found: usize,
    /// Files that no longer fitted.
    pub over_limit: usize,
}

/// What a drag away from the shelf carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DragSet {
    /// The file under the pointer: the one whose picture leads the drag.
    pub lead: ItemId,
    pub ids: Vec<ItemId>,
    /// The same files as paths, in shelf order.
    pub paths: Vec<PathBuf>,
}

/// The shelf: the kept files, newest first unless moved, and the selection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shelf {
    items: Vec<Item>,
    selection: Selection,
    issued: u64,
}

impl Shelf {
    /// A shelf with the files of an earlier run, in their saved order.
    /// `look` tells what is at a path now; files that are gone come back
    /// marked as missing.
    pub fn restore(
        saved: impl IntoIterator<Item = (PathBuf, u64)>,
        mut look: impl FnMut(&Path) -> Option<Facts>,
    ) -> Self {
        let mut shelf = Self::default();
        for (path, added_ms) in saved {
            if shelf.items.len() == MAX_ITEMS {
                break;
            }
            if !path.is_absolute() || shelf.find(&path).is_some() {
                continue;
            }
            let facts = look(&path);
            let item = shelf.new_item(path, facts, added_ms);
            shelf.items.push(item);
        }
        shelf
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, id: ItemId) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    /// Puts files on the shelf, in front of what is there, in the order
    /// given. `None` for the facts means there is nothing at that path.
    pub fn keep(
        &mut self,
        files: impl IntoIterator<Item = (PathBuf, Option<Facts>)>,
        now_ms: u64,
    ) -> Kept {
        let mut kept = Kept::default();
        let mut fresh = Vec::new();
        for (path, facts) in files {
            let known = self.find(&path).or_else(|| {
                let twice = fresh
                    .iter()
                    .find(|item: &&Item| same_path(&item.path, &path));
                twice.map(|item| item.id)
            });
            if let Some(id) = known {
                if !kept.known.contains(&id) && !kept.added.contains(&id) {
                    kept.known.push(id);
                }
            } else if facts.is_none() || !path.is_absolute() {
                kept.not_found += 1;
            } else if self.items.len() + fresh.len() >= MAX_ITEMS {
                kept.over_limit += 1;
            } else {
                let item = self.new_item(path, facts, now_ms);
                kept.added.push(item.id);
                fresh.push(item);
            }
        }
        self.items.splice(0..0, fresh);
        kept
    }

    /// Takes files off the shelf and hands them back. The files
    /// themselves are not touched.
    pub fn remove(&mut self, ids: &[ItemId]) -> Vec<Item> {
        let before = self.order();
        let (gone, stay) = std::mem::take(&mut self.items)
            .into_iter()
            .partition(|item| ids.contains(&item.id));
        self.items = stay;
        self.selection.retain(&before, &self.order());
        gone
    }

    /// Takes the selected files off the shelf.
    pub fn remove_selected(&mut self) -> Vec<Item> {
        let ids: Vec<ItemId> = self.selected().map(|item| item.id).collect();
        self.remove(&ids)
    }

    /// Takes off every file that is marked as missing.
    pub fn remove_missing(&mut self) -> Vec<Item> {
        let ids: Vec<ItemId> = self
            .items
            .iter()
            .filter(|item| item.missing)
            .map(|item| item.id)
            .collect();
        self.remove(&ids)
    }

    /// Empties the shelf.
    pub fn clear(&mut self) -> Vec<Item> {
        self.selection = Selection::default();
        std::mem::take(&mut self.items)
    }

    /// Moves a file to the place `index`, counted in the order without
    /// it. Returns whether anything moved.
    pub fn move_to(&mut self, id: ItemId, index: usize) -> bool {
        let Some(from) = self.items.iter().position(|item| item.id == id) else {
            return false;
        };
        let to = index.min(self.items.len() - 1);
        if from == to {
            return false;
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);
        true
    }

    /// Looks at every path again. Files that are gone are marked as
    /// missing, files that are back lose the mark, and sizes follow the
    /// disk. Returns whether anything changed.
    pub fn refresh(&mut self, mut look: impl FnMut(&Path) -> Option<Facts>) -> bool {
        let mut changed = false;
        for item in &mut self.items {
            let before = (item.missing, item.size, item.kind);
            match look(&item.path) {
                Some(facts) => {
                    item.missing = false;
                    item.size = facts.size;
                    item.kind = Kind::of(&item.name, facts.folder);
                }
                None => item.missing = true,
            }
            changed |= before != (item.missing, item.size, item.kind);
        }
        changed
    }

    pub fn is_selected(&self, id: ItemId) -> bool {
        self.selection.contains(id)
    }

    /// The selected files in shelf order.
    pub fn selected(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|item| self.is_selected(item.id))
    }

    pub fn selected_count(&self) -> usize {
        self.selection.len()
    }

    /// The file the keyboard is on: the one Space previews.
    pub fn focused(&self) -> Option<&Item> {
        self.selection.focus().and_then(|id| self.get(id))
    }

    /// The pointer went down on a file.
    pub fn press(&mut self, id: ItemId, mods: Mods) {
        self.selection.press(&self.order(), id, mods);
    }

    /// The button came up without a drag: the press was a click.
    pub fn release(&mut self) {
        self.selection.release();
    }

    /// A press and its release in one.
    pub fn click(&mut self, id: ItemId, mods: Mods) {
        self.press(id, mods);
        self.release();
    }

    /// The pointer went down on the shelf, beside the files.
    pub fn press_beside(&mut self, mods: Mods) {
        self.selection.press_beside(mods);
    }

    pub fn select_all(&mut self) {
        self.selection.select_all(&self.order());
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    /// Selects exactly these files.
    pub fn select(&mut self, ids: &[ItemId]) {
        self.selection.set(&self.order(), ids);
    }

    /// Moves the focus with the keyboard.
    pub fn step(&mut self, to: Move, mods: Mods) {
        self.selection.step(&self.order(), to, mods);
    }

    /// Adds the focused file to the selection or takes it out.
    pub fn toggle_focused(&mut self) {
        self.selection.toggle_focused();
    }

    /// A press on the file `id` turned into a drag. A selected file takes
    /// the whole selection along; any other file goes alone. Missing
    /// files stay behind, and a drag with nothing in it does not start.
    pub fn drag(&mut self, id: ItemId) -> Option<DragSet> {
        self.selection.drag_started();
        self.along(id)
    }

    /// What would go along with a drag that starts on the file `id`.
    pub fn along(&self, id: ItemId) -> Option<DragSet> {
        if self.get(id)?.missing {
            return None;
        }
        if self.is_selected(id) {
            self.drag_set(id, |item| self.is_selected(item.id))
        } else {
            self.drag_set(id, |item| item.id == id)
        }
    }

    /// A drag of everything on the shelf that is still there.
    pub fn drag_all(&mut self) -> Option<DragSet> {
        self.selection.drag_started();
        self.all_along()
    }

    /// What would go along with a drag of everything.
    pub fn all_along(&self) -> Option<DragSet> {
        let lead = self.items.iter().find(|item| !item.missing)?.id;
        self.drag_set(lead, |_| true)
    }

    fn drag_set(&self, lead: ItemId, wanted: impl Fn(&Item) -> bool) -> Option<DragSet> {
        let carried = || {
            self.items
                .iter()
                .filter(|item| !item.missing && wanted(item))
        };
        let set = DragSet {
            lead,
            ids: carried().map(|item| item.id).collect(),
            paths: carried().map(|item| item.path.clone()).collect(),
        };
        (!set.ids.is_empty()).then_some(set)
    }

    fn order(&self) -> Vec<ItemId> {
        self.items.iter().map(|item| item.id).collect()
    }

    fn find(&self, path: &Path) -> Option<ItemId> {
        let found = self.items.iter().find(|item| same_path(&item.path, path));
        found.map(|item| item.id)
    }

    fn new_item(&mut self, path: PathBuf, facts: Option<Facts>, added_ms: u64) -> Item {
        self.issued += 1;
        let name = display_name(&path);
        Item {
            id: ItemId(self.issued),
            kind: Kind::of(&name, facts.is_some_and(|facts| facts.folder)),
            size: facts.and_then(|facts| facts.size),
            missing: facts.is_none(),
            name,
            path,
            added_ms,
        }
    }
}

/// The last part of a path. A drive or a share has none and shows whole.
fn display_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Whether two paths name the same file as far as spelling can tell.
/// Windows ignores case in file names.
fn same_path(a: &Path, b: &Path) -> bool {
    let (a, b) = (a.as_os_str(), b.as_os_str());
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    // Beyond ASCII only text can be compared. A name that is not valid
    // Unicode equals nothing but itself, which was checked above.
    match (a.to_str(), b.to_str()) {
        (Some(a), Some(b)) => a.to_lowercase() == b.to_lowercase(),
        _ => false,
    }
}
