//! Writes glyphs out as Rust source for `src/appicons/glyph.rs`.

use std::fmt::Write;

use super::measure::Measure;
use super::path::Outline;
use crate::geometry::{Point, Step};

/// A glyph, ready to be written.
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    /// The name of its file without the ending.
    pub name: String,
    pub outlines: Vec<Outline>,
    pub even_odd: bool,
    pub measure: Measure,
}

/// The source that declares every glyph as a constant named after its
/// file, and a list of them all.
pub fn source(glyphs: &[Glyph]) -> String {
    let mut out = String::from("// Written by build/appicons.rs from assets/appicons.\n");
    for glyph in glyphs {
        constant(&mut out, glyph);
    }
    let names: Vec<String> = glyphs
        .iter()
        .map(|glyph| format!("&{}", constant_name(&glyph.name)))
        .collect();
    let _ = writeln!(
        out,
        "pub static ALL: [&Glyph; {}] = [{}];",
        names.len(),
        names.join(", ")
    );
    out
}

/// `apple-music` becomes `APPLE_MUSIC`.
pub fn constant_name(file_name: &str) -> String {
    file_name.replace('-', "_").to_ascii_uppercase()
}

// Writing to a `String` cannot fail, so the results are dropped.
fn constant(out: &mut String, glyph: &Glyph) {
    let Measure {
        left,
        top,
        right,
        bottom,
        area,
        centre,
    } = glyph.measure;
    let rule = if glyph.even_odd { "EvenOdd" } else { "NonZero" };
    let _ = writeln!(
        out,
        "pub static {}: Glyph = Glyph {{",
        constant_name(&glyph.name)
    );
    let _ = writeln!(out, "    name: {:?},", glyph.name);
    let _ = writeln!(out, "    figures: &[");
    for outline in &glyph.outlines {
        let _ = writeln!(out, "        Figure {{");
        let _ = writeln!(out, "            start: {},", point(outline.start));
        let _ = writeln!(out, "            steps: &[");
        for step in &outline.steps {
            let _ = writeln!(out, "                {},", self::step(step));
        }
        let _ = writeln!(out, "            ],\n        }},");
    }
    let _ = writeln!(out, "    ],");
    let _ = writeln!(out, "    rule: FillRule::{rule},");
    let _ = writeln!(
        out,
        "    bounds: Bounds {{ left: {left:?}, top: {top:?}, right: {right:?}, bottom: {bottom:?} }},"
    );
    let _ = writeln!(out, "    area: {area:?},");
    let _ = writeln!(out, "    centre: {},\n}};", point(centre));
}

fn step(step: &Step) -> String {
    match *step {
        Step::Line(end) => format!("Step::Line({})", point(end)),
        Step::Curve(first, second, end) => format!(
            "Step::Curve({}, {}, {})",
            point(first),
            point(second),
            point(end)
        ),
    }
}

// `{:?}` writes the shortest text that reads back as the same number, and
// always with a point, so the source holds exactly what was measured.
fn point(point: Point) -> String {
    format!("Point::new({:?}, {:?})", point.x, point.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Glyph {
        Glyph {
            name: "two-words".to_owned(),
            outlines: vec![Outline {
                start: Point::new(0.0, 0.5),
                steps: vec![
                    Step::Line(Point::new(2.0, 0.5)),
                    Step::Curve(
                        Point::new(2.0, 1.0),
                        Point::new(1.0, 2.0),
                        Point::new(0.0, 2.25),
                    ),
                ],
            }],
            even_odd: false,
            measure: Measure {
                left: 0.0,
                top: 0.5,
                right: 2.0,
                bottom: 2.25,
                area: 3.0,
                centre: Point::new(0.75, 1.25),
            },
        }
    }

    #[test]
    fn a_glyph_becomes_a_constant_named_after_its_file() {
        let source = source(&[square()]);
        assert!(source.contains("pub static TWO_WORDS: Glyph = Glyph {"));
        assert!(source.contains("name: \"two-words\","));
        assert!(source.contains("start: Point::new(0.0, 0.5),"));
        assert!(source.contains("Step::Line(Point::new(2.0, 0.5)),"));
        assert!(source.contains(
            "Step::Curve(Point::new(2.0, 1.0), Point::new(1.0, 2.0), Point::new(0.0, 2.25)),"
        ));
        assert!(source.contains("rule: FillRule::NonZero,"));
        assert!(
            source.contains("bounds: Bounds { left: 0.0, top: 0.5, right: 2.0, bottom: 2.25 },")
        );
        assert!(source.contains("area: 3.0,"));
        assert!(source.contains("centre: Point::new(0.75, 1.25),"));
        assert!(source.ends_with("pub static ALL: [&Glyph; 1] = [&TWO_WORDS];\n"));
    }

    #[test]
    fn the_fill_rule_is_written() {
        let mut glyph = square();
        glyph.even_odd = true;
        assert!(source(&[glyph]).contains("rule: FillRule::EvenOdd,"));
    }
}
