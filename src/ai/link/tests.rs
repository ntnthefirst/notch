//! Every file these tests touch is a made-up one under `target/`. Nothing
//! here asks where the real settings of any tool are.

mod address;
mod codex;
mod records;

use std::fs;
use std::path::PathBuf;

use super::*;
use crate::json::{self, Value};
use crate::storage::testing::TestDir;

const NOW: u64 = 1_798_632_000;
const STAMP: &str = "20261230-120000";
const EXE: &str = r"C:\Program Files\Notch\notch.exe";

const CLAUDE_JSON: &str = "{\n  \"numStartups\": 12,\n  \"theme\": \"dark\",\n  \"mcpServers\": {\n    \"docs\": {\n      \"command\": \"docs-server\",\n      \"args\": []\n    }\n  },\n  \"projects\": {\n    \"C:/code/notch\": {\n      \"cost\": 1.50\n    }\n  }\n}\n";
const SETTINGS_JSON: &str = "{\n  \"permissions\": {\n    \"allow\": [\n      \"Bash(cargo test:*)\"\n    ]\n  },\n  \"hooks\": {\n    \"Stop\": [\n      {\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"my-own-hook\"\n          }\n        ]\n      }\n    ]\n  },\n  \"model\": \"opus\"\n}\n";

/// A made-up user profile with the settings of every tool in it.
struct Fixture {
    dir: TestDir,
    roots: Roots,
}

impl Fixture {
    fn new(label: &str) -> Self {
        let dir = TestDir::new(label);
        let home = dir.path().join("home");
        let roaming = home.join("AppData").join("Roaming");
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::create_dir_all(home.join(".codex")).unwrap();
        fs::create_dir_all(roaming.join("Claude")).unwrap();
        fs::write(home.join(".claude.json"), CLAUDE_JSON).unwrap();
        fs::write(home.join(".claude").join("settings.json"), SETTINGS_JSON).unwrap();
        let roots = Roots {
            home: Some(home),
            roaming: Some(roaming),
            claude_config_dir: None,
            codex_home: None,
        };
        Self { dir, roots }
    }

    fn places(&self, tool: Tool) -> Places {
        let places = places(tool, &self.roots).unwrap();
        assert!(places.servers.starts_with(self.dir.path()));
        places
    }

    fn records(&self) -> DataDir {
        self.dir.data_dir()
    }

    fn link(&self, tool: Tool) -> Result<Linked, LinkError> {
        link(
            tool,
            &self.places(tool),
            Path::new(EXE),
            None,
            &self.records(),
            NOW,
        )
    }

    fn link_to(&self, tool: Tool, address: &Address<'_>) -> Result<Linked, LinkError> {
        let (places, records) = (self.places(tool), self.records());
        link(tool, &places, Path::new(EXE), Some(address), &records, NOW)
    }

    fn unlink(&self, tool: Tool) -> Result<Unlinked, LinkError> {
        unlink(tool, &self.records(), NOW + 60)
    }

    fn servers(&self, tool: Tool) -> PathBuf {
        self.places(tool).servers
    }

    fn hooks(&self) -> PathBuf {
        self.places(Tool::ClaudeCode).hooks.unwrap()
    }

