//! Which of the files that come into a folder is a finished download.
//!
//! A browser writes under a name of its own and gives the file its real
//! name once it is there. Other programs write under the real name at once;
//! then the file is there when it has something in it, has been left alone
//! for a moment and nobody has it open any more. What was in the folder
//! before is never one, also not when a program that saves it swaps the old
//! file for a new one.
//!
//! Plain logic: the reports, the time and the look at a file come in.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};

use crate::platform::files::Standing;
use crate::platform::folder_watch::{Report, What};
use crate::theme::downloads::{LOOK_AGAIN_MS, PARTIAL, QUIET_MS, WAITING_MAX};

/// A file that may be a finished download soon.
#[derive(Clone, Copy, Debug)]
struct Arrival {
    /// When to look how it stands. `None` until something happens to it.
    look_at_ms: Option<u64>,
    /// How often somebody still had it open.
    held: usize,
    /// Which one came last, to tell which is the newest.
    order: u64,
}

/// The files that are on their way.
#[derive(Debug, Default)]
pub(super) struct Arrivals {
    waiting: BTreeMap<OsString, Arrival>,
    /// The names of files that were there and made way for a new version.
    swapped: Vec<OsString>,
    /// The old name of the rename that is being told.
    from: Option<OsString>,
    count: u64,
}

/// Whether a program uses this name for a file it is not done with.
fn is_partial(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_lowercase();
    PARTIAL.iter().any(|ending| name.ends_with(ending))
}

impl Arrivals {
    /// Takes in what happened in the folder at `now_ms`.
    pub fn hear(&mut self, report: &Report, now_ms: u64) {
        let name = &report.name;
        match report.what {
            What::Added => self.expect(name, now_ms.saturating_add(QUIET_MS)),
            What::Modified => {
                if let Some(arrival) = self.waiting.get_mut(name) {
                    arrival.look_at_ms = Some(now_ms.saturating_add(QUIET_MS));
                    arrival.held = 0;
                }
            }
            What::Removed => {
                self.waiting.remove(name);
            }
            What::RenamedFrom => self.from = Some(name.clone()),
            What::RenamedTo => {
                if let Some(from) = self.from.take() {
                    self.renamed(&from, name, now_ms);
                }
            }
        }
    }

    fn renamed(&mut self, from: &OsStr, to: &OsStr, now_ms: u64) {
        let was_new = self.waiting.remove(from).is_some();
        if is_partial(to) {
            if !was_new && !is_partial(from) {
                self.swapped.truncate(WAITING_MAX - 1);
                self.swapped.insert(0, to_owned(from));
            }
            return;
        }
        if let Some(at) = self.swapped.iter().position(|name| name == to) {
            self.swapped.remove(at);
        } else if is_partial(from) {
            // Complete: that is what the new name says.
            self.expect(to, now_ms);
        } else if was_new {
            self.expect(to, now_ms.saturating_add(QUIET_MS));
        }
    }

    fn expect(&mut self, name: &OsStr, look_at_ms: u64) {
        if is_partial(name) {
            return;
        }
        self.count += 1;
        let arrival = Arrival {
            look_at_ms: Some(look_at_ms),
            held: 0,
            order: self.count,
        };
        self.waiting.insert(to_owned(name), arrival);
        while self.waiting.len() > WAITING_MAX {
            let oldest = self.waiting.iter().min_by_key(|(_, one)| one.order);
            let Some(name) = oldest.map(|(name, _)| name.clone()) else {
                return;
            };
            self.waiting.remove(&name);
        }
    }

    /// When to call [`Arrivals::look`]. `None` while there is nothing to
    /// look at before the next report.
    pub fn next_look(&self) -> Option<u64> {
        self.waiting.values().filter_map(|one| one.look_at_ms).min()
    }

    /// Looks at the files whose moment has come and returns the newest one
    /// that is finished. The others that are finished too are done with.
    pub fn look(
        &mut self,
        now_ms: u64,
        mut standing: impl FnMut(&OsStr) -> Standing,
    ) -> Option<OsString> {
        let mut newest: Option<(u64, OsString)> = None;
        self.waiting.retain(|name, arrival| {
            if arrival.look_at_ms.is_none_or(|at| at > now_ms) {
                return true;
            }
            arrival.look_at_ms = None;
            match standing(name) {
                Standing::Complete => {
                    if newest
                        .as_ref()
                        .is_none_or(|(order, _)| *order < arrival.order)
                    {
                        newest = Some((arrival.order, name.clone()));
                    }
                    false
                }
                Standing::Held => {
                    // Windows says that a file was written, not that it was
                    // closed. After a few looks only another report helps.
                    let wait = LOOK_AGAIN_MS.get(arrival.held);
                    arrival.held += 1;
                    arrival.look_at_ms = wait.map(|wait| now_ms.saturating_add(*wait));
                    true
                }
                Standing::Empty => true,
                Standing::Other => false,
            }
        });
        newest.map(|(_, name)| name)
    }
}

