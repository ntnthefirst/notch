//! Icons that come from a script, for tests and for the test profile.
//! Which apps the PC has, and what they look like, is not asked.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::gray::Picture;
use super::system::{Fetch, MakeFetch, Source, Wanted};

#[derive(Default)]
struct State {
    pictures: HashMap<Source, Picture>,
    asked: Vec<Wanted>,
}

/// A handle to the fake. Clones share one set of icons, so a test keeps
/// one while the worker of the icons asks the other. It starts empty: an
/// app without an icon shows the one that stands for any app.
#[derive(Clone, Default)]
pub struct FakeIcons {
    state: Arc<Mutex<State>>,
}

impl FakeIcons {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The icon of an app from now on, in colour. It is handed out as it
    /// is, whatever size was asked for.
    pub fn put(&self, source: Source, picture: Picture) {
        self.state().pictures.insert(source, picture);
    }

    /// Every icon that was asked for, in order.
    pub fn asked(&self) -> Vec<Wanted> {
        self.state().asked.clone()
    }

    /// The form in which [`super::AppIcons`] takes it.
    pub fn maker(&self) -> Arc<MakeFetch> {
        let icons = self.clone();
        Arc::new(move || Box::new(icons.clone()) as Box<dyn Fetch>)
    }
}

impl Fetch for FakeIcons {
    fn fetch(&mut self, wanted: &Wanted) -> Option<Picture> {
        let mut state = self.state();
        state.asked.push(wanted.clone());
        state.pictures.get(&wanted.source).cloned()
    }
}
