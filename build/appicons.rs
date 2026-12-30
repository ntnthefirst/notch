//! Turns the app glyphs in `assets/appicons` into path data for the app.
//!
//! Each glyph is one SVG file with a single filled path. This step reads
//! the path with the reader in `appicons/`, measures it, and writes Rust
//! source into Cargo's output folder, which `src/appicons/glyph.rs`
//! includes. The shapes are carried over as they are: nothing is moved,
//! scaled or simplified here.
//!
//! The marks of other companies among the glyphs come from the sources in
//! `THIRD_PARTY.md`. Their files are read as data only.

// Arcs are worked out by the same code the dev tooling draws SVG with.
#[path = "../src/dev/svg/arc.rs"]
mod arc;
#[path = "appicons/emit.rs"]
mod emit;
#[path = "appicons/measure.rs"]
mod measure;
#[path = "appicons/path.rs"]
mod path;
#[path = "appicons/reader.rs"]
mod reader;
#[path = "appicons/svg.rs"]
mod svg;

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use emit::{Glyph, source};

/// The files and folders this step reads, from the root of the project.
const SOURCES: [&str; 3] = ["assets/appicons", "build/geometry.rs", "src/dev/svg/arc.rs"];

/// The file in Cargo's output folder that the app includes.
const OUTPUT: &str = "appicons.rs";

/// How far a shape may reach outside its view box, in the units of its
/// file. Curves are measured in short straight pieces, which can land a
/// hair outside a box they touch.
const VIEW_SLACK: f32 = 0.01;

/// Writes the source with every glyph.
pub fn generate() -> io::Result<()> {
    let root = PathBuf::from(variable("CARGO_MANIFEST_DIR")?);
    for source in SOURCES {
        println!("cargo:rerun-if-changed={}", root.join(source).display());
    }
    let glyphs = read_all(&root.join("assets").join("appicons"))?;
    let output = Path::new(&variable("OUT_DIR")?).join(OUTPUT);
    fs::write(output, source(&glyphs))
}

/// Every glyph in `folder`, in the order of their names.
pub fn read_all(folder: &Path) -> io::Result<Vec<Glyph>> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<_>>()?;
    files.sort();
    let mut glyphs = Vec::new();
    for file in files {
        let named = |reason: String| invalid(&format!("{}: {reason}", file.display()));
        if file.extension().and_then(|ending| ending.to_str()) != Some("svg") {
            return Err(named("only .svg files belong here".to_owned()));
        }
        let name = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| named("the name is not plain text".to_owned()))?;
        let text = fs::read_to_string(&file)?;
        glyphs.push(glyph(name, &text).map_err(named)?);
    }
    Ok(glyphs)
}

/// Reads one glyph from the text of its file.
pub fn glyph(name: &str, text: &str) -> Result<Glyph, String> {
    let plain = name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !plain {
        return Err("the name must be lower case letters, digits and hyphens".to_owned());
    }
    let source = svg::read(text)?;
    let outlines = path::parse(source.d)?;
    let measure = measure::measure(&outlines).ok_or("the path encloses nothing")?;
    let [x, y, width, height] = source.view;
    let inside = measure.left >= x - VIEW_SLACK
        && measure.top >= y - VIEW_SLACK
        && measure.right <= x + width + VIEW_SLACK
        && measure.bottom <= y + height + VIEW_SLACK;
    if !inside {
        return Err("the path reaches outside the view box".to_owned());
    }
    Ok(Glyph {
        name: name.to_owned(),
        outlines,
        even_odd: source.even_odd,
        measure,
    })
}

/// A variable that Cargo sets for build scripts.
fn variable(name: &str) -> io::Result<String> {
    env::var(name).map_err(|_| invalid(&format!("{name} is not set")))
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(d: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="{d}"/></svg>"#
        )
    }

    #[test]
    fn a_glyph_keeps_its_name_its_outlines_and_its_measure() {
        let glyph = glyph("two-squares", &file("M2 2h8v8h-8z M14 14h8v8h-8z")).unwrap();
        assert_eq!(glyph.name, "two-squares");
        assert_eq!(glyph.outlines.len(), 2);
        assert_eq!((glyph.measure.left, glyph.measure.right), (2.0, 22.0));
        // The band around both squares: a hexagon.
        assert!((glyph.measure.area - 256.0).abs() < 0.1);
        assert!(source(&[glyph]).contains("pub static TWO_SQUARES: Glyph"));
    }

    #[test]
    fn names_that_make_no_constant_are_refused() {
        let text = file("M2 2h8v8h-8z");
        for name in [
            "",
            "Upper",
            "9lives",
            "with space",
            "dot.ted",
            "under_score",
        ] {
            assert!(glyph(name, &text).is_err(), "{name:?}");
        }
    }

    #[test]
    fn shapes_that_cannot_be_drawn_are_refused() {
        assert!(glyph("empty", &file("M2 2h8")).is_err());
        assert!(glyph("outside", &file("M2 2h30v8h-30z")).is_err());
        assert!(glyph("broken", &file("M2 2x")).is_err());
        assert!(glyph("no-svg", "M2 2h8v8z").is_err());
    }
}