fn to_owned(name: &OsStr) -> OsString {
    name.to_os_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tell(arrivals: &mut Arrivals, what: What, name: &str, now_ms: u64) {
        let name = name.into();
        arrivals.hear(&Report { what, name }, now_ms);
    }

    fn rename(arrivals: &mut Arrivals, from: &str, to: &str, now_ms: u64) {
        tell(arrivals, What::RenamedFrom, from, now_ms);
        tell(arrivals, What::RenamedTo, to, now_ms);
    }

    /// Looks at the moment the arrivals asked for.
    fn look(arrivals: &mut Arrivals, standing: Standing) -> Option<OsString> {
        let at = arrivals.next_look().unwrap();
        arrivals.look(at, |_| standing)
    }

    #[test]
    fn a_partial_name_gives_nothing_until_it_becomes_the_real_one() {
        for partial in PARTIAL {
            let mut arrivals = Arrivals::default();
            let part = format!("Bijlage.PDF{}", partial.to_uppercase());
            tell(&mut arrivals, What::Added, &part, 0);
            tell(&mut arrivals, What::Modified, &part, 10);
            assert_eq!(arrivals.next_look(), None);
            rename(&mut arrivals, &part, "Bijlage.PDF", 20);
            assert_eq!(arrivals.next_look(), Some(20));
            let done = look(&mut arrivals, Standing::Complete);
            assert_eq!(done, Some("Bijlage.PDF".into()));
            assert_eq!(arrivals.next_look(), None);
        }
    }

    #[test]
    fn a_new_file_is_done_when_it_is_left_alone_and_closed() {
        let mut arrivals = Arrivals::default();
        tell(&mut arrivals, What::Added, "a.zip", 0);
        tell(&mut arrivals, What::Modified, "a.zip", QUIET_MS - 1);
        assert_eq!(arrivals.next_look(), Some(2 * QUIET_MS - 1));
        // Still open: a few looks, further and further apart, and then
        // nothing until Windows has something to say.
        for _ in 0..=LOOK_AGAIN_MS.len() {
            assert_eq!(look(&mut arrivals, Standing::Held), None);
        }
        assert_eq!(arrivals.next_look(), None);
        tell(&mut arrivals, What::Modified, "a.zip", 90_000);
        assert_eq!(arrivals.next_look(), Some(90_000 + QUIET_MS));
        assert_eq!(look(&mut arrivals, Standing::Held), None);
        assert_eq!(
            look(&mut arrivals, Standing::Complete),
            Some("a.zip".into())
        );
    }

    #[test]
    fn a_browser_that_claims_the_name_first_gives_one_file_when_it_is_done() {
        let mut arrivals = Arrivals::default();
        tell(&mut arrivals, What::Added, "a.zip", 0);
        tell(&mut arrivals, What::Added, "x7.zip.part", 5);
        assert_eq!(look(&mut arrivals, Standing::Empty), None);
        assert_eq!(arrivals.next_look(), None);
        tell(&mut arrivals, What::Removed, "a.zip", 9_000);
        rename(&mut arrivals, "x7.zip.part", "a.zip", 9_001);
        assert_eq!(
            look(&mut arrivals, Standing::Complete),
            Some("a.zip".into())
        );
    }

    #[test]
    fn what_was_there_before_is_never_a_download() {
        let mut arrivals = Arrivals::default();
        tell(&mut arrivals, What::Modified, "old.docx", 0);
        rename(&mut arrivals, "old.docx", "older.docx", 10);
        assert_eq!(arrivals.next_look(), None);
        // The way Word saves: the old file makes way for a new one.
        tell(&mut arrivals, What::Added, "~wrd0.tmp", 20);
        rename(&mut arrivals, "older.docx", "~wrl1.tmp", 30);
        rename(&mut arrivals, "~wrd0.tmp", "older.docx", 31);
        tell(&mut arrivals, What::Removed, "~wrl1.tmp", 32);
        assert_eq!(arrivals.next_look(), None);
        // Once: after that a download by that name counts again.
        tell(&mut arrivals, What::Removed, "older.docx", 40);
        rename(&mut arrivals, "1.crdownload", "older.docx", 50);
        assert_eq!(arrivals.next_look(), Some(50));
    }

    #[test]
    fn a_file_that_goes_or_is_no_file_is_forgotten() {
        let mut arrivals = Arrivals::default();
        tell(&mut arrivals, What::Added, "a.txt", 0);
        tell(&mut arrivals, What::Removed, "a.txt", 1);
        assert_eq!(arrivals.next_look(), None);
        tell(&mut arrivals, What::Added, "New folder", 2);
        assert_eq!(look(&mut arrivals, Standing::Other), None);
        assert_eq!(arrivals.next_look(), None);
        // A new file keeps its place under another name.
        tell(&mut arrivals, What::Added, "b.txt", 5);
        rename(&mut arrivals, "b.txt", "c.txt", 6);
        assert_eq!(
            look(&mut arrivals, Standing::Complete),
            Some("c.txt".into())
        );
    }

    #[test]
    fn many_at_once_give_the_newest() {
        let mut arrivals = Arrivals::default();
        for number in (0..2 * WAITING_MAX).rev() {
            let name = format!("{number}.jpg");
            rename(&mut arrivals, &format!("{name}.part"), &name, 7);
        }
        assert_eq!(arrivals.waiting.len(), WAITING_MAX);
        assert_eq!(
            look(&mut arrivals, Standing::Complete),
            Some("0.jpg".into())
        );
        assert!(arrivals.waiting.is_empty());
    }
}
