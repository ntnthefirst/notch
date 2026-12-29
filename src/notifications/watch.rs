//! When to look at the notifications again.
//!
//! Windows can report every change, but for an app without a package it
//! may refuse to, or agree and then stay silent. So its reports are only
//! relied on once one has been seen to arrive. Until then, and whenever
//! changes turn up that it did not report, the notifications are simply
//! asked for at a calm pace. Nothing is asked at all while the user has
//! not allowed reading them.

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

    /// How long to wait before looking again when nothing is reported.
    /// `None` means not at all: there is nothing to read without access.
    pub const fn next_look_in_ms(&self, access: Access) -> Option<u64> {
        match access {
            Access::Allowed if self.trusts_reports() => Some(tuning::SAFETY_POLL_MS),
            Access::Allowed => Some(tuning::POLL_MS),
            Access::NotAsked | Access::Denied => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALM: Option<u64> = Some(tuning::POLL_MS);
    const RARE: Option<u64> = Some(tuning::SAFETY_POLL_MS);

    #[test]
    fn nothing_is_asked_without_access() {
        for subscribed in [false, true] {
            let watch = Watch::new(subscribed);
            assert_eq!(watch.next_look_in_ms(Access::NotAsked), None);
            assert_eq!(watch.next_look_in_ms(Access::Denied), None);
            assert_eq!(watch.next_look_in_ms(Access::Allowed), CALM);
        }
    }

    #[test]
    fn without_reports_the_pace_stays_calm() {
        let mut watch = Watch::new(false);
        // Even a report from nowhere changes nothing.
        watch.on_event();
        watch.on_look(true);
        assert!(!watch.trusts_reports());
        assert_eq!(watch.next_look_in_ms(Access::Allowed), CALM);
    }

    #[test]
    fn reports_are_relied_on_once_one_has_arrived() {
        let mut watch = Watch::new(true);
        watch.on_look(false);
        assert_eq!(watch.next_look_in_ms(Access::Allowed), CALM);
        watch.on_event();
        watch.on_look(true);
        assert!(watch.trusts_reports());
        assert_eq!(watch.next_look_in_ms(Access::Allowed), RARE);
        // Quiet looks keep it that way.
        watch.on_look(false);
        assert_eq!(watch.next_look_in_ms(Access::Allowed), RARE);
    }

    #[test]
    fn a_subscription_that_stays_silent_is_never_relied_on() {
        let mut watch = Watch::new(true);
        for _ in 0..10 {
            watch.on_look(true);
            assert_eq!(watch.next_look_in_ms(Access::Allowed), CALM);
        }
    }

    #[test]
    fn reports_that_go_quiet_lose_their_trust_and_can_win_it_back() {
        let mut watch = Watch::new(true);
        watch.on_event();
        watch.on_look(true);

        // One change without a report is forgiven.
        watch.on_look(true);
        assert_eq!(watch.next_look_in_ms(Access::Allowed), RARE);
        watch.on_look(true);
        assert!(!watch.trusts_reports());
        assert_eq!(watch.next_look_in_ms(Access::Allowed), CALM);

        watch.on_event();
        watch.on_look(true);
        assert_eq!(watch.next_look_in_ms(Access::Allowed), RARE);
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
