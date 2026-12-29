//! Writes the icons out as Rust source. The file it produces is included
//! by `src/icons/data.rs`, which provides the types and the short helpers
//! used here.

use std::fmt::Write;

use super::figure::{Fig, Pt, Seg};
use super::stems::Stem;
use super::{Entry, Glyph};

/// The source for all icons, which must be sorted by name.
pub fn code(entries: &[Entry]) -> String {
    let mut out = String::from("// Generated at build time from assets/icons. Do not edit.\n\n");
    let variants: Vec<String> = entries.iter().map(|entry| variant(&entry.name)).collect();
    write_enum(&mut out, entries, &variants);
    write_methods(&mut out, entries, &variants);
    for entry in entries {
        let constant = constant(&entry.name);
        write_glyph(&mut out, &constant, &entry.outline);
        if let Some(filled) = &entry.filled {
            write_glyph(&mut out, &format!("{constant}_FILL"), filled);
        }
    }
    out
}

/// `volume-low` as `VolumeLow`.
fn variant(name: &str) -> String {
    name.split('-')
        .flat_map(|word| {
            let mut letters = word.chars();
            let first = letters.next().map(|c| c.to_ascii_uppercase());
            first.into_iter().chain(letters)
        })
        .collect()
}

/// `volume-low` as `VOLUME_LOW`.
fn constant(name: &str) -> String {
    name.replace('-', "_").to_ascii_uppercase()
}

// Writing to a string cannot fail, so the results below are dropped.

fn write_enum(out: &mut String, entries: &[Entry], variants: &[String]) {
    out.push_str("/// Every icon of the family, in alphabetical order.\n");
    out.push_str("#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub enum Icon {\n");
    for (entry, variant) in entries.iter().zip(variants) {
        let _ = writeln!(out, "    /// `{}.svg`\n    {variant},", entry.name);
    }
    out.push_str("}\n\n");
}

fn write_methods(out: &mut String, entries: &[Entry], variants: &[String]) {
    let list: Vec<String> = variants.iter().map(|v| format!("Self::{v}")).collect();
    out.push_str("impl Icon {\n    /// Every icon, in alphabetical order.\n");
    let _ = writeln!(
        out,
        "    pub const ALL: [Self; {}] = [{}];\n",
        list.len(),
        list.join(", ")
    );
    out.push_str("    /// The name of its drawing in `assets/icons`, without `.svg`.\n");
    out.push_str("    pub const fn name(self) -> &'static str {\n        match self {\n");
    for (entry, variant) in entries.iter().zip(variants) {
        let _ = writeln!(out, "            Self::{variant} => \"{}\",", entry.name);
    }
    out.push_str("        }\n    }\n\n");
    out.push_str("    /// Whether the icon has a filled drawing of its own.\n");
    out.push_str("    pub const fn has_filled(self) -> bool {\n        match self {\n");
    for (entry, variant) in entries.iter().zip(variants) {
        let _ = writeln!(
            out,
            "            Self::{variant} => {},",
            entry.filled.is_some()
        );
    }
    out.push_str("        }\n    }\n\n");
    for (method, doc, filled) in [
        ("outline", "The outline drawing.", false),
        (
            "filled",
            "The filled drawing, or the outline when there is none.",
            true,
        ),
    ] {
        let _ = writeln!(out, "    /// {doc}");
        let _ = writeln!(out, "    pub const fn {method}(self) -> &'static Glyph {{");
        out.push_str("        match self {\n");
        for (entry, variant) in entries.iter().zip(variants) {
            let suffix = if filled && entry.filled.is_some() {
                "_FILL"
            } else {
                ""
            };
            let constant = constant(&entry.name);
            let _ = writeln!(out, "            Self::{variant} => &{constant}{suffix},");
        }
        out.push_str("        }\n    }\n");
        if !filled {
            out.push('\n');
        }
    }
    out.push_str("}\n");
}

