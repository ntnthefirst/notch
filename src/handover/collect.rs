//! Putting the files of one selection back together.
//!
//! Explorer starts one helper for each selected file, one after the other,
//! and a command line may also bring many files at once. Files with the
//! same action that arrive close together are one group. A group is handed
//! on when nothing was added to it for a short while, or when it has been
//! held back for long enough.
//!
//! Pure: the time is handed in, as milliseconds on any clock that only
//! moves forward.

use std::collections::HashSet;
use std::path::PathBuf;

use super::Incoming;
use crate::shelf::targets::Target;
use crate::theme::handover::{FILES_MAX, HOLD_MAX_MS, QUIET_MS};

/// The group these files belong to holds as many as it may. None of them
/// was taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

struct Group {
    action: Target,
    /// In the order they arrived, each file once.
    files: Vec<PathBuf>,
    seen: HashSet<PathBuf>,
    first_ms: u64,
    last_ms: u64,
}

impl Group {
    /// The moment this group stops waiting for more.
    fn due_ms(&self) -> u64 {
        let quiet = self.last_ms.saturating_add(QUIET_MS);
        let held = self.first_ms.saturating_add(HOLD_MAX_MS);
        quiet.min(held)
    }
}

/// The files that have arrived and wait for the rest of their selection.
#[derive(Default)]
pub struct Collector {
    /// At most one group for each action, oldest first.
    groups: Vec<Group>,
}

impl Collector {
    pub const fn new() -> Self {
        Self { groups: Vec::new() }
    }

    /// Adds files that arrived at `now_ms` to the group of their action. A
    /// file the group already holds is not added twice. Either all of
    /// them are taken or, when the group would grow past what is taken in
    /// one go, none.
    pub fn add(&mut self, action: Target, files: Vec<PathBuf>, now_ms: u64) -> Result<(), Full> {
        let at = self.groups.iter().position(|group| group.action == action);
        let held = at.map_or(0, |at| self.groups[at].files.len());
        let mut fresh = Vec::new();
        let mut among = HashSet::new();
        for file in files {
            let known = at.is_some_and(|at| self.groups[at].seen.contains(&file));
            if !known && among.insert(file.clone()) {
                fresh.push(file);
            }
        }
        if held + fresh.len() > FILES_MAX {
            return Err(Full);
        }
        match at {
            Some(at) => {
                let group = &mut self.groups[at];
                group.seen.extend(among);
                group.files.extend(fresh);
                group.last_ms = now_ms;
            }
            // Files that were all turned away start no group.
            None if fresh.is_empty() => {}
            None => self.groups.push(Group {
                action,
                files: fresh,
                seen: among,
                first_ms: now_ms,
                last_ms: now_ms,
            }),
        }
        Ok(())
    }

    /// Takes out every group that has stopped waiting at `now_ms`, the one
    /// that started first in front.
    pub fn due(&mut self, now_ms: u64) -> Vec<Incoming> {
        let (ready, waiting): (Vec<Group>, Vec<Group>) = std::mem::take(&mut self.groups)
            .into_iter()
            .partition(|group| group.due_ms() <= now_ms);
        self.groups = waiting;
        ready
            .into_iter()
            .map(|group| Incoming {
                action: group.action,
                files: group.files,
            })
            .collect()
    }

    /// The moment to ask for [`Collector::due`] again. Nothing while no
    /// files are waiting, so nobody has to keep looking.
    pub fn next_due_ms(&self) -> Option<u64> {
        self.groups.iter().map(Group::due_ms).min()
    }

