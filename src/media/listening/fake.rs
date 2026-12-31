//! An ear that hears only what a script plays, for tests and for the test
//! profile. The sound of the PC stays unheard.

use std::cell::RefCell;
use std::rc::Rc;

use super::{Capture, Deaf, Listening, Notify};

#[derive(Default)]
struct State {
    /// Who listens, and how many bars it asked for.
    listener: Option<(usize, Rc<RefCell<Notify>>)>,
    failure: Option<Deaf>,
    starts: u32,
    /// Who makes the bars instead of a script.
    source: Option<Box<dyn Listening>>,
}

/// A handle to the fake. Clones share one ear, so a test keeps one while
/// the code under test owns the other. It starts in silence.
#[derive(Clone, Default)]
pub struct FakeListening {
    state: Rc<RefCell<State>>,
}

impl FakeListening {
    pub fn new() -> Self {
        Self::default()
    }

    /// Plays something that gives these bars.
    pub fn play(&self, levels: &[f32]) {
        self.tell(Capture::Levels(levels));
    }

    /// Reports something, the way the capture would, but on this thread.
    /// Goes nowhere while nobody listens.
    pub fn tell(&self, capture: Capture<'_>) {
        // Let go of the state first: whoever is told may stop listening.
        let listener = self.state.borrow().listener.clone();
        if let Some((_, notify)) = listener {
            (*notify.borrow_mut())(capture);
        }
    }

    /// Has `source` make the bars from here on, for a run that lasts
    /// longer than a script. What is told or played goes nowhere then.
    pub fn hand_to(&self, source: Box<dyn Listening>) {
        self.state.borrow_mut().source = Some(source);
    }

    /// Makes starting fail, until told otherwise.
    pub fn fail_with(&self, failure: Option<Deaf>) {
        self.state.borrow_mut().failure = failure;
    }

    /// How many bars are asked for; `None` while nobody listens.
    pub fn bands(&self) -> Option<usize> {
        let state = self.state.borrow();
        state.listener.as_ref().map(|(bands, _)| *bands)
    }

    /// How often listening was started.
    pub fn starts(&self) -> u32 {
        self.state.borrow().starts
    }
}

impl Listening for FakeListening {
    fn start(&mut self, bands: usize, notify: Notify) -> Result<(), Deaf> {
        let mut state = self.state.borrow_mut();
        state.starts += 1;
        state.listener = None;
        if let Some(failure) = state.failure {
            return Err(failure);
        }
        if let Some(source) = &mut state.source {
            return source.start(bands, notify);
        }
        state.listener = Some((bands, Rc::new(RefCell::new(notify))));
        Ok(())
    }

    fn stop(&mut self) {
        let mut state = self.state.borrow_mut();
        state.listener = None;
        if let Some(source) = &mut state.source {
            source.stop();
        }
    }
}
