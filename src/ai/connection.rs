//! What is remembered about the address for AI tools: whether it is on, its
//! port and its key. The key is sealed before it goes to the disk.

use crate::hex;
use crate::json::{self, Object, Value};
use crate::mcp::http::Key;
use crate::platform::protect;
use crate::storage::{DataDir, StorageError};

const FILE: &str = "ai-connection.json";
const VERSION: u64 = 1;
/// The longest sealed key that is read, in hexadecimal digits.
const MAX_SEALED_DIGITS: usize = 4 * 1024;

/// Why the address is there, or that it is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    /// For as long as a tool is linked to it.
    ForLinks,
    /// The user switched it on.
    Always,
}

impl Mode {
    const ALL: [Self; 3] = [Self::Off, Self::ForLinks, Self::Always];

    const fn code(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::ForLinks => "links",
            Self::Always => "always",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Connection {
    pub mode: Mode,
    /// The port that linked tools know.
    pub port: Option<u16>,
    pub key: Option<Key>,
}

impl Connection {
    /// Reads what was saved. Without a file, or with a damaged one, of which
    /// a copy is kept, the address is off.
    pub fn load(dir: &DataDir) -> Self {
        dir.load(FILE, Self::from_bytes).value
    }

    pub fn save(&self, dir: &DataDir) -> Result<(), StorageError> {
        let mut file = Object::new();
        file.insert("version", VERSION);
        file.insert("mode", self.mode.code());
        if let Some(port) = self.port {
            file.insert("port", u64::from(port));
        }
        // A key that cannot be sealed is not written down at all. It works
        // until the app ends, and the tools have to be linked again after.
        let sealed = self
            .key
            .as_ref()
            .and_then(|key| protect::seal(key.expose().as_bytes()).ok());
        if let Some(sealed) = sealed {
            file.insert("key", hex::encode(&sealed));
        }
        let text = json::to_pretty(&Value::Object(file)) + "\n";
        dir.write(FILE, text.as_bytes())
    }

    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let file = json::parse_bytes(bytes).ok()?;
        if file.get("version")?.as_u64()? != VERSION {
            return None;
        }
        let mode = file.get("mode")?.as_str()?;
        Some(Self {
            mode: Mode::ALL.into_iter().find(|known| known.code() == mode)?,
            port: file
                .get("port")
                .and_then(Value::as_u64)
                .and_then(|port| u16::try_from(port).ok())
                .filter(|port| *port != 0),
            // A key of another PC or another user does not open. The tools
            // that have it are linked again with a new one.
            key: file.get("key").and_then(Value::as_str).and_then(open),
        })
    }
}

/// A form in which the user can hand the connection to another tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Share {
    /// The address alone.
    Address,
    /// The command that adds it to Claude Code, for a copy of it that Notch
    /// does not find by itself.
    Command,
    /// The entry that most other tools take in their settings.
    Json,
}

impl Share {
    /// Whether the key is in it.
    pub const fn has_key(self) -> bool {
        !matches!(self, Self::Address)
    }

    pub fn text(self, url: &str, key: &Key) -> String {
        match self {
            Self::Address => url.to_owned(),
            Self::Command => format!(
                "claude mcp add --scope user --transport http notch {url} \
                 --header \"Authorization: {}\"",
                key.bearer()
            ),
            Self::Json => {
                let mut headers = Object::new();
                headers.insert("Authorization", key.bearer());
                let mut server = Object::new();
                server.insert("type", "http");
                server.insert("url", url);
                server.insert("headers", headers);
                let mut servers = Object::new();
                servers.insert("notch", server);
                let mut all = Object::new();
                all.insert("mcpServers", servers);
                json::to_pretty(&Value::Object(all))
            }
        }
    }
}

fn open(sealed: &str) -> Option<Key> {
    let plain = protect::open(&hex::decode(sealed, MAX_SEALED_DIGITS)?).ok()?;
    Key::from_text(std::str::from_utf8(&plain).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::testing::TestDir;

    #[test]
    fn it_comes_back_as_it_was_saved_and_the_key_is_sealed() {
        let dir = TestDir::new("ai-connection");
        assert_eq!(Connection::load(&dir.data_dir()), Connection::default());
        for mode in Mode::ALL {
            let connection = Connection {
                mode,
                port: Some(47_601),
                key: Some(Key::random().unwrap()),
            };
            connection.save(&dir.data_dir()).unwrap();
            assert_eq!(Connection::load(&dir.data_dir()), connection);
            let text = dir.data_dir().read(FILE).unwrap().unwrap();
            let text = String::from_utf8(text).unwrap();
            assert!(!text.contains(connection.key.unwrap().expose()));
        }
    }

    #[test]
    fn a_damaged_file_means_off_and_is_kept_aside() {
        for bad in [
            "",
            "{}",
            r#"{"version":2,"mode":"always"}"#,
            r#"{"version":1,"mode":"on"}"#,
        ] {
            let dir = TestDir::new("ai-connection-bad");
            dir.data_dir().write(FILE, bad.as_bytes()).unwrap();
            assert_eq!(Connection::load(&dir.data_dir()), Connection::default());
            assert!(
                dir.path()
                    .join("data")
                    .join(format!("{FILE}.bad-1"))
                    .exists()
            );
        }
    }

    #[test]
    fn other_tools_get_the_address_a_command_or_an_entry() {
        let key = Key::from_text(&"5a".repeat(32)).unwrap();
        let url = "http://127.0.0.1:47600/mcp";
        assert_eq!(Share::Address.text(url, &key), url);
        assert!(!Share::Address.has_key());
        assert_eq!(
            Share::Command.text(url, &key),
            format!(
                "claude mcp add --scope user --transport http notch {url} --header \"Authorization: Bearer {}\"",
                key.expose()
            )
        );
        let entry = json::parse(&Share::Json.text(url, &key)).unwrap();
        let notch = entry.lookup("mcpServers.notch").unwrap();
        assert_eq!(notch.get("url").and_then(Value::as_str), Some(url));
        let sent = notch.lookup("headers.Authorization").unwrap();
        assert_eq!(sent.as_str(), Some(key.bearer().as_str()));
        assert!(Share::Command.has_key() && Share::Json.has_key());
    }

    #[test]
    fn a_port_or_key_that_makes_no_sense_is_left_out() {
        for bad in [
            r#"{"version":1,"mode":"always","port":0,"key":"00ff"}"#,
            r#"{"version":1,"mode":"always","port":70000,"key":7}"#,
            r#"{"version":1,"mode":"always"}"#,
        ] {
            let connection = Connection::from_bytes(bad.as_bytes()).unwrap();
            assert_eq!(connection.mode, Mode::Always);
            assert_eq!((connection.port, connection.key), (None, None));
        }
    }
}
