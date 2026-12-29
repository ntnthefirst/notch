//! When a changed note is written.
//!
//! Writing on every key would make typing wait for the disk, and writing
//! only when the page closes would lose a whole session in a crash. So a
//! note is written once the typing has paused for a moment, and in any
//! case before its oldest change has waited too long.
//!
//! This is a rule and nothing more. The time comes in from the caller, so
//! no timer runs here and the rule can be tested on a made-up clock.

use crate::notes::model::{Note, Notes, Unsaved};
use crate::theme::notes::{AUTOSAVE_MAX_WAIT_MS, AUTOSAVE_QUIET_MS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Autosave {
    /// How long the typing must have paused.
    pub quiet_ms: u64,
    /// How long a change waits at most while the typing goes on.
    pub max_wait_ms: u64,
}

impl Default for Autosave {
    fn default() -> Self {
        Self {
            quiet_ms: AUTOSAVE_QUIET_MS,
            max_wait_ms: AUTOSAVE_MAX_WAIT_MS,
        }
    }
}

impl Autosave {
    /// How long these changes may still wait at `now_ms`. Zero means that
    /// it is time to write.
    pub fn wait_ms(&self, unsaved: Unsaved, now_ms: u64) -> u64 {
        // After the clock was set back the waiting times mean nothing.
        // Writing at once is the safe side.
        if now_ms < unsaved.latest_ms {
            return 0;
        }
        let quiet = unsaved.latest_ms.saturating_add(self.quiet_ms);
        let longest = unsaved.since_ms.saturating_add(self.max_wait_ms);
        quiet.min(longest).saturating_sub(now_ms)
    }

    pub fn is_due(&self, unsaved: Unsaved, now_ms: u64) -> bool {
        self.wait_ms(unsaved, now_ms) == 0
    }

    /// How long until the first note has to be written: what to set the
    /// one timer to. Nothing when every note is on disk, so that no timer
    /// runs while nobody types.
    pub fn next_ms(&self, notes: &Notes, now_ms: u64) -> Option<u64> {
        notes
            .iter()
            .filter_map(Note::unsaved)
            .map(|unsaved| self.wait_ms(unsaved, now_ms))
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULE: Autosave = Autosave {
        quiet_ms: 800,
        max_wait_ms: 5_000,
    };
    const T0: u64 = 1_800_000_000_000;

    fn changed(since: u64, latest: u64) -> Unsaved {
        Unsaved {
            since_ms: T0 + since,
            latest_ms: T0 + latest,
        }
    }

    #[test]
    fn a_change_is_written_once_the_typing_has_paused() {
        let one_key = changed(0, 0);
        assert_eq!(RULE.wait_ms(one_key, T0), 800);
        assert_eq!(RULE.wait_ms(one_key, T0 + 300), 500);
        assert_eq!(RULE.wait_ms(one_key, T0 + 799), 1);
        assert!(!RULE.is_due(one_key, T0 + 799));
        assert!(RULE.is_due(one_key, T0 + 800));
        assert_eq!(RULE.wait_ms(one_key, T0 + 60_000), 0);
    }

    #[test]
    fn every_key_starts_the_pause_anew() {
        assert_eq!(RULE.wait_ms(changed(0, 700), T0 + 800), 700);
        assert_eq!(RULE.wait_ms(changed(0, 1_400), T0 + 1_500), 700);
        assert!(RULE.is_due(changed(0, 1_400), T0 + 2_200));
    }

    #[test]
    fn typing_without_a_pause_is_still_written_in_time() {
        // A key every 100 ms: the pause never comes.
        let mut written_at = None;
        for now in (0..20_000).step_by(100) {
            if RULE.is_due(changed(0, now), T0 + now) {
                written_at = Some(now);
                break;
            }
        }
        assert_eq!(written_at, Some(5_000));
        assert_eq!(RULE.wait_ms(changed(0, 4_900), T0 + 4_900), 100);
    }

    #[test]
    fn a_clock_that_was_set_back_writes_at_once() {
        assert_eq!(RULE.wait_ms(changed(500, 900), T0), 0);
        assert_eq!(RULE.wait_ms(changed(0, 900), T0 + 899), 0);
        // And times at the very end of the clock do not overflow.
        let late = Unsaved {
            since_ms: u64::MAX - 1,
            latest_ms: u64::MAX,
        };
        assert_eq!(RULE.wait_ms(late, u64::MAX), 0);
        assert_eq!(RULE.wait_ms(late, 0), 0);
    }

    #[test]
    fn the_defaults_come_from_the_theme() {
        let rule = Autosave::default();
        assert_eq!(rule.quiet_ms, AUTOSAVE_QUIET_MS);
        assert_eq!(rule.max_wait_ms, AUTOSAVE_MAX_WAIT_MS);
        assert!(rule.quiet_ms < rule.max_wait_ms);
    }

    #[test]
    fn one_timer_serves_all_notes() {
        let mut notes = Notes::default();
        assert_eq!(RULE.next_ms(&notes, T0), None);
        // A new, empty note has nothing to write.
        let empty = notes.create(T0);
        assert_eq!(RULE.next_ms(&notes, T0), None);
        if let Some(note) = notes.get_mut(empty) {
            note.type_text(T0 + 100, "x");
        }
        assert_eq!(RULE.next_ms(&notes, T0 + 200), Some(700));

        notes.create_from_text(T0 + 500, "twee");
        assert_eq!(RULE.next_ms(&notes, T0 + 500), Some(400));
        assert_eq!(RULE.next_ms(&notes, T0 + 900), Some(0));
        assert_eq!(RULE.next_ms(&notes, T0 + 9_000), Some(0));
    }
}
