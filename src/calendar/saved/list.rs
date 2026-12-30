//! The file that lists the calendars subscribed to.

use crate::calendar::limits::{MAX_CALENDARS, MAX_TITLE_CHARS};
use crate::json::{self, Object, Value};

/// The layout of the file. A file with a higher number comes from a newer
/// version of the app and is not guessed at.
const VERSION: u32 = 1;
/// The longest sealed link that is read, in hexadecimal digits. A link is
/// at most a few thousand bytes and its seal a few hundred more.
const MAX_SEALED_DIGITS: usize = 16 * 1024;

/// One calendar as the file has it.
pub(super) struct Listed {
    pub id: u32,
    pub name: String,
    pub colour: u8,
    /// The link, sealed. Without one the calendar cannot be refreshed.
    pub sealed: Option<Vec<u8>>,
}

#[derive(Default)]
pub(super) struct List {
    /// The number the next event of the user's own gets.
    pub serial: u64,
    pub calendars: Vec<Listed>,
}

pub(super) fn write(serial: u64, calendars: &[Listed]) -> String {
    let listed = calendars.iter().map(|calendar| {
        let mut entry = Object::new();
        entry.insert("id", calendar.id);
        entry.insert("name", calendar.name.as_str());
        entry.insert("colour", u32::from(calendar.colour));
        if let Some(sealed) = &calendar.sealed {
            entry.insert("link", hex(sealed));
        }
        Value::from(entry)
    });
    let mut file = Object::new();
    file.insert("version", VERSION);
    file.insert("serial", serial);
    file.insert("calendars", listed.collect::<Vec<Value>>());
    let mut text = json::to_pretty(&Value::from(file));
    text.push('\n');
    text
}

/// What the file holds, or `None` when it is not this kind of file. An
/// entry that makes no sense is left out; the others are kept.
pub(super) fn read(bytes: &[u8]) -> Option<List> {
    let file = json::parse_bytes(bytes).ok()?;
    let version = file.get("version")?.as_u64()?;
    if version == 0 || version > u64::from(VERSION) {
        return None;
    }
    let mut calendars: Vec<Listed> = Vec::new();
    for entry in file.get("calendars")?.as_array()? {
        let known = |id: u32| calendars.iter().any(|calendar| calendar.id == id);
        if let Some(calendar) = listed(entry)
            && calendars.len() < MAX_CALENDARS
            && !known(calendar.id)
        {
            calendars.push(calendar);
        }
    }
    Some(List {
        serial: file.get("serial").and_then(Value::as_u64).unwrap_or(0),
        calendars,
    })
}

fn listed(entry: &Value) -> Option<Listed> {
    let id = u32::try_from(entry.get("id")?.as_u64()?).ok()?;
    let name = entry
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let colour = entry.get("colour").and_then(Value::as_u64);
    // A link that is there but unreadable stays there as one that will
    // not open, so the user hears that it is lost.
    let sealed = entry
        .get("link")
        .map(|link| link.as_str().and_then(unhex).unwrap_or_default());
    Some(Listed {
        id: (id > 0).then_some(id)?,
        name: name
            .trim()
            .chars()
            .filter(|character| !character.is_control())
            .take(MAX_TITLE_CHARS)
            .collect(),
        colour: colour
            .and_then(|colour| u8::try_from(colour).ok())
            .unwrap_or(0),
        sealed,
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(digits: &str) -> Option<Vec<u8>> {
    // Checked here, because the parser of numbers would take a sign too.
    let all_digits = digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    if digits.len() > MAX_SEALED_DIGITS || digits.len() % 2 != 0 || !all_digits {
        return None;
    }
    (0..digits.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&digits[at..at + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_come_back_from_their_digits() {
        let bytes: Vec<u8> = (0..=255).collect();
        assert_eq!(unhex(&hex(&bytes)), Some(bytes));
        assert_eq!(hex(&[0, 15, 16, 255]), "000f10ff");
        assert_eq!(unhex(""), Some(Vec::new()));
        for bad in ["0", "0g", "+1", "\u{e9}", "0x10"] {
            assert_eq!(unhex(bad), None, "{bad}");
        }
        assert_eq!(unhex(&"00".repeat(MAX_SEALED_DIGITS)), None);
    }

    #[test]
    fn entries_that_make_no_sense_are_left_out() {
        let text = r#"{"version":1,"serial":7,"calendars":[
            {"id":1,"name":"  Werk\n ","colour":2,"link":"00ff"},
            {"id":1,"name":"Dubbel"},
            {"id":0,"name":"Nul"},
            {"id":-3},
            {"name":"Zonder nummer"},
            "geen object",
            {"id":2,"colour":999,"link":"niet hex"},
            {"id":3,"link":5}
        ]}"#;
        let list = read(text.as_bytes()).unwrap();
        assert_eq!(list.serial, 7);
        let ids: Vec<u32> = list.calendars.iter().map(|calendar| calendar.id).collect();
        assert_eq!(ids, [1, 2, 3]);
        assert_eq!(list.calendars[0].name, "Werk");
        assert_eq!(list.calendars[0].colour, 2);
        assert_eq!(list.calendars[0].sealed, Some(vec![0, 255]));
        assert_eq!(list.calendars[1].name, "");
        assert_eq!(list.calendars[1].colour, 0);
        assert_eq!(list.calendars[1].sealed, Some(Vec::new()));
        assert_eq!(list.calendars[2].sealed, Some(Vec::new()));
    }

    #[test]
    fn other_files_are_not_a_list() {
        let not_lists = [
            "",
            "[]",
            "{}",
            "not json",
            r#"{"version":1}"#,
            r#"{"version":1,"calendars":{}}"#,
            r#"{"calendars":[]}"#,
            r#"{"version":0,"calendars":[]}"#,
            r#"{"version":2,"calendars":[]}"#,
            r#"{"version":"1","calendars":[]}"#,
        ];
        for text in not_lists {
            assert!(read(text.as_bytes()).is_none(), "{text}");
        }
        assert!(read(br#"{"version":1,"calendars":[]}"#).is_some());
    }

    #[test]
    fn no_more_calendars_are_read_than_the_store_takes() {
        let entries: Vec<String> = (1..=MAX_CALENDARS + 5)
            .map(|id| format!(r#"{{"id":{id}}}"#))
            .collect();
        let text = format!(r#"{{"version":1,"calendars":[{}]}}"#, entries.join(","));
        assert_eq!(
            read(text.as_bytes()).unwrap().calendars.len(),
            MAX_CALENDARS
        );
    }
}
