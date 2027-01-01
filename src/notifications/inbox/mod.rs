//! The notifications of Windows: asking the user whether the notch may
//! read them, and reading them.
//!
//! Windows sits behind [`Inbox`]. A test profile gets the fake, so no
//! test ever puts the consent question on screen or reads what others
//! wrote to the user.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemInbox;

use super::{Access, Demand, ListenError, Notification, Source, Update, Watcher};

/// Told of every update, on the thread of the watcher. It must hand the
/// update on and return.
pub type OnUpdate = Box<dyn FnMut(Update) + Send>;
/// Told once what the user answered, on another thread.
pub type OnAnswer = Box<dyn FnOnce(Access) + Send>;
/// Told once what one look found, on another thread.
pub type OnLook = Box<dyn FnOnce(Look) + Send>;
/// Whether a notification is one the notch would show: not muted and not
/// cleared there.
pub type Shows = Box<dyn Fn(&Notification) -> bool + Send>;

/// What one look found. It holds nothing any notification said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub access: Access,
    /// Reading is allowed and there is at least one to show.
    pub any: bool,
}

/// Looks once. The list is asked for only where reading is allowed, and
/// is gone when this returns.
fn look_at(source: &impl Source, shows: &Shows) -> Look {
    let access = source.access();
    let any = access == Access::Allowed
        && source
            .fetch()
            .is_ok_and(|list| list.iter().any(|note| shows(note)));
    Look { access, any }
}

/// What the app asks of the notifications of Windows.
pub trait Inbox {
    /// Asks the user whether the notch may read notifications. Windows may
    /// show a question of its own, so this is only for a click by the
    /// user. Returns at once; `on_answer` hears the answer that stands.
    fn request_access(&self, on_answer: OnAnswer) -> Result<(), ListenError>;
    /// Finds out whether there is anything to show, with one look and
    /// without ever asking the user for anything. Returns at once.
    fn look(&self, shows: Shows, on_look: OnLook) -> Result<(), ListenError>;
    /// Starts reading, on a thread of its own, for as long as the watcher
    /// lives. It never asks the user for anything: what is not allowed is
    /// an [`Update::Access`], and what fails an [`Update::Failed`].
    fn watch(&self, demand: Demand, on_update: OnUpdate) -> Result<Watcher, ListenError>;
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::fake::FakeInbox;
    use super::*;

    /// How long a test waits for a thread. Running out only ends a test
    /// that hangs.
    const PATIENCE: Duration = Duration::from_secs(120);

    #[test]
    fn what_the_user_answers_is_what_stands() {
        let scene = FakeInbox::new(Access::NotAsked, false);
        let inbox: Box<dyn Inbox> = Box::new(scene.clone());
        scene.answer_with(Access::Allowed);
        let (sender, updates) = mpsc::channel();
        let on_update = move |update| {
            let _ = sender.send(update);
        };
        let watcher = inbox.watch(Demand::Shown, Box::new(on_update)).unwrap();
        let first = updates.recv_timeout(PATIENCE).unwrap();
        assert_eq!(first, Update::Access(Access::NotAsked));
        assert_eq!(scene.requests(), 0);

        let (sender, answer) = mpsc::channel();
        let on_answer = move |access| {
            let _ = sender.send(access);
        };
        inbox.request_access(Box::new(on_answer)).unwrap();
        assert_eq!(answer.recv_timeout(PATIENCE), Ok(Access::Allowed));
        assert_eq!(scene.requests(), 1);

        watcher.refresh();
        let second = updates.recv_timeout(PATIENCE).unwrap();
        assert_eq!(second, Update::Access(Access::Allowed));
        let third = updates.recv_timeout(PATIENCE).unwrap();
        assert_eq!(third, Update::Notifications(Vec::new()));
    }

    #[test]
    fn an_inbox_that_is_not_there_says_so_both_ways() {
        let broken = ListenError::Unavailable(-2_147_023_728);
        let scene = FakeInbox::new(Access::Allowed, false);
        scene.fail_with(Some(broken));
        let (sender, updates) = mpsc::channel();
        let on_update = move |update| {
            let _ = sender.send(update);
        };
        let _watcher = scene.watch(Demand::Shown, Box::new(on_update)).unwrap();
        let first = updates.recv_timeout(PATIENCE).unwrap();
        assert_eq!(first, Update::Failed(broken));
        assert_eq!(scene.request_access(Box::new(|_| {})), Err(broken));
        assert_eq!(scene.fetches(), 0);
    }
}
