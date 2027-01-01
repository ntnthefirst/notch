//! Links to the address the running app serves itself.

use super::*;
use crate::mcp::http::Key;

const URL: &str = "http://127.0.0.1:47600/mcp";

fn key(digits: &str) -> Key {
    Key::from_text(&digits.repeat(32)).unwrap()
}

#[test]
fn claude_code_gets_the_address_and_the_key() {
    let fixture = Fixture::new("link-address-claude");
    let key = key("5a");
    let address = Address {
        url: URL,
        key: &key,
    };
    assert_eq!(
        fixture.link_to(Tool::ClaudeCode, &address),
        Ok(Linked::Full)
    );
    let servers = fixture.servers(Tool::ClaudeCode);
    let entry = format!(
        ",\n    \"notch\": {{\n      \"type\": \"http\",\n      \"url\": \"{URL}\",\n      \"headers\": {{\n        \"Authorization\": \"Bearer {}\"\n      }},\n      \"timeout\": 960000\n    }}",
        key.expose()
    );
    assert_eq!(read(&servers).replace(&entry, ""), CLAUDE_JSON);
    // The hooks still start the program: they have to work at once.
    let hooks = read(&fixture.hooks());
    assert!(hooks.contains("--hook") && !hooks.contains(key.expose()));

    assert_eq!(fixture.unlink(Tool::ClaudeCode), Ok(Unlinked::Done));
    assert_eq!(read(&servers), CLAUDE_JSON);
    assert_eq!(read(&fixture.hooks()), SETTINGS_JSON);
}

#[test]
fn codex_gets_the_address_and_the_key() {
    let fixture = Fixture::new("link-address-codex");
    let file = fixture.servers(Tool::Codex);
    for config in ["model = \"gpt-5\"\r\n\r\n[a]\r\nb = 1\r\n", "a = 1", ""] {
        fs::write(&file, config).unwrap();
        let key = key("5a");
        let address = Address {
            url: URL,
            key: &key,
        };
        assert_eq!(fixture.link_to(Tool::Codex, &address), Ok(Linked::Full));
        let block = format!(
            "[mcp_servers.notch]\nurl = \"{URL}\"\nhttp_headers = {{ \"Authorization\" = \"Bearer {}\" }}\ntool_timeout_sec = 960\n",
            key.expose()
        );
        assert!(read(&file).replace("\r\n", "\n").contains(&block));
        assert_eq!(fixture.unlink(Tool::Codex), Ok(Unlinked::Done));
        assert_eq!(read(&file), config);
    }
}

#[test]
fn claude_desktop_only_starts_programs() {
    let fixture = Fixture::new("link-address-desktop");
    let key = key("5a");
    let address = Address {
        url: URL,
        key: &key,
    };
    assert!(!takes_address(Tool::ClaudeDesktop));
    fixture.link_to(Tool::ClaudeDesktop, &address).unwrap();
    let settings = read(&fixture.servers(Tool::ClaudeDesktop));
    assert!(settings.contains("--mcp") && !settings.contains(key.expose()));
    let records = fixture.records();
    assert_eq!(
        route(Tool::ClaudeDesktop, &records, Some(&address)),
        Some(Route::Program)
    );
}

#[test]
fn the_key_is_not_in_the_record_of_the_app() {
    let fixture = Fixture::new("link-address-record");
    let key = key("5a");
    let address = Address {
        url: URL,
        key: &key,
    };
    for tool in [Tool::ClaudeCode, Tool::Codex] {
        fixture.link_to(tool, &address).unwrap();
    }
    let record = fixture.records().read("ai-links.json").unwrap().unwrap();
    let record = String::from_utf8(record).unwrap();
    assert!(!record.contains(key.expose()) && !record.contains("Bearer"));
    assert_eq!(format!("{address:?}").matches(key.expose()).count(), 0);
}

#[test]
fn a_link_with_another_port_or_key_is_an_old_one() {
    let fixture = Fixture::new("link-address-old");
    let (first, second) = (key("5a"), key("a5"));
    let at = |url, key| Address { url, key };
    let now = at(URL, &first);
    let other_port = at("http://127.0.0.1:47601/mcp", &first);
    let other_key = at(URL, &second);
    for tool in [Tool::ClaudeCode, Tool::Codex] {
        let records = fixture.records();
        assert_eq!(route(tool, &records, Some(&now)), None);
        fixture.link_to(tool, &now).unwrap();
        assert_eq!(route(tool, &records, Some(&now)), Some(Route::Address));
        for old in [Some(&other_port), Some(&other_key), None] {
            assert_eq!(route(tool, &records, old), Some(Route::OldAddress));
        }
    }
}

#[test]
fn a_link_that_starts_a_program_can_move_to_the_address() {
    let fixture = Fixture::new("link-address-move");
    let config = "a = 1\n";
    fs::write(fixture.servers(Tool::Codex), config).unwrap();
    let key = key("5a");
    let address = Address {
        url: URL,
        key: &key,
    };
    for (tool, before) in [(Tool::ClaudeCode, CLAUDE_JSON), (Tool::Codex, config)] {
        fixture.link(tool).unwrap();
        let records = fixture.records();
        assert_eq!(route(tool, &records, Some(&address)), Some(Route::Program));
        assert_eq!(fixture.unlink(tool), Ok(Unlinked::Done));
        fixture.link_to(tool, &address).unwrap();
        let text = read(&fixture.servers(tool));
        assert!(text.contains(URL) && !text.contains("--mcp"));
        assert_eq!(fixture.unlink(tool), Ok(Unlinked::Done));
        assert_eq!(read(&fixture.servers(tool)), before);
    }
}
