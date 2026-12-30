//! Focus sessions: how long one lasts, which apps count as distracting and
//! whether notifications wait for the end of one.

use super::Stored;
use crate::json::Value;
use crate::smart::app;
use crate::theme::focus::{DISTRACTING_APPS, DISTRACTING_MAX};

choices! {
    /// How long a session lasts, in minutes.
    Length;
    Short => "25";
    Medium => "50";
    Long => "90";
}

impl Length {
    pub const fn minutes(self) -> u64 {
        match self {
            Self::Short => 25,
            Self::Medium => 50,
            Self::Long => 90,
        }
    }
}

/// The apps that draw a nudge during a session, each under the name
/// [`app::key`] gives its program, sorted and without doubles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Apps(Vec<String>);

impl Apps {
    /// Names that cannot be remembered are left out, as is what does not
    /// fit in the list.
    pub fn new<S: AsRef<str>>(names: impl IntoIterator<Item = S>) -> Self {
        let mut keys: Vec<String> = names
            .into_iter()
            .filter_map(|name| app::key(name.as_ref()))
            .collect();
        keys.sort();
        keys.dedup();
        keys.truncate(DISTRACTING_MAX);
        Self(keys)
    }

    pub fn names(&self) -> &[String] {
        &self.0
    }
}

impl Default for Apps {
    fn default() -> Self {
        Self::new(DISTRACTING_APPS)
    }
}

impl Stored for Apps {
    fn from_json(value: &Value) -> Option<Self> {
        // One bad entry does not cost the whole list.
        let entries = value.as_array()?;
        Some(Self::new(entries.iter().filter_map(Value::as_str)))
    }

    fn to_json(&self) -> Value {
        let names = self.0.iter().map(|name| Value::from(name.as_str()));
        Value::Array(names.collect())
    }
}

section! {
    /// Focus sessions.
    Focus, "focus";
    /// How long a session lasts.
    Length => length: Length = Length::Short;
    /// The apps that draw a nudge.
    Distracting => distracting: Apps = Apps::default();
    /// Whether notifications wait for the end of a session.
    HoldNotifications => hold_notifications: bool = true;
}

#[cfg(test)]
mod tests;
