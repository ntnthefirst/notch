//! Classes that live in memory, for tests and for the test profile.
//! Nothing here reaches the registry.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use super::{Classes, Contents};

/// What Windows answers for a key that is not there.
const NOT_FOUND: u32 = 2;
/// What the real classes answer for a key that still holds something.
const NOT_EMPTY: u32 = 145;

/// The values of one key by name, with their text when they are text.
type Values = Vec<(String, Option<String>)>;

#[derive(Default)]
struct State {
    /// Every key by its path in lower case, as the registry does not tell
    /// upper from lower: the path as it was written, and the values.
    keys: BTreeMap<String, (String, Values)>,
    changes: u32,
    failing_with: Option<u32>,
    /// The number of changes that still work, the error after those, and
    /// whether only the first change after them fails.
    failing_after: Option<(u32, u32, bool)>,
}

impl State {
    fn contents(&self, key: &str) -> Option<Contents> {
        let (_, values) = self.keys.get(&key.to_lowercase())?;
        let below = format!(r"{}\", key.to_lowercase());
        let subkeys = self
            .keys
            .iter()
            .filter(|(path, _)| path.starts_with(&below) && !path[below.len()..].contains('\\'))
            .filter_map(|(_, (written, _))| written.rsplit('\\').next())
            .map(str::to_owned)
            .collect();
        Some(Contents {
            values: values.clone(),
            subkeys,
        })
    }

    fn has_parent(&self, key: &str) -> bool {
        key.rsplit_once('\\')
            .is_none_or(|(parent, _)| self.keys.contains_key(&parent.to_lowercase()))
    }

    fn set(&mut self, key: &str, name: &str, value: Option<&str>) {
        if let Some((_, values)) = self.keys.get_mut(&key.to_lowercase()) {
            values.retain(|(held, _)| !held.eq_ignore_ascii_case(name));
            values.push((name.to_owned(), value.map(str::to_owned)));
        }
    }

    /// Counts a change, or says with which error it fails.
    fn change(&mut self) -> Result<(), u32> {
        if let Some(code) = self.failing_with {
            return Err(code);
        }
        match &mut self.failing_after {
            Some((0, code, once)) => {
                let code = *code;
                if *once {
                    self.failing_after = None;
                }
                return Err(code);
            }
            Some((left, _, _)) => *left -= 1,
            None => {}
        }
        self.changes += 1;
        Ok(())
    }
}

/// Stands in for the classes of the signed-in user. Clones share one
/// registry, so a test can keep one clone to look at while the code under
/// test owns the other.
#[derive(Clone, Default)]
pub struct FakeClasses {
    state: Rc<RefCell<State>>,
}

impl FakeClasses {
    /// Classes without a single key.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes a key and every key above it, as another program would have,
    /// without it counting as a change.
    pub fn insert_key(&self, key: &str) {
        let mut state = self.state.borrow_mut();
        let mut path = String::new();
        for part in key.split('\\') {
            if !path.is_empty() {
                path.push('\\');
            }
            path.push_str(part);
            state
                .keys
                .entry(path.to_lowercase())
                .or_insert_with(|| (path.clone(), Vec::new()));
        }
    }

    /// Puts text in a value as another program would have, making the key
    /// when it is missing, without it counting as a change.
    pub fn insert_value(&self, key: &str, name: &str, text: &str) {
        self.insert_key(key);
        self.state.borrow_mut().set(key, name, Some(text));
    }

    /// Puts a value that is not text in a key, such as a number.
    pub fn insert_other_value(&self, key: &str, name: &str) {
        self.insert_key(key);
        self.state.borrow_mut().set(key, name, None);
    }

    /// What a key holds, with its values and the keys below it in
    /// alphabetical order.
    pub fn key(&self, key: &str) -> Option<Contents> {
        let mut contents = self.state.borrow().contents(key)?;
        contents.values.sort();
        contents.subkeys.sort();
        Some(contents)
    }

    /// The text in one value.
    pub fn text(&self, key: &str, name: &str) -> Option<String> {
        let contents = self.state.borrow().contents(key)?;
        let found = contents
            .values
            .into_iter()
            .find(|(held, _)| held.eq_ignore_ascii_case(name));
        found.and_then(|(_, text)| text)
    }

    /// The path of every key, as it was written, in alphabetical order.
    pub fn paths(&self) -> Vec<String> {
        let state = self.state.borrow();
        let mut paths: Vec<String> = state.keys.values().map(|(path, _)| path.clone()).collect();
        paths.sort();
        paths
    }

    /// How often a key was made or removed, or a value written or removed.
    pub fn changes(&self) -> u32 {
        self.state.borrow().changes
    }

    /// Makes every call fail with this Windows error code from now on, or
    /// work again with `None`.
    pub fn fail_with(&self, code: Option<u32>) {
        self.state.borrow_mut().failing_with = code;
    }

    /// Lets this many more changes through and fails every change after
    /// them with this Windows error code. Looking keeps working.
    pub fn fail_after(&self, changes: u32, code: u32) {
        self.state.borrow_mut().failing_after = Some((changes, code, false));
    }

    /// Lets this many more changes through, fails the one after them with
    /// this Windows error code, and works again from then on.
    pub fn fail_once_after(&self, changes: u32, code: u32) {
        self.state.borrow_mut().failing_after = Some((changes, code, true));
    }

    /// Makes changes work again after [`FakeClasses::fail_after`].
    pub fn recover(&self) {
        self.state.borrow_mut().failing_after = None;
    }
}

impl Classes for FakeClasses {
    fn look(&self, key: &str) -> Result<Option<Contents>, u32> {
        let state = self.state.borrow();
        state.failing_with.map_or(Ok(()), Err)?;
        Ok(state.contents(key))
    }

    fn create(&mut self, key: &str) -> Result<bool, u32> {
        let mut state = self.state.borrow_mut();
        state.change()?;
        if !state.has_parent(key) {
            return Err(NOT_FOUND);
        }
        let folded = key.to_lowercase();
        let new = !state.keys.contains_key(&folded);
        if new {
            state.keys.insert(folded, (key.to_owned(), Vec::new()));
        }
        Ok(new)
    }

    fn write(&mut self, key: &str, name: &str, text: &str) -> Result<(), u32> {
        let mut state = self.state.borrow_mut();
        state.change()?;
        if !state.keys.contains_key(&key.to_lowercase()) {
            return Err(NOT_FOUND);
        }
        state.set(key, name, Some(text));
        Ok(())
    }

    fn remove_value(&mut self, key: &str, name: &str) -> Result<(), u32> {
        let mut state = self.state.borrow_mut();
        state.change()?;
        if let Some((_, values)) = state.keys.get_mut(&key.to_lowercase()) {
            values.retain(|(held, _)| !held.eq_ignore_ascii_case(name));
        }
        Ok(())
    }

    fn remove_empty(&mut self, key: &str) -> Result<(), u32> {
        let mut state = self.state.borrow_mut();
        state.change()?;
        match state.contents(key) {
            None => Ok(()),
            Some(contents) if contents.values.is_empty() && contents.subkeys.is_empty() => {
                state.keys.remove(&key.to_lowercase());
                Ok(())
            }
            Some(_) => Err(NOT_EMPTY),
        }
    }
}
