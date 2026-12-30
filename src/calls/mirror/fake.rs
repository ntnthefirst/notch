//! A camera that exists only in memory, for tests and for the test
//! profile. No camera is switched on.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{Camera, CameraError, Feed, Notify};
use crate::platform::bitmap::Pixels;

#[derive(Default)]
struct State {
    /// What the next opening fails with.
    failure: Option<CameraError>,
    waiting: Option<Result<Arc<Pixels>, CameraError>>,
    notify: Option<Notify>,
    opened: usize,
    released: usize,
}

/// A handle to the fake. Clones share one camera, so a test keeps one
/// while the code under test owns the other.
#[derive(Clone, Default)]
pub struct FakeCamera {
    state: Arc<Mutex<State>>,
}

impl FakeCamera {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes opening fail, until told otherwise.
    pub fn fail_with(&self, failure: Option<CameraError>) {
        self.state().failure = failure;
    }

    /// The camera sees something, or gives up.
    pub fn show(&self, frame: Result<Arc<Pixels>, CameraError>) {
        let mut state = self.state();
        state.waiting = Some(frame);
        if let Some(notify) = &state.notify {
            notify();
        }
    }

    /// Whether the camera is on.
    pub fn is_on(&self) -> bool {
        let state = self.state();
        state.opened > state.released
    }

    /// How often it was switched on.
    pub fn opened(&self) -> usize {
        self.state().opened
    }
}

struct FakeFeed {
    camera: FakeCamera,
}

impl Camera for FakeCamera {
    fn open(&mut self, notify: Notify) -> Result<Box<dyn Feed>, CameraError> {
        let mut state = self.state();
        if let Some(failure) = state.failure {
            return Err(failure);
        }
        state.opened += 1;
        state.waiting = None;
        state.notify = Some(notify);
        Ok(Box::new(FakeFeed {
            camera: self.clone(),
        }))
    }
}

impl Feed for FakeFeed {
    fn latest(&mut self) -> Option<Result<Arc<Pixels>, CameraError>> {
        self.camera.state().waiting.take()
    }
}

impl Drop for FakeFeed {
    fn drop(&mut self) {
        let mut state = self.camera.state();
        state.released += 1;
        state.notify = None;
    }
}
