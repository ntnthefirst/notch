//! What came of looking, kept for the next time the app runs: without it
//! every start would ask GitHub again. It holds nothing about the user.

use super::{OWN, Version};
use crate::json::{self, Object, Value};
use crate::storage::DataDir;
use crate::theme::updates::NOTES_MAX_CHARS;

const FILE: &str = "updates.json";

/// A version that is newer than this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Newer {
    pub version: Version,
    pub notes: String,
    /// Whether Notch can put it in place by itself.
    pub installable: bool,
}

/// All times are in milliseconds on the clock on the wall.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    /// The last look, whatever came of it.
    pub tried: Option<u64>,
    /// How many looks in a row failed.
    pub failures: u32,
    /// The last look that had an answer.
    pub looked: Option<u64>,
    pub newer: Option<Newer>,
    /// The version that did not run, so that the old one came back.
    pub fell_back: Option<Version>,
    /// After that the old program could not get its name back.
    pub misplaced: bool,
}

impl Record {
    /// What was written down. A file that makes no sense costs one look.
    pub fn load(data: &DataDir) -> Self {
        let bytes = data.read(FILE).ok().flatten();
        let value = bytes.and_then(|bytes| json::parse_bytes(&bytes).ok());
        value.map(|value| Self::from(&value)).unwrap_or_default()
    }

    /// Writes it down. When that fails there is a look too many.
    pub fn save(&self, data: &DataDir) {
        let text = json::to_pretty(&self.to_json()) + "\n";
        let _ = data.write(FILE, text.as_bytes());
    }

    fn to_json(&self) -> Value {
        let mut file = Object::default();
        let mut put = |key: &str, value: Option<Value>| {
            if let Some(value) = value {
                file.insert(key, value);
            }
        };
        put("tried", self.tried.map(Value::from));
        put("failures", Some(Value::from(self.failures)));
        put("looked", self.looked.map(Value::from));
        put("newer", self.newer.as_ref().map(Newer::to_json));
        let fell_back = self.fell_back.map(|version| version.to_string());
        put("fell_back", fell_back.map(Value::from));
        put("misplaced", self.misplaced.then_some(Value::from(true)));
        Value::Object(file)
    }
}

impl From<&Value> for Record {
    fn from(file: &Value) -> Self {
        let number = |key| file.get(key).and_then(Value::as_u64);
        let failures = number("failures").and_then(|count| u32::try_from(count).ok());
        Self {
            tried: number("tried"),
            failures: failures.unwrap_or_default(),
            looked: number("looked"),
            newer: file.get("newer").and_then(Newer::from_json),
            fell_back: version(file, "fell_back"),
            misplaced: file.get("misplaced").and_then(Value::as_bool) == Some(true),
        }
    }
}

impl Newer {
    fn to_json(&self) -> Value {
        let mut newer = Object::default();
        newer.insert("version", self.version.to_string());
        newer.insert("notes", self.notes.as_str());
        newer.insert("installable", self.installable);
        Value::Object(newer)
    }

    /// Nothing once this is the version that runs, as after an update.
    fn from_json(value: &Value) -> Option<Self> {
        let notes = value.get("notes")?.as_str()?;
        Some(Self {
            version: version(value, "version").filter(|version| *version > OWN)?,
            notes: notes.chars().take(NOTES_MAX_CHARS).collect(),
            installable: value.get("installable")?.as_bool()?,
        })
    }
}

fn version(value: &Value, key: &str) -> Option<Version> {
    value.get(key)?.as_str().and_then(Version::parse)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::scratch::Scratch;

    fn full() -> Record {
        Record {
            tried: Some(1_800_000_000_000),
            failures: 2,
            looked: Some(1_799_999_000_000),
            newer: Some(Newer {
                version: Version::parse("99.0.1").unwrap(),
                notes: "One\n\u{2022} Two \"three\"".to_owned(),
                installable: true,
            }),
            fell_back: Version::parse("98.0.0"),
            misplaced: true,
        }
    }

    #[test]
    fn what_is_written_down_comes_back() {
        let folder = Scratch::new("updates-record");
        let data = DataDir::new(folder.path());
        assert_eq!(Record::load(&data), Record::default());
        for record in [full(), Record::default()] {
            record.save(&data);
            assert_eq!(Record::load(&data), record);
        }
    }

    #[test]
    fn a_file_that_makes_no_sense_is_as_none() {
        let folder = Scratch::new("updates-record-odd");
        let data = DataDir::new(folder.path());
        for text in ["", "{", "[]", "{\"tried\": \"now\", \"failures\": -1}"] {
            data.write(FILE, text.as_bytes()).unwrap();
            assert_eq!(Record::load(&data), Record::default(), "{text}");
        }
    }

    #[test]
    fn a_version_that_runs_by_now_is_no_longer_newer() {
        let mut record = full();
        if let Some(newer) = &mut record.newer {
            newer.version = OWN;
        }
        let read = Record::from(&record.to_json());
        assert_eq!(read.newer, None);
        assert_eq!(read.looked, record.looked);
    }
}
