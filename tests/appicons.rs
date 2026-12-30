//! The marks on app tiles: what the build step reads from
//! `assets/appicons` is what the app holds, and every mark has its source
//! on record.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

// The modules of the build step, so that their own tests run with the
// rest. The step that writes into Cargo's output folder is not called
// from here.
#[allow(dead_code)]
#[path = "../build/appicons.rs"]
mod build;

use std::fs;
use std::path::{Path, PathBuf};

// The build step names its points and path steps by this path. Here they
// are the app's own, so that it is the app's types it is checked against.
use notch::geometry;

use notch::appicons::glyph;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn folder() -> PathBuf {
    root().join("assets").join("appicons")
}

#[test]
fn the_app_holds_every_glyph_file_as_the_build_step_reads_it() {
    let read = build::read_all(&folder()).unwrap();
    assert_eq!(read.len(), glyph::ALL.len());
    for (read, held) in read.iter().zip(glyph::ALL) {
        assert_eq!(read.name, held.name);
        assert_eq!(read.outlines.len(), held.figures.len(), "{}", held.name);
        for (outline, figure) in read.outlines.iter().zip(held.figures) {
            // The same numbers, digit for digit, after the trip through
            // source text.
            assert_eq!(outline.start, figure.start, "{}", held.name);
            assert_eq!(outline.steps, figure.steps, "{}", held.name);
        }
        let measure = &read.measure;
        assert_eq!(
            (measure.left, measure.top, measure.right, measure.bottom),
            (
                held.bounds.left,
                held.bounds.top,
                held.bounds.right,
                held.bounds.bottom
            )
        );
        assert_eq!((measure.area, measure.centre), (held.area, held.centre));
    }
}

#[test]
fn glyphs_are_written_in_the_order_of_their_names() {
    let names: Vec<&str> = glyph::ALL.iter().map(|glyph| glyph.name).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
}

#[test]
fn every_mark_names_its_source_and_is_on_record() {
    let record = fs::read_to_string(root().join("THIRD_PARTY.md")).unwrap();
    for glyph in glyph::ALL {
        let file = format!("assets/appicons/{}.svg", glyph.name);
        let text = fs::read_to_string(root().join(Path::new(&file))).unwrap();
        assert!(
            text.contains("THIRD_PARTY.md"),
            "{file} does not say where its terms are"
        );
        assert!(
            text.contains("unaltered"),
            "{file} does not say it is unaltered"
        );
        assert!(
            record.contains(&file),
            "THIRD_PARTY.md does not list {file}"
        );
    }
}

#[test]
fn a_mark_is_one_path_in_one_colour_and_nothing_else() {
    for glyph in glyph::ALL {
        let file = folder().join(format!("{}.svg", glyph.name));
        let text = fs::read_to_string(&file).unwrap();
        assert_eq!(text.matches("<path").count(), 1, "{}", glyph.name);
        assert_eq!(text.matches("fill=").count(), 1, "{}", glyph.name);
        assert!(text.contains(r#"fill="currentColor""#), "{}", glyph.name);
        for unwanted in [
            "<script",
            "<image",
            "<use",
            "href",
            "style",
            "transform",
            "<!DOCTYPE",
            "<!ENTITY",
        ] {
            assert!(!text.contains(unwanted), "{}: {unwanted}", glyph.name);
        }
    }
}
