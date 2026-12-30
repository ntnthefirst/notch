//! When to look at the notifications again.
//!
//! Windows can report every change, but for an app without a package it
//! may refuse to, or agree and then stay silent. So its reports are only
//! relied on once one has been seen to arrive. Until then, and whenever
//! changes turn up that it did not report, the notifications are simply
//! asked for: at a calm pace while they are on screen, and slowly while
//! the panel is out of sight. Nothing is asked at all while the user has
//! notifications switched off or has not allowed reading them.
//!
//! Nothing here knows what time it is. The pace is a number of
//! milliseconds, and the moment of the last look and the present one are
//! handed in.

use crate::strings::{Lang, Text};
use crate::theme::notifications as tuning;

/// What the user decided about letting the notch read notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// The question was never put.
    NotAsked,
    Allowed,
    Denied,
}

impl Access {
    /// Why notifications cannot be read with this answer. `None` when
    /// they can.
    pub const fn problem(self) -> Option<ListenError> {
        match self {
            Self::NotAsked => Some(ListenError::NotAsked),
            Self::Allowed => None,
            Self::Denied => Some(ListenError::Denied),
        }
    }
}

/// How closely the notifications have to be followed. The host says so:
/// it knows what the user switched on and what is on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Demand {
    /// The user has notifications switched off. Nothing is read.
    #[default]
    Off,
    /// Switched on, with the panel out of sight.
    Hidden,
    /// The panel is open or a call is shown: what is on screen has to be
    /// right.
    Shown,
}

/// Why notifications could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListenError {
    /// Windows does not offer notifications to this app, or a call to it
    /// failed. Holds the code Windows gave.
    Unavailable(i32),
    /// The user was never asked for permission.
    NotAsked,
    /// The user said no, here or in the settings of Windows.
    Denied,
}

impl ListenError {
    /// A short sentence for the user.
    pub fn sentence(&self, lang: Lang) -> String {
        match self {
            Self::Unavailable(code) => {
                format!(
                    "{} ({code:#010x})",
                    Text::NotificationsUnavailable.get(lang)
                )
            }
            Self::NotAsked => Text::NotificationsNotAsked.get(lang).to_owned(),
            Self::Denied => Text::NotificationsDenied.get(lang).to_owned(),
        }
    }
}

/// Keeps track of whether the change reports of Windows can be relied on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watch {
    /// Windows agreed to report changes.
    subscribed: bool,
    /// A report has been seen to arrive.
    proven: bool,
    /// Changes in a row that were found by looking, without a report.
    misses: u8,
    /// A report came in since the last look.
    reported: bool,
}

impl Watch {
    pub const fn new(subscribed: bool) -> Self {
        Self {
            subscribed,
            proven: false,
            misses: 0,
            reported: false,
        }
    }

    /// Windows reported a change.
    pub const fn on_event(&mut self) {
        self.reported = true;
    }

    /// A look at the notifications is done. `changed` says whether they
    /// differ from the look before.
    pub const fn on_look(&mut self, changed: bool) {
        if self.reported {
            self.proven = true;
            self.misses = 0;
        } else if changed {
            self.misses = self.misses.saturating_add(1);
        }
        self.reported = false;
    }

    /// Whether the reports are relied on. One missed change is forgiven:
    /// a look can come just before the report of the same change.
    pub const fn trusts_reports(&self) -> bool {
        self.subscribed && self.proven && self.misses < tuning::EVENT_MISSES_MAX
    }

    /// How long after one look the next one comes when nothing is
    /// reported. `None` means not at all: there is nothing to read without
    /// access, and nothing is read while notifications are switched off.
    pub const fn next_look_in_ms(&self, access: Access, demand: Demand) -> Option<u64> {
        match (access, demand) {
            (Access::NotAsked | Access::Denied, _) | (Access::Allowed, Demand::Off) => None,
            (Access::Allowed, _) if self.trusts_reports() => Some(tuning::SAFETY_POLL_MS),
            (Access::Allowed, Demand::Shown) => Some(tuning::POLL_MS),
            (Access::Allowed, Demand::Hidden) => Some(tuning::POLL_HIDDEN_MS),
        }
    }
}

