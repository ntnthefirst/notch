//! The address tools talk to, from the switch in the window to the files
//! of the tools and the socket.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};

use super::*;
use crate::ai::connection::{Connection, Mode};
use crate::ai::link::Route;

const CLAUDE: &str = "{\n  \"theme\": \"dark\"\n}\n";

/// Claude Code and Codex are on this made-up PC.
fn folder(label: &str) -> TestDir {
    let dir = TestDir::new(label);
    let home = dir.path().join("home");
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    std::fs::write(home.join(".claude.json"), CLAUDE).unwrap();
    std::fs::write(home.join(".codex").join("config.toml"), "a = 1\n").unwrap();
    dir
}

fn started(dir: &TestDir) -> AiPart {
    let mut part = part(dir, &Rc::new(RefCell::new(Hub::new())));
    part.look();
    settled(&mut part, 0);
    part
}

/// Everything that was asked for is done when the next look is.
fn done(part: &mut AiPart, effect: AiEffect) {
    part.carry_out(effect, 0);
    settled(part, 0);
}

fn url(part: &AiPart) -> Option<String> {
    part.view.connection.clone().unwrap().url
}

fn route(part: &AiPart, tool: Tool) -> Option<Route> {
    part.view.tool(tool).unwrap().route
}

/// The status a request with this key gets at the address.
fn knock(url: &str, key: &Key) -> Option<String> {
    let host = url.strip_prefix("http://")?.strip_suffix("/mcp")?;
    let mut stream = TcpStream::connect(host).ok()?;
    let request = format!(
        "GET /mcp HTTP/1.1\r\nHost: {host}\r\nAuthorization: {}\r\n\r\n",
        key.bearer()
    );
    stream.write_all(request.as_bytes()).ok()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).ok()?;
    Some(answer.split(' ').nth(1)?.to_owned())
}

#[test]
fn nothing_listens_until_a_tool_is_linked_and_nothing_after() {
    let dir = folder("ai-address-link");
    let claude = dir.path().join("home").join(".claude.json");
    let mut part = started(&dir);
    assert_eq!((url(&part), part.key.clone()), (None, None));
    assert!(part.share(Share::Address).is_none());

    done(&mut part, AiEffect::Link(Tool::ClaudeCode));
    let address = url(&part).unwrap();
    let key = part.key.clone().unwrap();
    assert_eq!(route(&part, Tool::ClaudeCode), Some(Route::Address));
    let text = std::fs::read_to_string(&claude).unwrap();
    assert!(text.contains(&address) && text.contains(key.expose()));
    // Getting as far as "no such stream" means the key was right.
    assert_eq!(knock(&address, &key).as_deref(), Some("405"));
    assert!(!format!("{:?}", part.view).contains(key.expose()));

    done(&mut part, AiEffect::Link(Tool::Codex));
    done(&mut part, AiEffect::Unlink(Tool::ClaudeCode));
    assert_eq!(url(&part).as_deref(), Some(address.as_str()));
    done(&mut part, AiEffect::Unlink(Tool::Codex));
    assert_eq!((url(&part), part.key.clone()), (None, None));
    assert_eq!(knock(&address, &key), None);
    assert_eq!(std::fs::read_to_string(&claude).unwrap(), CLAUDE);
}

#[test]
fn the_same_address_is_there_after_a_restart() {
    let dir = folder("ai-address-restart");
    let mut part = started(&dir);
    done(&mut part, AiEffect::Link(Tool::Codex));
    let (address, key) = (url(&part).unwrap(), part.key.clone().unwrap());
    drop(part);
    assert_eq!(knock(&address, &key), None);

    let part = started(&dir);
    assert_eq!(url(&part).as_deref(), Some(address.as_str()));
    assert_eq!(route(&part, Tool::Codex), Some(Route::Address));
    assert_eq!(knock(&address, &key).as_deref(), Some("405"));
}

