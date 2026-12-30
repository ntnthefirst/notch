//! The record of what was added to the menu of Explorer.
//!
//! It is written to the data folder before the registry is touched, and
//! switching off removes what it lists and nothing else. A record that
//! cannot be read is never replaced by an empty one: that would forget
//! what has to be undone.
//!
//! Reading is strict. A record that names any key other than those the
//! entries are made of is turned down as a whole, so a damaged or doctored
//! file can never point the app at another part of the registry.

use super::entries::{self, Entry, PARENTS};
use crate::json::{self, Object, Value};
use crate::storage::DataDir;

const FILE: &str = "explorer-menu.json";
const VERSION: u64 = 1;

/// What switching on wrote, or is about to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Record {
    /// The program the entries start.
    pub(super) program: String,
    /// The keys above the entries that were not there before, top first.
    pub(super) parents: Vec<String>,
    /// Every key that was written into with the values it got, in the
    /// order of writing.
    pub(super) entries: Vec<Entry>,
}

impl Record {
    /// Whether `key` is one that was written into.
    pub(super) fn lists(&self, key: &str) -> bool {
        self.entries.iter().any(|entry| entry.key == key)
    }

    /// Whether `parent` was made on the way, and so is ours to remove.
    pub(super) fn made(&self, parent: &str) -> bool {
        self.parents.iter().any(|made| made == parent)
    }

    fn to_json(&self) -> Value {
        let texts = |items: &[String]| -> Vec<Value> {
            items.iter().map(|item| item.as_str().into()).collect()
        };
        let entries: Vec<Value> = self.entries.iter().map(entry_to_json).collect();
        let mut record = Object::new();
        record.insert("version", VERSION);
        record.insert("program", self.program.as_str());
        record.insert("parents", texts(&self.parents));
        record.insert("keys", entries);
        Value::Object(record)
    }

    fn from_json(value: &Value) -> Option<Self> {
        if value.get("version")?.as_u64()? != VERSION {
            return None;
        }
        let parents: Vec<String> = value
            .get("parents")?
            .as_array()?
            .iter()
            .map(|parent| parent.as_str().map(str::to_owned))
            .collect::<Option<_>>()?;
        let entries: Vec<Entry> = value
            .get("keys")?
            .as_array()?
            .iter()
            .map(entry_from_json)
            .collect::<Option<_>>()?;
        let known = parents
            .iter()
            .all(|parent| PARENTS.contains(&parent.as_str()))
            && entries.iter().all(|entry| entries::is_ours(&entry.key));
        known.then_some(Self {
            program: value.get("program")?.as_str()?.to_owned(),
            parents,
            entries,
        })
    }
}

fn entry_to_json(entry: &Entry) -> Value {
    let values: Vec<Value> = entry
        .values
        .iter()
        .map(|(name, text)| {
            let mut value = Object::new();
            value.insert("name", name.as_str());
            value.insert("text", text.as_str());
            Value::Object(value)
        })
        .collect();
    let mut key = Object::new();
    key.insert("key", entry.key.as_str());
    key.insert("values", values);
    Value::Object(key)
}

fn entry_from_json(value: &Value) -> Option<Entry> {
    let pair = |value: &Value| {
        let name = value.get("name")?.as_str()?.to_owned();
        Some((name, value.get("text")?.as_str()?.to_owned()))
    };
    Some(Entry {
        key: value.get("key")?.as_str()?.to_owned(),
        values: value
            .get("values")?
            .as_array()?
            .iter()
            .map(pair)
            .collect::<Option<_>>()?,
    })
}

/// The record could not be read or written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RecordError;

/// Reads the record. No file means nothing was added.
pub(super) fn load(dir: &DataDir) -> Result<Option<Record>, RecordError> {
    match dir.read(FILE) {
        Ok(None) => Ok(None),
        Ok(Some(bytes)) => json::parse_bytes(&bytes)
            .ok()
            .and_then(|value| Record::from_json(&value))
            .map(Some)
            .ok_or(RecordError),
        Err(_) => Err(RecordError),
    }
}

pub(super) fn save(dir: &DataDir, record: &Record) -> Result<(), RecordError> {
    let text = json::to_pretty(&record.to_json()) + "\n";
    dir.write(FILE, text.as_bytes()).map_err(|_| RecordError)
}

/// Removes the record, once nothing it lists is left.
pub(super) fn forget(dir: &DataDir) -> Result<(), RecordError> {
    dir.remove(FILE).map(drop).map_err(|_| RecordError)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::testing::TestDir;
    use crate::strings::Lang;

    fn record() -> Record {
        Record {
            program: "C:\\Gebruikers\\Zo\u{eb}\\notch.exe".to_owned(),
            parents: vec![r"*\shell".to_owned()],
            entries: entries::plan("C:\\Gebruikers\\Zo\u{eb}\\notch.exe", Lang::Nl).unwrap(),
        }
    }

    #[test]
    fn a_record_reads_back_as_it_was_saved() {
        let dir = TestDir::new("menu-record");
        let data = dir.data_dir();
        assert_eq!(load(&data), Ok(None));

        save(&data, &record()).unwrap();
        assert_eq!(load(&data), Ok(Some(record())));
        assert_eq!(TestDir::names_in(data.root()), ["explorer-menu.json"]);

        forget(&data).unwrap();
        assert_eq!(load(&data), Ok(None));
        // Nothing left to forget is fine.
        assert_eq!(forget(&data), Ok(()));
    }

    #[test]
    fn a_record_that_cannot_be_understood_is_an_error_and_stays_where_it_is() {
        let dir = TestDir::new("menu-record-bad");
        let data = dir.data_dir();
        for bad in [
            "",
            "{",
            "[]",
            r#"{"version":2,"program":"x","parents":[],"keys":[]}"#,
            r#"{"version":1,"parents":[],"keys":[]}"#,
            r#"{"version":1,"program":"x","parents":"*","keys":[]}"#,
            r#"{"version":1,"program":"x","parents":[],"keys":[{"key":7,"values":[]}]}"#,
        ] {
            data.write(FILE, bad.as_bytes()).unwrap();
            assert_eq!(load(&data), Err(RecordError), "{bad}");
            assert_eq!(data.read(FILE).unwrap().unwrap(), bad.as_bytes());
        }
    }

    #[test]
    fn a_record_that_names_a_key_that_is_not_ours_is_turned_down() {
        let dir = TestDir::new("menu-record-foreign");
        let data = dir.data_dir();
        let ours = r#"{"version":1,"program":"x","parents":["*","*\\shell"],"keys":[{"key":"*\\shell\\Notch.Keep","values":[{"name":"","text":"t"}]}]}"#;
        data.write(FILE, ours.as_bytes()).unwrap();
        assert!(load(&data).unwrap().is_some());

        for (from, to) in [
            (
                r"*\\shell\\Notch.Keep",
                r"*\\shell\\Open with IntelliJ IDEA",
            ),
            (r"*\\shell\\Notch.Keep", r".txt"),
            (r"*\\shell\\Notch.Keep", r"*\\shell\\Notch.Keep\\..\\x"),
            (r#"["*","*\\shell"]"#, r#"["*","Directory"]"#),
            (r#"["*","*\\shell"]"#, r#"["*\\shell\\Notch.Keep"]"#),
        ] {
            let doctored = ours.replace(from, to);
            assert_ne!(doctored, ours);
            data.write(FILE, doctored.as_bytes()).unwrap();
            assert_eq!(load(&data), Err(RecordError), "{doctored}");
        }
    }
}
