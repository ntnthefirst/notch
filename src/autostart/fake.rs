//! A list that lives in memory, for tests and for the test profile.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use super::RunKey;

#[derive(Default)]
struct State {
    values: BTreeMap<String, String>,
    changes: u32,
    failing_with: Option<u32>,
}

/// Stands in for the `Run` key. Clones share one list, so a test can keep
/// one clone to look at while the code under test owns the other.
#[derive(Clone, Default)]
pub struct FakeRunKey {
    state: Rc<RefCell<State>>,
}

impl FakeRunKey {
    /// An empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Puts a command on the list as another program would have, without
    /// it counting as a change.
    pub fn insert(&self, name: &str, command: &str) {
        let mut state = self.state.borrow_mut();
        state.values.insert(name.to_owned(), command.to_owned());
    }

    /// The command listed under `name`.
    pub fn value(&self, name: &str) -> Option<String> {
        self.state.borrow().values.get(name).cloned()
    }

    /// The names on the list, in alphabetical order.
    pub fn names(&self) -> Vec<String> {
        self.state.borrow().values.keys().cloned().collect()
    }

    /// How often the list was written to or had a name removed.
    pub fn changes(&self) -> u32 {
        self.state.borrow().changes
    }

    /// Makes every call fail with this Windows error code from now on, or
    /// work again with `None`.
    pub fn fail_with(&self, code: Option<u32>) {
        self.state.borrow_mut().failing_with = code;
    }

    fn check(&self) -> Result<(), u32> {
        self.state.borrow().failing_with.map_or(Ok(()), Err)
    }
}

impl RunKey for FakeRunKey {
    fn read(&self, name: &str) -> Result<Option<String>, u32> {
        self.check()?;
        Ok(self.value(name))
    }

    fn write(&mut self, name: &str, command: &str) -> Result<(), u32> {
        self.check()?;
        let mut state = self.state.borrow_mut();
        state.values.insert(name.to_owned(), command.to_owned());
        state.changes += 1;
        Ok(())
    }

    fn remove(&mut self, name: &str) -> Result<(), u32> {
        self.check()?;
        let mut state = self.state.borrow_mut();
        state.values.remove(name);
        state.changes += 1;
        Ok(())
    }
}
