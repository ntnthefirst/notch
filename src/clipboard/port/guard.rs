//! Keeps the clipboard of Windows out of reach of every test.
//!
//! The real port is made in one place, where the ports of a profile are
//! chosen, and a test profile gets the scripted clipboard there. These
//! tests read the sources to make sure it stays that way: nothing that
//! runs in a test, and nothing of the dev tooling, names the real port or
//! the calls behind it, and neither of the two holds a test of its own.

use std::fs;

use crate::testing::sources::{root, sources, test_code};

/// The name of the real port, spelled in pieces so that this file does
/// not hold it.
const REAL_PORT: &str = concat!("System", "Clipboard");
/// The file that declares the real port, under the sources.
const REAL_PORT_FILE: &str = "clipboard/port/system.rs";
/// The folder of the Windows calls behind it, under the sources, and the
/// name of that module.
const REAL_CALLS: &str = "platform/clipboard";
const REAL_CALLS_MODULE: &str = "clipboard";
/// The files outside its own that may name the real port: the one that
/// passes it on, and the one that chooses the ports of a profile.
const MAY_NAME_IT: [&str; 2] = ["clipboard/port.rs", "ports.rs"];

/// Whether a line of code reaches for the real port or the calls behind
/// it: by the name of the port, by the path of the calls, or by taking
/// in everything the platform has.
fn reaches_real_clipboard(line: &str) -> bool {
    let platform = "platform::";
    line.contains(REAL_PORT)
        || line.contains(&format!("{platform}*"))
        || (line.contains(platform) && line.contains(REAL_CALLS_MODULE))
}

#[test]
fn no_test_and_no_dev_tool_names_the_real_port() {
    let parts = test_code();
    // The search is not empty-handed: it sees this file, the scripted
    // port and the integration tests.
    for expected in [
        "src/clipboard/port/guard.rs",
        "src/clipboard/port/fake.rs",
        "src/clipboard/watch/tests/record.rs",
        "src/dev/desktop.rs",
        "tests/system/clipboard.rs",
        "tests/system/ports.rs",
    ] {
        assert!(
            parts.iter().any(|(name, _)| name == expected),
            "{expected} was not searched"
        );
    }
    for (name, text) in &parts {
        for (at, line) in text.lines().enumerate() {
            assert!(
                !reaches_real_clipboard(line),
                "{name} reaches for the real clipboard in line {} of its test code",
                at + 1
            );
        }
    }
}

#[test]
fn what_reaches_for_the_real_clipboard_is_told_from_what_does_not() {
    let platform = "platform::";
    for line in [
        format!("let port = {REAL_PORT}::new(window);"),
        format!("use notch::{platform}clipboard;"),
        format!("use crate::{platform}{{clipboard, picture}};"),
        format!("use notch::{platform}*;"),
        format!("crate::{platform}clipboard::open(window)"),
    ] {
        assert!(reaches_real_clipboard(&line), "{line}");
    }
    for line in [
        "use notch::clipboard::port::fake::{Clip, Event};",
        "use crate::platform::hglobal;",
        "use notch::clipboard::port::{Backing, PasteTarget};",
        "let scripted = ports.fakes.clone().unwrap().clipboard;",
    ] {
        assert!(!reaches_real_clipboard(line), "{line}");
    }
}

#[test]
fn the_real_port_is_made_in_one_place_and_making_it_does_nothing() {
    let read = |file: &str| fs::read_to_string(root().join("src").join(file)).unwrap();
    // Compared word by word, so that line ends and indentation do not
    // matter.
    let port = read(REAL_PORT_FILE)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(port.contains(&format!("pub struct {REAL_PORT} {{ window: Handle, }}")));
    // The whole of making it: the window is kept, and nothing is asked.
    assert!(port.contains("pub fn new(window: Handle) -> Self { Self { window } }"));

    let made = format!("{REAL_PORT}::new(");
    for (name, text) in sources(&root().join("src")) {
        let allowed = name == REAL_PORT_FILE || MAY_NAME_IT.contains(&name.as_str());
        assert!(
            allowed || !text.contains(REAL_PORT),
            "src/{name} names the real port"
        );
        let expected = usize::from(name == "ports.rs");
        assert_eq!(text.matches(&made).count(), expected, "src/{name}");
    }
    // Where it is made, a test profile takes the other way.
    let ports = read("ports.rs");
    assert!(ports.contains("Kind::Test => Self::fake(profile.data_dir()),"));
    assert!(ports.contains("clipboard: Box::new(fakes.clipboard.clone()),"));
}

#[test]
fn the_real_port_and_its_calls_hold_no_tests() {
    let mut files = sources(&root().join("src").join(REAL_CALLS));
    assert!(
        files.len() >= 4,
        "the calls behind the real port were not found"
    );
    let port = fs::read_to_string(root().join("src").join(REAL_PORT_FILE)).unwrap();
    files.push((REAL_PORT_FILE.to_owned(), port));
    for (name, text) in files {
        for mark in ["#[test]", "cfg(test)", "mod tests"] {
            assert!(!text.contains(mark), "{name} holds {mark}");
        }
    }
}

#[test]
fn a_test_that_makes_the_ports_of_the_user_leaves_their_clipboard_alone() {
    // Such a test holds the real port. It may make it and drop it, which
    // does nothing; it may not ask anything of it. The simplest way to
    // be sure is that it does not speak of the clipboard at all. Spelled
    // in pieces, so that this file is not taken for such a test.
    let user_profile = concat!("Profile::", "user(");
    let ports = concat!("Ports::", "for_profile(");
    let mut found = 0;
    for (name, text) in test_code() {
        if !(text.contains(user_profile) && text.contains(ports)) {
            continue;
        }
        found += 1;
        assert!(
            !text.to_lowercase().contains("clipboard"),
            "{name} holds the ports of the user and speaks of the clipboard"
        );
    }
    assert!(found > 0, "no test makes the ports of the user any more");
}