fn write_glyph(out: &mut String, constant: &str, glyph: &Glyph) {
    let _ = writeln!(out, "\nstatic {constant}: Glyph = Glyph {{");
    write_figures(out, "stroke", &glyph.drawing.stroke);
    write_figures(out, "fill", &glyph.drawing.fill);
    match glyph.drawing.slash {
        Some((from, to)) => {
            let _ = writeln!(out, "    slash: Some(({}, {})),", point(from), point(to));
        }
        None => out.push_str("    slash: None,\n"),
    }
    let _ = writeln!(out, "    stems_x: &[{}],", stems(&glyph.stems.x));
    let _ = writeln!(out, "    stems_y: &[{}],", stems(&glyph.stems.y));
    out.push_str("};\n");
}

fn write_figures(out: &mut String, field: &str, figures: &[Fig]) {
    if figures.is_empty() {
        let _ = writeln!(out, "    {field}: &[],");
        return;
    }
    let _ = writeln!(out, "    {field}: &[");
    for figure in figures {
        let helper = if figure.closed { "closed" } else { "open" };
        let steps: Vec<String> = figure.segs.iter().map(step).collect();
        let _ = writeln!(
            out,
            "        {helper}({}, &[{}]),",
            pair(figure.start),
            steps.join(", ")
        );
    }
    out.push_str("    ],\n");
}

fn step(seg: &Seg) -> String {
    match *seg {
        Seg::Line(end) => format!("line({})", pair(end)),
        Seg::Curve(first, second, end) => {
            format!("curve({}, {}, {})", pair(first), pair(second), pair(end))
        }
    }
}

fn point(pt: Pt) -> String {
    format!("Point::new({})", pair(pt))
}

fn pair(pt: Pt) -> String {
    format!("{}, {}", number(pt.x), number(pt.y))
}

fn stems(stems: &[Stem]) -> String {
    let texts: Vec<String> = stems.iter().map(stem).collect();
    texts.join(", ")
}

fn stem(stem: &Stem) -> String {
    if stem.across == 0.0 {
        format!("stem({})", number(stem.at))
    } else {
        format!("dot({}, {})", number(stem.at), number(stem.across))
    }
}

/// A number as a float literal, to the ten-thousandth of a grid unit: far
/// finer than a pixel at any size the icons are drawn at.
fn number(value: f64) -> String {
    let rounded = (value * 1e4).round() / 1e4;
    // Rounding can leave a negative zero, which would print as `-0.0`.
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    format!("{rounded:?}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_rust_names() {
        assert_eq!(variant("add"), "Add");
        assert_eq!(variant("volume-low"), "VolumeLow");
        assert_eq!(variant("repeat-1x"), "Repeat1x");
        assert_eq!(constant("volume-low"), "VOLUME_LOW");
    }

    #[test]
    fn numbers_are_short_float_literals() {
        assert_eq!(number(12.0), "12.0");
        assert_eq!(number(3.875), "3.875");
        assert_eq!(number(5.636_049), "5.636");
        assert_eq!(number(0.1 + 0.2), "0.3");
        assert_eq!(number(-0.000_01), "0.0");
        assert_eq!(number(11.999_999_999), "12.0");
    }

    #[test]
    fn steps_use_the_helpers_of_the_data_module() {
        assert_eq!(step(&Seg::Line(Pt::new(1.0, 2.5))), "line(1.0, 2.5)");
        let curve = Seg::Curve(Pt::new(1.0, 2.0), Pt::new(3.0, 4.0), Pt::new(5.0, 6.0));
        assert_eq!(step(&curve), "curve(1.0, 2.0, 3.0, 4.0, 5.0, 6.0)");
        let line = Stem {
            at: 12.0,
            across: 0.0,
        };
        let dot = Stem {
            at: 7.5,
            across: 1.0,
        };
        assert_eq!(stems(&[dot, line]), "dot(7.5, 1.0), stem(12.0)");
    }
}
