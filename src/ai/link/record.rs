//! The record of what linking added to other programs' files.
//!
//! Unlinking removes what is written down here and nothing else, so the
//! record is kept in the data folder for as long as a link stands. A
//! record that cannot be read is never replaced by an empty one: that
//! would forget what has to be undone.

use crate::ai::Tool;
use crate::json::patch::Undo;
use crate::json::{self, Object, Value};
use crate::storage::DataDir;

const FILE: &str = "ai-links.json";
const VERSION: u64 = 1;

/// What was added to one file.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Added {
    /// Entries in a JSON file.
    Json(Undo),
    /// Pieces of text in a TOML file, exactly as they went in.
    Toml(Vec<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct FileRecord {
    pub(super) path: String,
    pub(super) added: Added,
}

/// Every link that stands, by tool.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Records(Vec<(Tool, Vec<FileRecord>)>);

impl Records {
    pub(super) fn of(&self, tool: Tool) -> Option<&[FileRecord]> {
        self.0
            .iter()
            .find(|(linked, _)| *linked == tool)
            .map(|(_, files)| files.as_slice())
    }

    /// Sets what is recorded for a tool. No files means no link.
    pub(super) fn set(&mut self, tool: Tool, files: Vec<FileRecord>) {
        self.0.retain(|(linked, _)| *linked != tool);
        if !files.is_empty() {
            self.0.push((tool, files));
        }
    }

    fn to_json(&self) -> Value {
        let mut links = Object::new();
        for (tool, files) in &self.0 {
            let files: Vec<Value> = files.iter().map(file_to_json).collect();
            links.insert(tool.code(), files);
        }
        let mut record = Object::new();
        record.insert("version", VERSION);
        record.insert("links", links);
        Value::Object(record)
    }

    fn from_json(value: &Value) -> Option<Self> {
        if value.get("version")?.as_u64()? != VERSION {
            return None;
        }
        let mut records = Self::default();
        for (code, files) in value.get("links")?.as_object()?.iter() {
            let files = files.as_array()?.iter().map(file_from_json);
            records.set(Tool::from_code(code)?, files.collect::<Option<_>>()?);
        }
        Some(records)
    }
}

fn file_to_json(file: &FileRecord) -> Value {
    let mut entry = Object::new();
    entry.insert("path", file.path.as_str());
    match &file.added {
        Added::Json(undo) => entry.insert("json", undo.to_json()),
        Added::Toml(pieces) => {
            let pieces: Vec<Value> = pieces.iter().map(|piece| piece.as_str().into()).collect();
            entry.insert("toml", pieces)
        }
    };
    Value::Object(entry)
}

fn file_from_json(value: &Value) -> Option<FileRecord> {
    let added = match (value.get("json"), value.get("toml")) {
        (Some(undo), None) => Added::Json(Undo::from_json(undo)?),
        (None, Some(pieces)) => Added::Toml(
            pieces
                .as_array()?
                .iter()
                .map(|piece| piece.as_str().map(str::to_owned))
                .collect::<Option<_>>()?,
        ),
        _ => return None,
    };
    Some(FileRecord {
        path: value.get("path")?.as_str()?.to_owned(),
        added,
    })
}

/// The record could not be read or written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RecordError;

/// Reads the records. No file means no links.
pub(super) fn load(dir: &DataDir) -> Result<Records, RecordError> {
    match dir.read(FILE) {
        Ok(None) => Ok(Records::default()),
        Ok(Some(bytes)) => json::parse_bytes(&bytes)
            .ok()
            .and_then(|value| Records::from_json(&value))
            .ok_or(RecordError),
        Err(_) => Err(RecordError),
    }
}

pub(super) fn save(dir: &DataDir, records: &Records) -> Result<(), RecordError> {
    let text = json::to_pretty(&records.to_json()) + "\n";
    dir.write(FILE, text.as_bytes()).map_err(|_| RecordError)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::patch::{self, Addition};
    use crate::storage::testing::TestDir;

    fn undo() -> Undo {
        let mut settings = Value::Object(Object::new());
        let additions = [
            Addition::key(&["mcpServers"], "notch", "x"),
            Addition::item(&["hooks", "Stop"], 7_u32),
        ];
        patch::apply(&mut settings, &additions).unwrap()
    }

    fn records() -> Records {
        let mut records = Records::default();
        records.set(
            Tool::ClaudeCode,
            vec![
                FileRecord {
                    path: r"C:\Users\someone\.claude.json".to_owned(),
                    added: Added::Json(undo()),
                },
                FileRecord {
                    path: r"C:\Users\someone\.claude\settings.json".to_owned(),
                    added: Added::Json(Undo::default()),
                },
            ],
        );
        records.set(
            Tool::Codex,
            vec![FileRecord {
                path: r"C:\Users\someone\.codex\config.toml".to_owned(),
                added: Added::Toml(vec![
                    "a = 1\r\n".to_owned(),
                    "\n[t]\n\"q\" = '\u{e9}'\n".to_owned(),
                ]),
            }],
        );
        records
    }

    #[test]
    fn records_come_back_exactly_as_they_were_saved() {
        let dir = TestDir::new("link-record-round-trip");
        assert_eq!(load(&dir.data_dir()), Ok(Records::default()));
        save(&dir.data_dir(), &records()).unwrap();
        let loaded = load(&dir.data_dir()).unwrap();
        assert_eq!(loaded, records());
        assert_eq!(loaded.of(Tool::ClaudeCode).map(<[_]>::len), Some(2));
        assert_eq!(loaded.of(Tool::ClaudeDesktop), None);
    }

    #[test]
    fn setting_no_files_takes_the_link_away() {
        let mut records = records();
        records.set(Tool::Codex, Vec::new());
        assert_eq!(records.of(Tool::Codex), None);
        assert!(records.of(Tool::ClaudeCode).is_some());
        records.set(Tool::ClaudeCode, Vec::new());
        assert_eq!(records, Records::default());
    }

    #[test]
    fn a_record_that_cannot_be_trusted_is_an_error_and_stays_on_disk() {
        let dir = TestDir::new("link-record-damaged");
        let good = json::to_compact(&records().to_json());
        for damaged in [
            String::new(),
            "not json".to_owned(),
            "[]".to_owned(),
            "{}".to_owned(),
            r#"{"version":2,"links":{}}"#.to_owned(),
            r#"{"version":1}"#.to_owned(),
            r#"{"version":1,"links":[]}"#.to_owned(),
            r#"{"version":1,"links":{"cursor":[]}}"#.to_owned(),
            r#"{"version":1,"links":{"codex":[{"path":"x"}]}}"#.to_owned(),
            r#"{"version":1,"links":{"codex":[{"path":7,"toml":[]}]}}"#.to_owned(),
            r#"{"version":1,"links":{"codex":[{"path":"x","toml":[1]}]}}"#.to_owned(),
            r#"{"version":1,"links":{"codex":[{"path":"x","toml":[],"json":{"added":[]}}]}}"#
                .to_owned(),
            r#"{"version":1,"links":{"codex":[{"path":"x","json":{"added":[{}]}}]}}"#.to_owned(),
            good[..good.len() - 1].to_owned(),
        ] {
            dir.data_dir().write(FILE, damaged.as_bytes()).unwrap();
            assert_eq!(load(&dir.data_dir()), Err(RecordError), "{damaged}");
            assert_eq!(
                dir.data_dir().read(FILE).unwrap().unwrap(),
                damaged.as_bytes()
            );
        }
    }
}