    fn names_beside(&self, file: &Path) -> Vec<String> {
        TestDir::names_in(file.parent().unwrap())
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn parsed(path: &Path) -> Value {
    json::parse(&read(path)).unwrap()
}

#[test]
fn linking_claude_code_adds_the_server_and_the_hooks_and_nothing_else() {
    let fixture = Fixture::new("link-claude-code");
    assert!(!is_linked(Tool::ClaudeCode, &fixture.records()));
    assert_eq!(fixture.link(Tool::ClaudeCode), Ok(Linked::Full));
    assert!(is_linked(Tool::ClaudeCode, &fixture.records()));

    let servers = parsed(&fixture.servers(Tool::ClaudeCode));
    assert_eq!(
        json::to_compact(servers.lookup("mcpServers.notch").unwrap()),
        r#"{"type":"stdio","command":"C:\\Program Files\\Notch\\notch.exe","args":["--mcp"]}"#
    );
    // Everything that was there is still there, in its order.
    let keys: Vec<&str> = servers.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["numStartups", "theme", "mcpServers", "projects"]);
    assert_eq!(
        read(&fixture.servers(Tool::ClaudeCode)).replace(
            ",\n    \"notch\": {\n      \"type\": \"stdio\",\n      \"command\": \"C:\\\\Program Files\\\\Notch\\\\notch.exe\",\n      \"args\": [\n        \"--mcp\"\n      ]\n    }",
            ""
        ),
        CLAUDE_JSON
    );

    let settings = parsed(&fixture.hooks());
    let events: Vec<&str> = settings
        .get("hooks")
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        .collect();
    assert_eq!(
        events,
        [
            "Stop",
            "SessionStart",
            "UserPromptSubmit",
            "PreToolUse",
            "PostToolUse",
            "Notification",
            "SessionEnd"
        ]
    );
    assert_eq!(
        json::to_compact(settings.lookup("hooks.Notification.0").unwrap()),
        r#"{"hooks":[{"type":"command","command":"C:\\Program Files\\Notch\\notch.exe","args":["--hook","notification"],"timeout":5}]}"#
    );
    // The user's own hook is still first; ours comes after it.
    assert_eq!(
        settings
            .lookup("hooks.Stop.0.hooks.0.command")
            .and_then(Value::as_str),
        Some("my-own-hook")
    );
    assert_eq!(
        json::to_compact(settings.lookup("hooks.Stop.1.hooks.0.args").unwrap()),
        r#"["--hook","stop"]"#
    );
    assert_eq!(settings.get("model").and_then(Value::as_str), Some("opus"));
}

#[test]
fn every_changed_file_was_copied_aside_first() {
    let fixture = Fixture::new("link-backups");
    fixture.link(Tool::ClaudeCode).unwrap();
    let servers = fixture.servers(Tool::ClaudeCode);
    let backup = servers.with_file_name(format!(".claude.json.notch-backup-{STAMP}"));
    assert_eq!(read(&backup), CLAUDE_JSON);
    let backup = fixture
        .hooks()
        .with_file_name(format!("settings.json.notch-backup-{STAMP}"));
    assert_eq!(read(&backup), SETTINGS_JSON);

    // Unlinking makes copies too, and replaces none.
    fixture.unlink(Tool::ClaudeCode).unwrap();
    assert_eq!(
        fixture.names_beside(&fixture.hooks()),
        [
            "settings.json".to_owned(),
            format!("settings.json.notch-backup-{STAMP}"),
            "settings.json.notch-backup-20261230-120100".to_owned(),
        ]
    );
    assert_eq!(read(&backup), SETTINGS_JSON);
}

#[test]
fn unlinking_keeps_a_layout_the_app_would_not_write_itself() {
    let dir = TestDir::new("link-own-layout");
    let folder = dir.path().join("roaming").join("Claude");
    fs::create_dir_all(&folder).unwrap();
    let settings = folder.join("claude_desktop_config.json");
    let original = "{\n    \"a\": [1,2],\n\t\"mcpServers\":{}}";
    fs::write(&settings, original).unwrap();
    let roots = Roots::below(dir.path());
    let places = places(Tool::ClaudeDesktop, &roots).unwrap();
    let records = dir.data_dir();
    let exe = dir.path().join("notch.exe");
    link(Tool::ClaudeDesktop, &places, &exe, None, &records, 1_000).unwrap();
    assert_eq!(linked(Tool::ClaudeDesktop, &records), Some(Linked::Full));
    unlink(Tool::ClaudeDesktop, &records, 2_000).unwrap();
    assert_eq!(fs::read_to_string(&settings).unwrap(), original);
    assert_eq!(linked(Tool::ClaudeDesktop, &records), None);
}

#[test]
fn unlinking_puts_the_files_back_exactly_as_they_were() {
    let fixture = Fixture::new("link-round-trip");
    fixture.link(Tool::ClaudeCode).unwrap();
    assert_eq!(fixture.unlink(Tool::ClaudeCode), Ok(Unlinked::Done));
    assert_eq!(read(&fixture.servers(Tool::ClaudeCode)), CLAUDE_JSON);
    assert_eq!(read(&fixture.hooks()), SETTINGS_JSON);
    assert!(!is_linked(Tool::ClaudeCode, &fixture.records()));
    assert_eq!(fixture.unlink(Tool::ClaudeCode), Ok(Unlinked::Nothing));
    // And it can be linked again.
    assert_eq!(fixture.link(Tool::ClaudeCode), Ok(Linked::Full));
}

#[test]
fn a_tool_that_is_not_there_is_reported_and_nothing_is_made() {
    let fixture = Fixture::new("link-missing");
    let home = fixture.roots.home.clone().unwrap();
    fs::remove_file(home.join(".claude.json")).unwrap();
    fs::remove_dir(home.join(".codex")).unwrap();
    fs::remove_dir(home.join("AppData").join("Roaming").join("Claude")).unwrap();
    for tool in Tool::ALL {
        assert_eq!(fixture.link(tool), Err(LinkError::Missing));
        assert!(!is_linked(tool, &fixture.records()));
    }
    assert_eq!(TestDir::names_in(&home), [".claude", "AppData"]);
    assert_eq!(read(&fixture.hooks()), SETTINGS_JSON);
    assert!(!fixture.dir.path().join("data").exists());
}

#[test]
fn linking_twice_changes_nothing_the_second_time() {
    let fixture = Fixture::new("link-twice");
    fixture.link(Tool::ClaudeCode).unwrap();
    let after_first = read(&fixture.servers(Tool::ClaudeCode));
    assert_eq!(
        fixture.link(Tool::ClaudeCode),
        Err(LinkError::AlreadyLinked)
    );
    assert_eq!(read(&fixture.servers(Tool::ClaudeCode)), after_first);
    assert_eq!(fixture.names_beside(&fixture.hooks()).len(), 2);
}

#[test]
fn an_entry_named_notch_that_is_not_ours_is_left_alone() {
    for theirs in [
        r#"{"command":"something-else"}"#,
        // Even the very entry we would add: nothing says it is ours.
        r#"{"type":"stdio","command":"C:\\Program Files\\Notch\\notch.exe","args":["--mcp"]}"#,
    ] {
        let fixture = Fixture::new("link-occupied");
        let servers = fixture.servers(Tool::ClaudeCode);
        let content = format!("{{\"mcpServers\":{{\"notch\":{theirs}}}}}");
        fs::write(&servers, &content).unwrap();
        assert_eq!(fixture.link(Tool::ClaudeCode), Err(LinkError::Occupied));
        assert_eq!(read(&servers), content);
        assert_eq!(read(&fixture.hooks()), SETTINGS_JSON);
        assert!(!is_linked(Tool::ClaudeCode, &fixture.records()));
        assert_eq!(TestDir::names_in(servers.parent().unwrap()).len(), 4);
    }
}

#[test]
fn settings_that_are_not_understood_are_not_rewritten() {
    for content in [
        "// mine\n{}",
        "{\"mcpServers\": []}",
        "[]",
        "{\"a\":1,\"a\":2}",
        "\u{0}",
    ] {
        let fixture = Fixture::new("link-unreadable");
        let servers = fixture.servers(Tool::ClaudeCode);
        fs::write(&servers, content).unwrap();
        assert_eq!(fixture.link(Tool::ClaudeCode), Err(LinkError::Unreadable));
        assert_eq!(read(&servers), content);
        assert_eq!(read(&fixture.hooks()), SETTINGS_JSON);
    }
}

#[test]
fn hooks_that_cannot_be_added_do_not_stop_the_link() {
    for content in [
        "// mine\n{}",
        "{\"hooks\": \"none\"}",
        "{\"hooks\": {\"Stop\": {}}}",
    ] {
        let fixture = Fixture::new("link-without-hooks");
        fs::write(fixture.hooks(), content).unwrap();
        assert_eq!(fixture.link(Tool::ClaudeCode), Ok(Linked::WithoutHooks));
        assert_eq!(read(&fixture.hooks()), content);
        assert!(
            parsed(&fixture.servers(Tool::ClaudeCode))
                .lookup("mcpServers.notch")
                .is_some()
        );
        assert_eq!(fixture.unlink(Tool::ClaudeCode), Ok(Unlinked::Done));
        assert_eq!(read(&fixture.servers(Tool::ClaudeCode)), CLAUDE_JSON);
        assert_eq!(read(&fixture.hooks()), content);
    }

    // No settings folder at all: nothing is made up for it.
    let fixture = Fixture::new("link-without-hooks");
    let folder = fixture.hooks().parent().unwrap().to_owned();
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!(fixture.link(Tool::ClaudeCode), Ok(Linked::WithoutHooks));
    assert!(!folder.exists());
}

#[test]
fn a_settings_file_that_is_not_there_yet_is_made_and_never_deleted() {
    let fixture = Fixture::new("link-new-file");
    fs::remove_file(fixture.hooks()).unwrap();
    assert_eq!(fixture.link(Tool::ClaudeCode), Ok(Linked::Full));
    assert!(parsed(&fixture.hooks()).lookup("hooks.Stop.0").is_some());
    assert_eq!(fixture.unlink(Tool::ClaudeCode), Ok(Unlinked::Done));
    assert_eq!(read(&fixture.hooks()), "{}\n");

    // The desktop app starts without a settings file.
    assert_eq!(fixture.link(Tool::ClaudeDesktop), Ok(Linked::Full));
    let desktop = fixture.servers(Tool::ClaudeDesktop);
    assert_eq!(
        read(&desktop),
        "{\n  \"mcpServers\": {\n    \"notch\": {\n      \"command\": \"C:\\\\Program Files\\\\Notch\\\\notch.exe\",\n      \"args\": [\n        \"--mcp\"\n      ]\n    }\n  }\n}\n"
    );
    assert_eq!(fixture.unlink(Tool::ClaudeDesktop), Ok(Unlinked::Done));
    assert_eq!(read(&desktop), "{}\n");
}

#[test]
fn what_the_user_changed_after_linking_stays_theirs() {
    let fixture = Fixture::new("link-edited");
    fixture.link(Tool::ClaudeCode).unwrap();
    let servers = fixture.servers(Tool::ClaudeCode);
    let edited = read(&servers)
        .replace("\"--mcp\"", "\"--mcp\",\n        \"--verbose\"")
        .replace("\"theme\": \"dark\"", "\"theme\": \"light\"");
    fs::write(&servers, &edited).unwrap();
    let settings = read(&fixture.hooks()).replace("\"opus\"", "\"sonnet\"");
    fs::write(fixture.hooks(), &settings).unwrap();

    assert_eq!(fixture.unlink(Tool::ClaudeCode), Ok(Unlinked::Partly));
    // The entry they edited is theirs now; the untouched hooks are gone.
    assert_eq!(read(&servers), edited);
    assert_eq!(
        read(&fixture.hooks()),
        SETTINGS_JSON.replace("\"opus\"", "\"sonnet\"")
    );
    assert!(!is_linked(Tool::ClaudeCode, &fixture.records()));
}

#[test]
fn a_file_that_is_gone_or_broken_at_unlink_is_not_made_worse() {
    let fixture = Fixture::new("link-broken-later");
    fixture.link(Tool::ClaudeCode).unwrap();
    let servers = fixture.servers(Tool::ClaudeCode);
    let linked = read(&servers);
    fs::write(&servers, "{ broken").unwrap();
    fs::remove_file(fixture.hooks()).unwrap();

    assert_eq!(fixture.unlink(Tool::ClaudeCode), Err(LinkError::Unreadable));
    assert_eq!(read(&servers), "{ broken");
    assert!(!fixture.hooks().exists());
    // The link still stands on record, so it can be undone once the file
    // is whole again.
    assert!(is_linked(Tool::ClaudeCode, &fixture.records()));
    fs::write(&servers, &linked).unwrap();
    assert_eq!(fixture.unlink(Tool::ClaudeCode), Ok(Unlinked::Done));
    assert_eq!(read(&servers), CLAUDE_JSON);
}