/// How long from `now_ms` until a look is due that comes every `every_ms`,
/// when the last one was at `looked_at_ms`. Zero means now, which it also
/// is when there was no look yet. A clock that went backwards waits one
/// whole turn at most.
pub const fn due_in_ms(every_ms: u64, looked_at_ms: Option<u64>, now_ms: u64) -> u64 {
    match looked_at_ms {
        None => 0,
        Some(at) => every_ms.saturating_sub(now_ms.saturating_sub(at)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALM: Option<u64> = Some(tuning::POLL_MS);
    const SLOW: Option<u64> = Some(tuning::POLL_HIDDEN_MS);
    const RARE: Option<u64> = Some(tuning::SAFETY_POLL_MS);

    impl Watch {
        /// The pace with access and the notifications on screen, which is
        /// what most of these tests are about.
        fn pace(&self) -> Option<u64> {
            self.next_look_in_ms(Access::Allowed, Demand::Shown)
        }
    }

    #[test]
    fn nothing_is_asked_without_access() {
        for subscribed in [false, true] {
            let watch = Watch::new(subscribed);
            for demand in [Demand::Off, Demand::Hidden, Demand::Shown] {
                assert_eq!(watch.next_look_in_ms(Access::NotAsked, demand), None);
                assert_eq!(watch.next_look_in_ms(Access::Denied, demand), None);
            }
            assert_eq!(watch.pace(), CALM);
        }
    }

    #[test]
    fn nothing_is_asked_while_notifications_are_switched_off() {
        let mut trusted = Watch::new(true);
        trusted.on_event();
        trusted.on_look(true);
        for watch in [Watch::new(false), Watch::new(true), trusted] {
            assert_eq!(watch.next_look_in_ms(Access::Allowed, Demand::Off), None);
        }
        // Off is what holds until the host says otherwise.
        assert_eq!(Demand::default(), Demand::Off);
    }

    #[test]
    fn out_of_sight_the_pace_is_slow() {
        let mut watch = Watch::new(true);
        assert_eq!(watch.next_look_in_ms(Access::Allowed, Demand::Hidden), SLOW);
        assert_eq!(watch.pace(), CALM);

        // Reports that work make the looks rare, on screen or not.
        watch.on_event();
        watch.on_look(true);
        assert_eq!(watch.next_look_in_ms(Access::Allowed, Demand::Hidden), RARE);
        assert_eq!(watch.pace(), RARE);
    }

    #[test]
    fn a_look_is_due_when_its_time_has_passed() {
        // The first look does not wait.
        assert_eq!(due_in_ms(3_000, None, 0), 0);
        assert_eq!(due_in_ms(3_000, None, 99_000), 0);

        assert_eq!(due_in_ms(3_000, Some(10_000), 10_000), 3_000);
        assert_eq!(due_in_ms(3_000, Some(10_000), 11_200), 1_800);
        assert_eq!(due_in_ms(3_000, Some(10_000), 12_999), 1);
        assert_eq!(due_in_ms(3_000, Some(10_000), 13_000), 0);
        assert_eq!(due_in_ms(3_000, Some(10_000), 60_000), 0);
    }

    #[test]
    fn a_pace_that_changes_counts_from_the_last_look() {
        // Twelve seconds after a look with the panel out of sight, three
        // more are left. When the panel opens then, the look is overdue.
        let looked_at = Some(100_000);
        let now = 112_000;
        assert_eq!(due_in_ms(tuning::POLL_HIDDEN_MS, looked_at, now), 3_000);
        assert_eq!(due_in_ms(tuning::POLL_MS, looked_at, now), 0);
        // And one second after a look with the panel open, closing it
        // leaves the rest of the slow turn.
        assert_eq!(due_in_ms(tuning::POLL_MS, looked_at, 101_000), 2_000);
        assert_eq!(
            due_in_ms(tuning::POLL_HIDDEN_MS, looked_at, 101_000),
            14_000
        );
    }

    #[test]
    fn a_clock_that_goes_backwards_waits_one_turn_at_most() {
        assert_eq!(due_in_ms(3_000, Some(10_000), 4_000), 3_000);
        assert_eq!(due_in_ms(u64::MAX, Some(0), u64::MAX), 0);
    }

    #[test]
    fn without_reports_the_pace_stays_calm() {
        let mut watch = Watch::new(false);
        // Even a report from nowhere changes nothing.
        watch.on_event();
        watch.on_look(true);
        assert!(!watch.trusts_reports());
        assert_eq!(watch.pace(), CALM);
    }

    #[test]
    fn reports_are_relied_on_once_one_has_arrived() {
        let mut watch = Watch::new(true);
        watch.on_look(false);
        assert_eq!(watch.pace(), CALM);
        watch.on_event();
        watch.on_look(true);
        assert!(watch.trusts_reports());
        assert_eq!(watch.pace(), RARE);
        // Quiet looks keep it that way.
        watch.on_look(false);
        assert_eq!(watch.pace(), RARE);
    }

    #[test]
    fn a_subscription_that_stays_silent_is_never_relied_on() {
        let mut watch = Watch::new(true);
        for _ in 0..10 {
            watch.on_look(true);
            assert_eq!(watch.pace(), CALM);
        }
    }

    #[test]
    fn reports_that_go_quiet_lose_their_trust_and_can_win_it_back() {
        let mut watch = Watch::new(true);
        watch.on_event();
        watch.on_look(true);

        // One change without a report is forgiven.
        watch.on_look(true);
        assert_eq!(watch.pace(), RARE);
        watch.on_look(true);
        assert!(!watch.trusts_reports());
        assert_eq!(watch.pace(), CALM);

        watch.on_event();
        watch.on_look(true);
        assert_eq!(watch.pace(), RARE);
    }

    #[test]
    fn a_report_between_two_misses_clears_the_count() {
        let mut watch = Watch::new(true);
        watch.on_event();
        watch.on_look(true);
        watch.on_look(true);
        watch.on_event();
        watch.on_look(false);
        watch.on_look(true);
        assert!(watch.trusts_reports());
    }

    #[test]
    fn every_problem_has_a_sentence_in_both_languages() {
        assert_eq!(Access::Allowed.problem(), None);
        assert_eq!(Access::NotAsked.problem(), Some(ListenError::NotAsked));
        assert_eq!(Access::Denied.problem(), Some(ListenError::Denied));
        for lang in Lang::ALL {
            let unavailable = ListenError::Unavailable(-2_147_023_728).sentence(lang);
            assert!(unavailable.ends_with("(0x80070490)"), "{unavailable}");
            assert!(!ListenError::NotAsked.sentence(lang).is_empty());
            assert_ne!(
                ListenError::NotAsked.sentence(lang),
                ListenError::Denied.sentence(lang)
            );
        }
    }
}
