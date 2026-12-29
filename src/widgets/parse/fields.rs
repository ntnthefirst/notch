//! Reading the fields of one JSON object, strictly.
//!
//! Every field that is read is remembered, and closing the object reports
//! the first field nobody asked for. That is how an unknown field anywhere
//! in a widget is caught, with its path.

use crate::json::{Object, Value};
use crate::strings::Lang;
use crate::widgets::template::is_plain;

use super::problem::{Problem, Reason};

/// Longest name of an unknown field that is repeated in a problem.
const SHOWN_KEY_CHARS: usize = 32;
/// The keys of a text that is given per language, in the order of
/// [`Lang::ALL`].
const LANGUAGE_KEYS: [&str; 2] = ["nl", "en"];

pub(super) struct Fields<'a> {
    object: &'a Object,
    path: String,
    read: Vec<&'static str>,
}

impl<'a> Fields<'a> {
    pub(super) fn open(value: &'a Value, path: &str) -> Result<Self, Problem> {
        match value.as_object() {
            Some(object) => Ok(Self {
                object,
                path: path.to_owned(),
                read: Vec::new(),
            }),
            None => Err(Problem::new(path, Reason::NeedsObject)),
        }
    }

    /// The path of the field `key` of this object.
    pub(super) fn at(&self, key: &str) -> String {
        if self.path.is_empty() {
            key.to_owned()
        } else {
            format!("{}.{key}", self.path)
        }
    }

    pub(super) fn fail(&self, key: &str, reason: Reason) -> Problem {
        Problem::new(&self.at(key), reason)
    }

    pub(super) fn get(&mut self, key: &'static str) -> Option<&'a Value> {
        self.read.push(key);
        self.object.get(key)
    }

    pub(super) fn need(&mut self, key: &'static str) -> Result<&'a Value, Problem> {
        self.get(key).ok_or_else(|| self.fail(key, Reason::Missing))
    }

    /// The path of this object itself.
    pub(super) fn path(&self) -> &str {
        &self.path
    }

    /// Ends the reading. Any field that was not read is unknown.
    pub(super) fn close(&self) -> Result<(), Problem> {
        match self.object.keys().find(|key| !self.read.contains(key)) {
            Some(unknown) => Err(self.fail(&shown_key(unknown), Reason::Unknown)),
            None => Ok(()),
        }
    }

    /// A text of at most `max` characters.
    pub(super) fn text(
        &mut self,
        key: &'static str,
        max: usize,
    ) -> Result<Option<&'a str>, Problem> {
        let Some(value) = self.get(key) else {
            return Ok(None);
        };
        let text = value
            .as_str()
            .ok_or_else(|| self.fail(key, Reason::NeedsText))?;
        check_text(text, max).map_err(|reason| self.fail(key, reason))?;
        Ok(Some(text))
    }

    /// A text that is either one string for every language, or an object
    /// with a string per language. Gives the strings in the order of
    /// [`Lang::ALL`].
    pub(super) fn texts(
        &mut self,
        key: &'static str,
        max: usize,
    ) -> Result<Option<[&'a str; 2]>, Problem> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Object(_)) => {
                let value = self.need(key)?;
                let mut inner = Fields::open(value, &self.at(key))?;
                let mut both = [""; 2];
                for (slot, language) in both.iter_mut().zip(LANGUAGE_KEYS) {
                    *slot = inner
                        .text(language, max)?
                        .ok_or_else(|| self.fail(key, Reason::Languages))?;
                }
                inner.close()?;
                Ok(Some(both))
            }
            Some(_) => Ok(self.text(key, max)?.map(|text| [text; 2])),
        }
    }

    /// A number from `min` to `max`.
    pub(super) fn number(
        &mut self,
        key: &'static str,
        min: f64,
        max: f64,
    ) -> Result<Option<f64>, Problem> {
        let Some(value) = self.get(key) else {
            return Ok(None);
        };
        let number = value
            .as_number()
            .ok_or_else(|| self.fail(key, Reason::NeedsNumber))?;
        match number.as_f64() {
            Some(number) if (min..=max).contains(&number) => Ok(Some(number)),
            _ => Err(self.fail(key, Reason::Range(min, max))),
        }
    }

    /// A whole number from `min` to `max`.
    pub(super) fn whole(
        &mut self,
        key: &'static str,
        min: u64,
        max: u64,
    ) -> Result<Option<u64>, Problem> {
        let Some(value) = self.get(key) else {
            return Ok(None);
        };
        let number = value
            .as_number()
            .ok_or_else(|| self.fail(key, Reason::NeedsWhole))?;
        if number.as_f64().is_some_and(|float| float.fract() != 0.0) {
            return Err(self.fail(key, Reason::NeedsWhole));
        }
        match number.as_u64() {
            Some(number) if (min..=max).contains(&number) => Ok(Some(number)),
            _ => Err(self.fail(key, Reason::Range(min as f64, max as f64))),
        }
    }

    /// One of a fixed set of words.
    pub(super) fn choice<T: Copy>(
        &mut self,
        key: &'static str,
        options: &[(&'static str, T)],
    ) -> Result<Option<T>, Problem> {
        let Some(value) = self.get(key) else {
            return Ok(None);
        };
        let names = || options.iter().map(|(name, _)| *name).collect();
        let found = value
            .as_str()
            .and_then(|text| options.iter().find(|(name, _)| *name == text));
        match found {
            Some((_, option)) => Ok(Some(*option)),
            None => Err(self.fail(key, Reason::OneOf(names()))),
        }
    }

    /// A list of one to `max` items.
    pub(super) fn list(
        &mut self,
        key: &'static str,
        max: usize,
    ) -> Result<Option<&'a [Value]>, Problem> {
        let Some(value) = self.get(key) else {
            return Ok(None);
        };
        let items = value
            .as_array()
            .ok_or_else(|| self.fail(key, Reason::NeedsList))?;
        if items.is_empty() {
            Err(self.fail(key, Reason::Empty))
        } else if items.len() > max {
            Err(self.fail(key, Reason::TooMany(max)))
        } else {
            Ok(Some(items))
        }
    }
}

/// Which of the strings [`Fields::texts`] gave is for `lang`.
pub(super) fn language_index(lang: Lang) -> usize {
    Lang::ALL
        .iter()
        .position(|other| *other == lang)
        .unwrap_or(0)
}

/// Checks a text that will be shown: not blank, not too long, and made of
/// characters that read the way they were written.
pub(super) fn check_text(text: &str, max: usize) -> Result<(), Reason> {
    if text.trim().is_empty() {
        Err(Reason::Empty)
    } else if text.chars().count() > max {
        Err(Reason::TooLong(max))
    } else if !text.chars().all(is_plain) {
        Err(Reason::Characters)
    } else {
        Ok(())
    }
}

/// The name of a field from the file, made fit to repeat in a problem: a
/// file may name a field anything, at any length.
pub(super) fn shown_key(key: &str) -> String {
    key.chars()
        .take(SHOWN_KEY_CHARS)
        .map(|character| {
            if is_plain(character) && character != '.' {
                character
            } else {
                '?'
            }
        })
        .collect()
}
