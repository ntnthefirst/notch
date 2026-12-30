//! The family as a whole: the drawings convert, and what the build made of
//! them is sound.

use std::collections::HashSet;
use std::fs;
use std::path::Path as FilePath;

use super::source::{self, Source};
use super::{Icon, Style};
use crate::geometry::{Point, Step, Subpath};
use crate::theme::icons::GRID;

/// Half the line width of the drawings: what a line needs on each side.
const HALF_LINE: f32 = 0.875;

fn drawings() -> Vec<Source> {
    let folder = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons");
    let mut sources: Vec<Source> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            Source {
                file: path.file_name().unwrap().to_str().unwrap().to_owned(),
                text: fs::read_to_string(&path).unwrap(),
            }
        })
        .collect();
    sources.sort_by(|a, b| a.file.cmp(&b.file));
    sources
}

fn glyphs() -> impl Iterator<Item = (Icon, Style)> {
    Icon::ALL
        .into_iter()
        .flat_map(|icon| Style::ALL.map(|style| (icon, style)))
}

fn corners<'a>(subpath: &'a Subpath<'a>) -> impl Iterator<Item = Point> + 'a {
    std::iter::once(subpath.start).chain(subpath.steps.iter().map(Step::end))
}

#[test]
fn the_drawings_convert_to_the_data_the_app_was_built_with() {
    let code = source::generate(&drawings()).unwrap();
    let built = include_str!(concat!(env!("OUT_DIR"), "/icons.rs"));
    assert_eq!(code, built);
}

#[test]
fn every_drawing_has_an_icon_and_every_icon_a_drawing() {
    let files: HashSet<String> = drawings().into_iter().map(|source| source.file).collect();
    let mut expected = HashSet::new();
    for icon in Icon::ALL {
        expected.insert(format!("{}.svg", icon.name()));
        if icon.has_filled() {
            expected.insert(format!("{}-fill.svg", icon.name()));
        }
    }
    assert_eq!(files, expected);
}

#[test]
fn names_are_unique_sorted_and_plain() {
    let names: Vec<&str> = Icon::ALL.iter().map(|icon| icon.name()).collect();
    let unique: HashSet<&str> = names.iter().copied().collect();
    assert_eq!(unique.len(), names.len());
    assert!(names.windows(2).all(|pair| pair[0] < pair[1]));
    for name in names {
        assert!(!name.is_empty() && !name.ends_with("-fill"), "{name}");
        assert!(
            name.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{name}"
        );
    }
}

#[test]
fn every_subpath_draws_something_and_stays_inside_the_grid() {
    for (icon, style) in glyphs() {
        let glyph = icon.glyph(style);
        let label = format!("{} {style:?}", icon.name());
        assert!(!glyph.stroke.is_empty(), "{label} has no lines");
        for subpath in glyph.stroke.iter().chain(glyph.fill) {
            assert!(!subpath.steps.is_empty(), "{label} has an empty subpath");
            // Curves are cut where they turn, so the corners of a subpath
            // are also its outermost points.
            for corner in corners(subpath) {
                for value in [corner.x, corner.y] {
                    assert!(
                        (HALF_LINE..=GRID - HALF_LINE).contains(&value),
                        "{label} reaches {corner:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn what_is_filled_is_closed_and_drawn_as_a_line_too() {
    for (icon, style) in glyphs() {
        let glyph = icon.glyph(style);
        let label = format!("{} {style:?}", icon.name());
        for subpath in glyph.fill {
            assert!(subpath.closed, "{label} fills an open subpath");
            assert!(
                glyph.stroke.contains(subpath),
                "{label} fills a subpath it does not outline"
            );
        }
    }
}

#[test]
fn outlines_fill_small_details_only_and_filled_drawings_fill_something() {
    for icon in Icon::ALL {
        for subpath in icon.outline().fill {
            // The level in a battery, the label on a page: a detail that
            // is solid in itself, never the shape of the icon.
            let across = |along: fn(Point) -> f32| {
                let values: Vec<f32> = corners(subpath).map(along).collect();
                let low = values.iter().copied().fold(f32::INFINITY, f32::min);
                values.iter().copied().fold(f32::NEG_INFINITY, f32::max) - low
            };
            let area = across(|corner| corner.x) * across(|corner| corner.y);
            assert!(area <= GRID * GRID / 8.0, "{}", icon.name());
        }
        if icon.has_filled() {
            assert!(!icon.filled().fill.is_empty(), "{}", icon.name());
        } else {
            assert!(
                std::ptr::eq(icon.filled(), icon.outline()),
                "{}",
                icon.name()
            );
        }
    }
}

#[test]
fn stems_are_sorted_inside_the_grid_and_apart() {
    for (icon, style) in glyphs() {
        let glyph = icon.glyph(style);
        for stems in [glyph.stems_x, glyph.stems_y] {
            let label = format!("{} {style:?}: {stems:?}", icon.name());
            assert!(
                stems.windows(2).all(|pair| pair[0].at < pair[1].at),
                "{label}"
            );
            assert!(
                stems.iter().all(|stem| (0.0..=GRID).contains(&stem.at)),
                "{label}"
            );
        }
    }
}

#[test]
fn a_slash_runs_across_the_icon_in_both_drawings() {
    let mut struck = 0;
    for icon in Icon::ALL {
        let Some((from, to)) = icon.outline().slash else {
            assert_eq!(icon.filled().slash, None, "{}", icon.name());
            continue;
        };
        struck += 1;
        assert_eq!(icon.filled().slash, Some((from, to)), "{}", icon.name());
        let length = (to.x - from.x).hypot(to.y - from.y);
        assert!(length > GRID / 2.0, "{}", icon.name());
    }
    assert!(struck > 0);
}

#[test]
fn only_a_small_struck_icon_is_drawn_simpler() {
    assert_eq!(Icon::WifiOff.struck_at(16.0), Icon::WifiOffSmall);
    assert_eq!(Icon::WifiOff.struck_at(20.0), Icon::WifiOff);
    assert_eq!(Icon::Wifi.struck_at(16.0), Icon::Wifi);
}