    /// Whether no files are waiting.
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: u64 = 1_000_000;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names
            .iter()
            .map(|name| PathBuf::from(format!(r"C:\map\{name}")))
            .collect()
    }

    fn numbered(range: std::ops::Range<usize>) -> Vec<PathBuf> {
        range
            .map(|number| PathBuf::from(format!(r"C:\map\{number}.txt")))
            .collect()
    }

    #[test]
    fn nothing_waits_at_first() {
        let mut collector = Collector::new();
        assert!(collector.is_empty());
        assert_eq!(collector.next_due_ms(), None);
        assert!(collector.due(START).is_empty());
    }

    #[test]
    fn one_file_is_handed_on_after_the_quiet_moment() {
        let mut collector = Collector::new();
        collector
            .add(Target::Keep, paths(&["a.txt"]), START)
            .unwrap();

        assert_eq!(collector.next_due_ms(), Some(START + QUIET_MS));
        assert!(collector.due(START + QUIET_MS - 1).is_empty());
        assert_eq!(
            collector.due(START + QUIET_MS),
            [Incoming {
                action: Target::Keep,
                files: paths(&["a.txt"]),
            }]
        );
        assert!(collector.is_empty());
        assert!(collector.due(START + 10 * QUIET_MS).is_empty());
    }

    #[test]
    fn files_that_arrive_close_together_become_one_group_in_their_order() {
        let mut collector = Collector::new();
        let step = QUIET_MS / 2;
        for (number, name) in ["c.txt", "a.txt", "b.txt"].into_iter().enumerate() {
            let now = START + step * number as u64;
            assert!(collector.due(now).is_empty());
            collector.add(Target::Convert, paths(&[name]), now).unwrap();
        }

        let last = START + step * 2;
        assert_eq!(collector.next_due_ms(), Some(last + QUIET_MS));
        assert!(collector.due(last + QUIET_MS - 1).is_empty());
        assert_eq!(
            collector.due(last + QUIET_MS),
            [Incoming {
                action: Target::Convert,
                files: paths(&["c.txt", "a.txt", "b.txt"]),
            }]
        );
    }

    #[test]
    fn a_file_that_comes_after_the_quiet_moment_starts_a_new_group() {
        let mut collector = Collector::new();
        collector
            .add(Target::Keep, paths(&["a.txt"]), START)
            .unwrap();
        let later = START + QUIET_MS + 1;
        collector
            .add(Target::Keep, paths(&["b.txt"]), later)
            .unwrap();

        // Nobody asked in between, so the two still left as one.
        assert_eq!(collector.due(later + QUIET_MS).len(), 1);

        collector
            .add(Target::Keep, paths(&["a.txt"]), START)
            .unwrap();
        assert_eq!(collector.due(later).len(), 1);
        collector
            .add(Target::Keep, paths(&["b.txt"]), later)
            .unwrap();
        assert_eq!(collector.due(later + QUIET_MS)[0].files, paths(&["b.txt"]));
    }

    #[test]
    fn each_action_has_a_group_of_its_own() {
        let mut collector = Collector::new();
        collector
            .add(Target::Phone, paths(&["a.txt"]), START)
            .unwrap();
        collector
            .add(Target::Keep, paths(&["a.txt"]), START + 10)
            .unwrap();
        collector
            .add(Target::Phone, paths(&["b.txt"]), START + 20)
            .unwrap();

        assert_eq!(collector.next_due_ms(), Some(START + 10 + QUIET_MS));
        let first = collector.due(START + 10 + QUIET_MS);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].action, Target::Keep);

        // The one that started first is in front when both are ready.
        collector
            .add(Target::Keep, paths(&["c.txt"]), START + 30)
            .unwrap();
        let both = collector.due(START + 30 + QUIET_MS);
        assert_eq!(
            both,
            [
                Incoming {
                    action: Target::Phone,
                    files: paths(&["a.txt", "b.txt"]),
                },
                Incoming {
                    action: Target::Keep,
                    files: paths(&["c.txt"]),
                },
            ]
        );
    }

    #[test]
    fn the_same_file_twice_is_one_file() {
        let mut collector = Collector::new();
        let twice = paths(&["a.txt", "b.txt", "a.txt"]);
        collector.add(Target::Keep, twice, START).unwrap();
        collector
            .add(Target::Keep, paths(&["b.txt", "c.txt"]), START + 1)
            .unwrap();
        // The same file for another action is another matter.
        collector
            .add(Target::Convert, paths(&["a.txt"]), START + 1)
            .unwrap();

        let due = collector.due(START + 1 + QUIET_MS);
        assert_eq!(due[0].files, paths(&["a.txt", "b.txt", "c.txt"]));
        assert_eq!(due[1].files, paths(&["a.txt"]));
    }

    #[test]
    fn files_that_keep_coming_do_not_hold_a_group_back_for_ever() {
        let mut collector = Collector::new();
        let step = QUIET_MS - 1;
        let mut now = START;
        let mut sent = 0;
        while now < START + HOLD_MAX_MS {
            collector
                .add(Target::Keep, numbered(sent..sent + 1), now)
                .unwrap();
            sent += 1;
            assert!(collector.due(now).is_empty());
            now += step;
        }

        assert_eq!(collector.next_due_ms(), Some(START + HOLD_MAX_MS));
        let due = collector.due(START + HOLD_MAX_MS);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].files, numbered(0..sent));
    }

    #[test]
    fn a_group_takes_no_more_than_is_taken_in_one_go() {
        let mut collector = Collector::new();
        collector
            .add(Target::Keep, numbered(0..FILES_MAX - 1), START)
            .unwrap();

        // Two more would be one too many: neither is taken.
        let two = numbered(FILES_MAX - 1..FILES_MAX + 1);
        assert_eq!(collector.add(Target::Keep, two, START + 1), Err(Full));
        // A file it already has still fits, and so does one more.
        collector
            .add(Target::Keep, numbered(0..1), START + 1)
            .unwrap();
        let one = numbered(FILES_MAX - 1..FILES_MAX);
        collector.add(Target::Keep, one, START + 1).unwrap();
        // Another action has room of its own.
        collector
            .add(Target::Convert, numbered(0..1), START + 1)
            .unwrap();

        let due = collector.due(START + 1 + QUIET_MS);
        assert_eq!(due[0].files, numbered(0..FILES_MAX));
        assert_eq!(due[1].files.len(), 1);
    }

    #[test]
    fn too_many_files_at_once_start_no_group() {
        let mut collector = Collector::new();
        let many = numbered(0..FILES_MAX + 1);
        assert_eq!(collector.add(Target::Keep, many, START), Err(Full));
        assert!(collector.is_empty());

        collector.add(Target::Keep, Vec::new(), START).unwrap();
        assert!(collector.is_empty());
    }

    #[test]
    fn a_time_at_the_end_of_the_clock_does_not_wrap_round() {
        let mut collector = Collector::new();
        collector
            .add(Target::Keep, paths(&["a.txt"]), u64::MAX - 1)
            .unwrap();
        assert_eq!(collector.next_due_ms(), Some(u64::MAX));
        assert!(collector.due(u64::MAX - 1).is_empty());
        assert_eq!(collector.due(u64::MAX).len(), 1);
    }
}
