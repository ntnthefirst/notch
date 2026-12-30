//! Keeps the clipboard of Windows out of reach of every test.
//!
//! The real port is made in one place, where the ports of a profile are
//! chosen, and a test profile gets the scripted clipboard there. These
//! tests read the sources to make sure it stays that way: nothing that
//! runs in a test, and nothing of the dev tooling, names the real port or
//! the calls behind it, and neither of the two holds a test of its own.

use std::fs;
use std::path::{Path, PathBuf};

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
/// Folders beside the sources whose files all run as tests.
const TEST_FOLDERS: [&str; 3] = ["tests", "benches", "examples"];

/// Whether a line of code reaches for the real port or the calls behind
/// it: by the name of the port, by the path of the calls, or by taking
/// in everything the platform has.
fn reaches_real_clipboard(line: &str) -> bool {
    let platform = "platform::";
    line.contains(REAL_PORT)
        || line.contains(&format!("{platform}*"))
        || (line.contains(platform) && line.contains(REAL_CALLS_MODULE))
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every Rust file under `folder`, with forward slashes, relative to it.
fn sources(folder: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(next) = waiting.pop() {
        let Ok(entries) = fs::read_dir(&next) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                waiting.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let relative = path.strip_prefix(folder).unwrap();
                let name = relative.to_string_lossy().replace('\\', "/");
                found.push((name, fs::read_to_string(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

/// Whether an attribute line makes what follows it test or dev code.
fn gates_tests(line: &str) -> bool {
    let line = line.trim();
    line.starts_with("#[cfg(") && (line.contains("test") || line.contains("\"dev\""))
}

/// The folder in which the modules of a source file live.
fn module_folder(file: &str) -> String {
    let (folder, name) = file.rsplit_once('/').unwrap_or(("", file));
    let stem = name.trim_end_matches(".rs");
    match (folder, stem) {
        ("", "lib" | "main" | "mod") => String::new(),
        (folder, "lib" | "main" | "mod") => format!("{folder}/"),
        ("", stem) => format!("{stem}/"),
        (folder, stem) => format!("{folder}/{stem}/"),
    }
}

/// The modules a file declares only for tests or dev tooling, as the path
/// each one starts with.
fn gated_modules(file: &str, text: &str) -> Vec<String> {
    let mut gated = Vec::new();
    let mut pending = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with("#[") {
            pending |= gates_tests(line);
            continue;
        }
        let declared = line
            .trim_start_matches("pub(crate) ")
            .trim_start_matches("pub(super) ")
            .trim_start_matches("pub ")
            .strip_prefix("mod ")
            .and_then(|rest| rest.strip_suffix(';'));
        if let (true, Some(name)) = (pending, declared) {
            gated.push(format!("{}{name}", module_folder(file)));
        }
        if !line.is_empty() && !line.starts_with("//") {
            pending = false;
        }
    }
    gated
}

/// Whether a path is that of a module, or lies inside it.
fn belongs_to(file: &str, module: &str) -> bool {
    file == format!("{module}.rs") || file.starts_with(&format!("{module}/"))
}

/// The lines of a file that are compiled for tests or dev tooling only:
/// every item behind such a gate, to its end.
fn gated_lines(text: &str) -> Vec<&str> {
    let mut gated = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if !gates_tests(line) {
            continue;
        }
        gated.push(line);
        // The item runs to the line that closes its first brace, or to
        // the first line that ends it without one.
        let mut depth = 0_i32;
        let mut opened = false;
        for line in lines.by_ref() {
            gated.push(line);
            if line.trim().starts_with("#[") {
                continue;
            }
            depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
            opened |= line.contains('{');
            let ends_plainly = line.trim_end().ends_with([';', ',']);
            if depth <= 0 && (opened || ends_plainly) {
                break;
            }
        }
    }
    gated
}

/// The part of every source file that runs in a test or belongs to the
/// dev tooling, with the name of the file.
fn test_code() -> Vec<(String, String)> {
    let files = sources(&root().join("src"));
    let gated: Vec<String> = files
        .iter()
        .flat_map(|(name, text)| gated_modules(name, text))
        .collect();
    let mut parts = Vec::new();
    for (name, text) in &files {
        let by_name = name.split('/').any(|part| {
            let stem = part.trim_end_matches(".rs");
            stem == "tests" || stem.ends_with("_tests") || stem.starts_with("tests_")
        });
        let whole = by_name
            || belongs_to(name, "dev")
            || gated.iter().any(|module| belongs_to(name, module));
        let part = if whole {
            text.clone()
        } else {
            gated_lines(text).join("\n")
        };
        parts.push((format!("src/{name}"), part));
    }
    for folder in TEST_FOLDERS {
        for (name, text) in sources(&root().join(folder)) {
            parts.push((format!("{folder}/{name}"), text));
        }
    }
    parts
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
    assert!(ports.contains("Kind::Test => Self::fake(),"));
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

#[test]
fn modules_declared_for_tests_only_are_found() {
    let text = "pub mod a;\n#[cfg(test)]\nmod b;\n\n#[cfg(any(test, feature = \"dev\"))]\n\
                pub mod c;\n// note\n#[cfg(test)]\n#[allow(unused)]\npub(crate) mod d;\n\
                #[cfg(windows)]\nmod e;\n#[cfg(test)]\nfn f() {}\nmod g;\n";
    assert_eq!(gated_modules("x/y.rs", text), ["x/y/b", "x/y/c", "x/y/d"]);
    assert_eq!(gated_modules("x/mod.rs", "#[cfg(test)]\nmod b;"), ["x/b"]);
    assert_eq!(gated_modules("lib.rs", "#[cfg(test)]\nmod b;"), ["b"]);
    assert_eq!(gated_modules("y.rs", "#[cfg(test)]\nmod b;"), ["y/b"]);
    assert!(belongs_to("x/y/b.rs", "x/y/b"));
    assert!(belongs_to("x/y/b/deep/z.rs", "x/y/b"));
    assert!(!belongs_to("x/y/bb.rs", "x/y/b"));
}

#[test]
fn items_behind_a_gate_are_found_to_their_end() {
    let text = [
        "use a::b;",
        "#[cfg(test)]",
        "use c::d;",
        "fn open() {}",
        "#[cfg(feature = \"dev\")]",
        "#[allow(unused)]",
        "fn tool() {",
        "    if x { y() }",
        "}",
        "fn real() { z() }",
        "enum Kind {",
        "    User,",
        "    #[cfg(feature = \"dev\")]",
        "    Test,",
        "}",
        "#[cfg(windows)]",
        "fn other() {}",
        "#[cfg(test)]",
        "mod tests {",
        "    fn t() {",
        "    }",
        "}",
        "fn after() {}",
    ]
    .join("\n");
    let gated = gated_lines(&text).join("|");
    for inside in [
        "use c::d;",
        "fn tool() {",
        "y()",
        "Test,",
        "mod tests {",
        "fn t()",
    ] {
        assert!(gated.contains(inside), "{inside} was missed");
    }
    for outside in ["a::b", "open", "real", "User", "other", "after"] {
        assert!(!gated.contains(outside), "{outside} is not behind a gate");
    }
}