#[test]
fn a_port_taken_by_another_program_asks_for_a_new_link() {
    let dir = folder("ai-address-taken");
    let mut part = started(&dir);
    done(&mut part, AiEffect::Link(Tool::Codex));
    let first = url(&part).unwrap();
    drop(part);
    let port = Connection::load(&dir.data_dir()).port.unwrap();
    let other = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();

    let mut part = started(&dir);
    assert_ne!(url(&part).unwrap(), first);
    assert_eq!(route(&part, Tool::Codex), Some(Route::OldAddress));
    // The port the tool knows is not forgotten for a passing stranger.
    assert_eq!(Connection::load(&dir.data_dir()).port, Some(port));
    done(&mut part, AiEffect::Relink(Tool::Codex));
    assert_eq!(route(&part, Tool::Codex), Some(Route::Address));
    assert_ne!(Connection::load(&dir.data_dir()).port, Some(port));
    drop(other);
}

#[test]
fn the_switch_of_the_user_goes_before_the_links() {
    let dir = folder("ai-address-switch");
    let mut part = started(&dir);
    done(&mut part, AiEffect::Connect(true));
    let (address, key) = (url(&part).unwrap(), part.key.clone().unwrap());
    done(&mut part, AiEffect::Link(Tool::Codex));
    done(&mut part, AiEffect::Unlink(Tool::Codex));
    // Switched on by hand, it stays without any link.
    assert_eq!(url(&part).as_deref(), Some(address.as_str()));

    done(&mut part, AiEffect::Link(Tool::Codex));
    done(&mut part, AiEffect::Connect(false));
    assert_eq!(url(&part), None);
    assert_eq!(knock(&address, &key), None);
    assert_eq!(route(&part, Tool::Codex), Some(Route::OldAddress));
    assert_eq!(Connection::load(&dir.data_dir()).mode, Mode::Off);
    // On again, the tool works as it did.
    done(&mut part, AiEffect::Connect(true));
    assert_eq!(route(&part, Tool::Codex), Some(Route::Address));
}

#[test]
fn a_new_key_shuts_out_the_old_one_until_the_tool_is_linked_again() {
    let dir = folder("ai-address-key");
    let mut part = started(&dir);
    done(&mut part, AiEffect::Link(Tool::ClaudeCode));
    let (address, old) = (url(&part).unwrap(), part.key.clone().unwrap());
    done(&mut part, AiEffect::NewKey);
    let new = part.key.clone().unwrap();
    assert!(old != new);
    assert_eq!(part.view.said, Some(Text::AiNewKey));
    assert_eq!(knock(&address, &old).as_deref(), Some("401"));
    assert_eq!(knock(&address, &new).as_deref(), Some("405"));
    assert_eq!(route(&part, Tool::ClaudeCode), Some(Route::OldAddress));

    done(&mut part, AiEffect::Relink(Tool::ClaudeCode));
    assert_eq!(route(&part, Tool::ClaudeCode), Some(Route::Address));
    let claude = dir.path().join("home").join(".claude.json");
    let text = std::fs::read_to_string(&claude).unwrap();
    assert!(text.contains(new.expose()) && !text.contains(old.expose()));
    done(&mut part, AiEffect::Unlink(Tool::ClaudeCode));
    assert_eq!(std::fs::read_to_string(&claude).unwrap(), CLAUDE);
}

#[test]
fn what_holds_the_key_is_copied_as_a_secret() {
    let dir = folder("ai-address-share");
    let mut part = started(&dir);
    done(&mut part, AiEffect::Connect(true));
    let address = part.share(Share::Address).unwrap();
    assert_eq!(Some(address.as_str().to_owned()), url(&part));
    assert!(!address.is_secret());
    for form in [Share::Command, Share::Json] {
        let copied = part.share(form).unwrap();
        assert!(copied.is_secret());
        assert!(
            copied
                .as_str()
                .contains(part.key.as_ref().unwrap().expose())
        );
    }
}
