//! Reading the sources of the app from a test, to tell the code that runs
//! in tests and in the dev tooling from the code that ships.

use std::fs;
use std::path::{Path, PathBuf};

/// Folders beside the sources whose files all run as tests.
const TEST_FOLDERS: [&str; 3] = ["tests", "benches", "examples"];

/// The folder of the project.
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every Rust file under `folder`, with forward slashes, relative to it.
pub fn sources(folder: &Path) -> Vec<(String, String)> {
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
pub fn test_code() -> Vec<(String, String)> {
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
