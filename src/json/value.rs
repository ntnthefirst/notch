//! The JSON value tree.

/// A JSON value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    Object(Object),
}

impl Value {
    pub const fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(flag) => Some(*flag),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    /// The number as a whole number, when it is one and fits.
    pub fn as_i64(&self) -> Option<i64> {
        self.as_number().and_then(Number::as_i64)
    }

    /// The number as a whole number that is not negative, when it fits.
    pub fn as_u64(&self) -> Option<u64> {
        self.as_number().and_then(Number::as_u64)
    }

    /// The number as a float, when a float can hold it.
    pub fn as_f64(&self) -> Option<f64> {
        self.as_number().and_then(Number::as_f64)
    }

    pub const fn as_number(&self) -> Option<&Number> {
        match self {
            Self::Number(number) => Some(number),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Self]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub const fn as_array_mut(&mut self) -> Option<&mut Vec<Self>> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub const fn as_object(&self) -> Option<&Object> {
        match self {
            Self::Object(object) => Some(object),
            _ => None,
        }
    }

    pub const fn as_object_mut(&mut self) -> Option<&mut Object> {
        match self {
            Self::Object(object) => Some(object),
            _ => None,
        }
    }

    /// The member `key`, when this is an object that has it.
    pub fn get(&self, key: &str) -> Option<&Self> {
        self.as_object().and_then(|object| object.get(key))
    }
}

impl From<bool> for Value {
    fn from(flag: bool) -> Self {
        Self::Bool(flag)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::String(text.to_owned())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::String(text)
    }
}

impl From<Number> for Value {
    fn from(number: Number) -> Self {
        Self::Number(number)
    }
}

impl From<Vec<Self>> for Value {
    fn from(items: Vec<Self>) -> Self {
        Self::Array(items)
    }
}

impl From<Object> for Value {
    fn from(object: Object) -> Self {
        Self::Object(object)
    }
}

macro_rules! whole_numbers {
    ($($int:ty),+) => {$(
        impl From<$int> for Number {
            fn from(value: $int) -> Self {
                Self(value.to_string())
            }
        }

        impl From<$int> for Value {
            fn from(value: $int) -> Self {
                Self::Number(value.into())
            }
        }
    )+};
}

whole_numbers!(i32, i64, u32, u64);

/// A JSON number, kept exactly as it was written.
///
/// Keeping the text means that numbers no float or integer can hold, such
/// as a 30-digit id in another program's file, still come back unchanged.
#[derive(Clone, Debug)]
pub struct Number(String);

/// Whole numbers up to here are exact in a float.
const EXACT_IN_FLOAT: f64 = 9_007_199_254_740_992.0;

impl Number {
    /// Wraps text that the parser has already checked against the grammar.
    pub(super) fn from_checked(text: &str) -> Self {
        Self(text.to_owned())
    }

    /// A number for a float. JSON cannot write infinities or NaN.
    pub fn from_f64(value: f64) -> Option<Self> {
        value.is_finite().then(|| Self(value.to_string()))
    }

    /// The number as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The value as a whole number. `2.0` and `2e3` count, `2.5` does not.
    pub fn as_i64(&self) -> Option<i64> {
        self.0.parse().ok().or_else(|| {
            let whole = self.as_f64().filter(|float| float.fract() == 0.0)?;
            // Within this range the conversion cannot round or saturate.
            (whole.abs() <= EXACT_IN_FLOAT).then_some(whole as i64)
        })
    }

    pub fn as_u64(&self) -> Option<u64> {
        self.0
            .parse()
            .ok()
            .or_else(|| self.as_i64().and_then(|whole| u64::try_from(whole).ok()))
    }

    /// The value as a float, unless it is too large for one.
    pub fn as_f64(&self) -> Option<f64> {
        self.0.parse().ok().filter(|float: &f64| float.is_finite())
    }

    /// Whether the text is a plain integer: no fraction, no exponent.
    fn is_plain_integer(&self) -> bool {
        !self.0.contains(['.', 'e', 'E'])
    }
}

/// Numbers are equal when they mean the same value, however they are
/// written: `1`, `1.0` and `1e0` are one number.
impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        if self.0 == other.0 {
            return true;
        }
        match (self.0.parse::<i128>(), other.0.parse::<i128>()) {
            (Ok(left), Ok(right)) => left == right,
            // Two integers that differ only past what a float can tell
            // apart are still different numbers.
            _ if self.is_plain_integer() && other.is_plain_integer() => false,
            _ => matches!(
                (self.as_f64(), other.as_f64()),
                (Some(left), Some(right)) if left == right
            ),
        }
    }
}

/// A JSON object. Keys keep the order in which they were added, so a file
/// that is read and written back keeps its layout.
#[derive(Clone, Debug, Default)]
pub struct Object {
    entries: Vec<(String, Value)>,
}

impl Object {
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Wraps entries whose keys the parser has already found to be unique.
    pub(super) const fn from_unique(entries: Vec<(String, Value)>) -> Self {
        Self { entries }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries
            .iter()
            .find_map(|(name, value)| (name == key).then_some(value))
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.entries
            .iter_mut()
            .find_map(|(name, value)| (name == key).then_some(value))
    }

    /// Sets `key`. An existing key keeps its place and hands back its old
    /// value; a new key goes to the end.
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<Value>) -> Option<Value> {
        let (key, value) = (key.into(), value.into());
        match self.get_mut(&key) {
            Some(slot) => Some(std::mem::replace(slot, value)),
            None => {
                self.entries.push((key, value));
                None
            }
        }
    }

    /// The value under `key`, added at the end first when the key is new.
    /// Also tells whether it was added.
    pub fn get_or_insert_with(
        &mut self,
        key: &str,
        make: impl FnOnce() -> Value,
    ) -> (&mut Value, bool) {
        let found = self.entries.iter().position(|(name, _)| name == key);
        let created = found.is_none();
        let index = found.unwrap_or(self.entries.len());
        if created {
            self.entries.push((key.to_owned(), make()));
        }
        (&mut self.entries[index].1, created)
    }

    /// Removes `key`. The other keys keep their order.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let index = self.entries.iter().position(|(name, _)| name == key)?;
        Some(self.entries.remove(index).1)
    }

    /// The members in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.entries
            .iter()
            .map(|(name, value)| (name.as_str(), value))
    }

    /// The keys in order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(name, _)| name.as_str())
    }
}

/// Objects are equal when they hold the same members; the order of the keys
/// does not matter, as it carries no meaning in JSON.
impl PartialEq for Object {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self
                .iter()
                .all(|(key, value)| other.get(key) == Some(value))
    }
}

#[cfg(test)]
mod tests;
