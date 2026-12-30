//! Players that exist only in memory, for tests and for the test profile.
//! A script says what they play, and they keep a record of what they were
//! told to do. Nothing the user listens to is read or touched.

use std::cell::RefCell;
use std::rc::Rc;

use super::{ArtworkId, Command, MediaEvent, Notify, Players, SessionId, Unwatched};

/// One thing that was asked of the fake, in the order it was asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    Watch,
    Stop,
    Send(SessionId, Command),
    Artwork(SessionId, ArtworkId),
    TimelineEvents(bool),
}

#[derive(Default)]
struct State {
    listener: Option<Rc<Notify>>,
    /// Every command comes back as refused.
    refuses: bool,
    failure: Option<Unwatched>,
    calls: Vec<Call>,
}

/// A handle to the fake. Clones share the same players, so a test keeps
/// one while the code under test owns the other. Nothing plays until the
/// script says so.
#[derive(Clone, Default)]
pub struct FakePlayers {
    state: Rc<RefCell<State>>,
}

impl FakePlayers {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reports something, the way the watcher of Windows would, but on
    /// this thread. Goes nowhere while nobody watches.
    pub fn tell(&self, event: MediaEvent) {
        // Let go of the state first: whoever is told may ask again.
        let listener = self.state.borrow().listener.clone();
        if let Some(listener) = listener {
            listener(event);
        }
    }

    /// Whether players turn down what they are told to do.
    pub fn refuse_commands(&self, refuses: bool) {
        self.state.borrow_mut().refuses = refuses;
    }

    /// Makes watching fail, until told otherwise.
    pub fn fail_with(&self, failure: Option<Unwatched>) {
        self.state.borrow_mut().failure = failure;
    }

    pub fn is_watched(&self) -> bool {
        self.state.borrow().listener.is_some()
    }

    pub fn calls(&self) -> Vec<Call> {
        self.state.borrow().calls.clone()
    }

    fn asked(&self, call: Call) {
        self.state.borrow_mut().calls.push(call);
    }
}

impl Players for FakePlayers {
    fn watch(&mut self, notify: Notify) -> Result<(), Unwatched> {
        self.asked(Call::Watch);
        let mut state = self.state.borrow_mut();
        state.listener = None;
        if let Some(failure) = state.failure {
            return Err(failure);
        }
        state.listener = Some(Rc::new(notify));
        Ok(())
    }

    fn stop(&mut self) {
        self.asked(Call::Stop);
        self.state.borrow_mut().listener = None;
    }

    fn send(&self, session: SessionId, command: Command) {
        self.asked(Call::Send(session, command));
        if self.state.borrow().refuses {
            self.tell(MediaEvent::Refused { session, command });
        }
    }

    fn request_artwork(&self, session: SessionId, artwork: ArtworkId) {
        self.asked(Call::Artwork(session, artwork));
    }

    fn set_timeline_events(&self, listen: bool) {
        self.asked(Call::TimelineEvents(listen));
    }
}
