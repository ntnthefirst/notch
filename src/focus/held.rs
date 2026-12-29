//! Notifications that wait for the end of a focus session.
//!
//! Only the app and the number Windows gave the notification are kept, in
//! memory. What a notification says stays with Windows.

use std::collections::VecDeque;

use crate::smart::app;
use crate::theme::focus as tuning;

/// A notification that was held back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldNotification {
    /// The app that sent it, as [`app::key`] names it; empty when unknown.
    pub app: String,
    /// The number the host knows the notification by.
    pub id: u64,
}

/// The notifications held during one focus session, in the order they came.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// Each app with how many it sent, in order of its first one.
    apps: Vec<(String, u32)>,
    /// What is handed back at the end: the position of the app in `apps`
    /// and the number of the notification.
    waiting: VecDeque<(usize, u64)>,
    total: u32,
}

impl Held {
    /// Holds a notification from the app `process`.
    pub fn hold(&mut self, process: &str, id: u64) {
        let key = app::key(process).unwrap_or_default();
        let position = match self.apps.iter().position(|(name, _)| *name == key) {
            Some(position) => position,
            None => {
                self.apps.push((key, 0));
                self.apps.len() - 1
            }
        };
        if let Some((_, count)) = self.apps.get_mut(position) {
            *count = count.saturating_add(1);
        }
        self.total = self.total.saturating_add(1);
        self.waiting.push_back((position, id));
        if self.waiting.len() > tuning::HELD_MAX {
            // Counted, but too old to hand back. Windows still has it.
            self.waiting.pop_front();
        }
    }

    /// How many were held, including any that are too old to hand back.
    pub const fn total(&self) -> u32 {
        self.total
    }

    /// How many each app sent, in order of its first one.
    pub fn by_app(&self) -> &[(String, u32)] {
        &self.apps
    }

    /// Hands everything back, oldest first.
    pub fn release(self) -> Vec<HeldNotification> {
        let apps = self.apps;
        self.waiting
            .into_iter()
            .filter_map(|(position, id)| {
                let (name, _) = apps.get(position)?;
                Some(HeldNotification {
                    app: name.clone(),
                    id,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(app: &str, id: u64) -> HeldNotification {
        HeldNotification {
            app: app.to_owned(),
            id,
        }
    }

    #[test]
    fn nothing_held_means_nothing_to_hand_back() {
        let nothing = Held::default();
        assert_eq!(nothing.total(), 0);
        assert!(nothing.by_app().is_empty());
        assert!(nothing.release().is_empty());
    }

    #[test]
    fn notifications_are_counted_per_app_and_handed_back_in_order() {
        let mut waiting = Held::default();
        waiting.hold("outlook.exe", 11);
        waiting.hold("WhatsApp.exe", 12);
        waiting.hold("OUTLOOK.EXE", 13);
        waiting.hold(r"C:\Apps\Discord.exe", 14);
        waiting.hold("outlook.exe", 15);

        assert_eq!(waiting.total(), 5);
        assert_eq!(
            waiting.by_app(),
            [
                ("outlook".to_owned(), 3),
                ("whatsapp".to_owned(), 1),
                ("discord".to_owned(), 1),
            ]
        );
        assert_eq!(
            waiting.release(),
            [
                held("outlook", 11),
                held("whatsapp", 12),
                held("outlook", 13),
                held("discord", 14),
                held("outlook", 15),
            ]
        );
    }

    #[test]
    fn a_notification_without_a_known_app_is_held_too() {
        let mut waiting = Held::default();
        waiting.hold("", 1);
        waiting.hold("two\tfields", 2);
        assert_eq!(waiting.by_app(), [(String::new(), 2)]);
        assert_eq!(waiting.release(), [held("", 1), held("", 2)]);
    }

    #[test]
    fn a_flood_is_counted_but_only_the_latest_are_handed_back() {
        let mut waiting = Held::default();
        let flood = tuning::HELD_MAX as u64 + 25;
        for id in 0..flood {
            waiting.hold("chatty.exe", id);
        }
        assert_eq!(u64::from(waiting.total()), flood);
        assert_eq!(waiting.by_app(), [("chatty".to_owned(), waiting.total())]);
        let released = waiting.release();
        assert_eq!(released.len(), tuning::HELD_MAX);
        assert_eq!(released.first(), Some(&held("chatty", 25)));
        assert_eq!(released.last(), Some(&held("chatty", flood - 1)));
    }
}
