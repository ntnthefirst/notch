//! Turns the icon drawings in `assets/icons` into Rust data, so the app
//! never has to read an SVG file.

#[path = "icons/family.rs"]
mod family;

use std::path::Path;
use std::{env, fs, process};

use family::Source;

/// Where the drawings are, from the root of the package.
const SOURCES: &str = "assets/icons";
/// The file written to the output folder of the build.
const OUTPUT: &str = "icons.rs";

/// Writes the icon data, or stops the build with a sentence that says
/// which drawing is wrong and why.
pub fn build() {
    println!("cargo::rerun-if-changed={SOURCES}");
    if let Err(message) = generate() {
        println!("cargo::error=icons: {}", message.replace('\n', " "));
        process::exit(1);
    }
}

fn generate() -> Result<(), String> {
    let root = env::var_os("CARGO_MANIFEST_DIR").ok_or("CARGO_MANIFEST_DIR is not set")?;
    let out = env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?;
    let folder = Path::new(&root).join(SOURCES);
    let code = family::generate(&sources(&folder)?)?;
    let target = Path::new(&out).join(OUTPUT);
    fs::write(&target, code).map_err(|error| format!("{}: {error}", target.display()))
}

/// Every file in the folder, in the order of their names.
fn sources(folder: &Path) -> Result<Vec<Source>, String> {
    let located = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut sources = Vec::new();
    for entry in fs::read_dir(folder).map_err(located)? {
        let path = entry.map_err(located)?.path();
        let file = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("{}: the file name is not plain text", path.display()))?
            .to_owned();
        let text = fs::read_to_string(&path).map_err(|error| format!("{file}: {error}"))?;
        sources.push(Source { file, text });
    }
    sources.sort_by(|a, b| a.file.cmp(&b.file));
    Ok(sources)
}
