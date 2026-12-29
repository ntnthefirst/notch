//! From the drawings of the whole family to the Rust source that holds
//! them. Pure: it gets the text of every file and returns the text of one.

#[path = "arc.rs"]
mod arc;
#[path = "emit.rs"]
mod emit;
#[path = "figure.rs"]
mod figure;
#[path = "pathdata.rs"]
mod pathdata;
#[path = "stems.rs"]
mod stems;
#[path = "svg.rs"]
mod svg;
#[path = "xml.rs"]
mod xml;

use stems::Stems;
use svg::Drawing;

/// What marks a file as a drawing.
const EXTENSION: &str = ".svg";
/// What the name of a filled drawing ends in, before the extension.
const FILLED: &str = "-fill";

/// One file of `assets/icons`.
pub struct Source {
    /// The file name, without any folder.
    pub file: String,
    pub text: String,
}

/// One drawing, ready to be written out.
pub struct Glyph {
    pub drawing: Drawing,
    pub stems: Stems,
}

/// One icon: its outline, and its filled drawing when it has one.
pub struct Entry {
    pub name: String,
    pub outline: Glyph,
    pub filled: Option<Glyph>,
}

/// The Rust source for all drawings. An error names the file it is about.
pub fn generate(sources: &[Source]) -> Result<String, String> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut filled: Vec<(&str, Glyph)> = Vec::new();
    for source in sources {
        let located = |error: String| format!("{}: {error}", source.file);
        let name = source
            .file
            .strip_suffix(EXTENSION)
            .ok_or_else(|| located(format!("only {EXTENSION} files belong here")))?;
        let glyph = read(&source.text).map_err(located)?;
        match name.strip_suffix(FILLED) {
            Some(base) => filled.push((base, glyph)),
            None => {
                check_name(name).map_err(located)?;
                entries.push(Entry {
                    name: name.to_owned(),
                    outline: glyph,
                    filled: None,
                });
            }
        }
    }
    for (base, glyph) in filled {
        let Some(entry) = entries.iter_mut().find(|entry| entry.name == base) else {
            return Err(format!(
                "{base}{FILLED}{EXTENSION}: there is no {base}{EXTENSION} that it is the filled drawing of"
            ));
        };
        entry.filled = Some(glyph);
    }
    if entries.is_empty() {
        return Err("there are no drawings".to_owned());
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(emit::code(&entries))
}

fn read(text: &str) -> Result<Glyph, String> {
    let drawing = svg::read(text)?;
    let stems = stems::find(&drawing.stroke);
    Ok(Glyph { drawing, stems })
}

/// Names are lower case words joined by hyphens, so each one becomes a
/// plain Rust name.
fn check_name(name: &str) -> Result<(), String> {
    let word = |word: &str| {
        word.starts_with(|c: char| c.is_ascii_lowercase())
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    };
    if name.split('-').all(word) && name != "self" {
        Ok(())
    } else {
        Err("the name must be lower case words joined by hyphens".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" \
        viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.75\" \
        stroke-linecap=\"round\" stroke-linejoin=\"round\">";

    fn source(file: &str, body: &str) -> Source {
        Source {
            file: file.to_owned(),
            text: format!("{ROOT}{body}</svg>"),
        }
    }

    const BAR: &str = "<path d=\"M5 12h14\"/>";
    const DISC: &str = "<circle cx=\"12\" cy=\"12\" r=\"9\" fill=\"currentColor\"/>";

    #[test]
    fn icons_come_out_in_alphabetical_order_with_their_filled_drawing() {
        let code = generate(&[
            source("volume-low.svg", BAR),
            source("add-fill.svg", DISC),
            source("add.svg", BAR),
        ])
        .unwrap();
        let add = code.find("    Add,").unwrap();
        let volume = code.find("    VolumeLow,").unwrap();
        assert!(add < volume);
        assert!(code.contains("pub const ALL: [Self; 2] = [Self::Add, Self::VolumeLow];"));
        assert!(code.contains("Self::Add => \"add\","));
        assert!(code.contains("Self::VolumeLow => \"volume-low\","));
        assert!(code.contains("static ADD: Glyph"));
        assert!(code.contains("static ADD_FILL: Glyph"));
        assert!(code.contains("static VOLUME_LOW: Glyph"));
        assert!(!code.contains("VOLUME_LOW_FILL"));
    }

    #[test]
    fn an_error_names_the_file_and_the_line() {
        let broken = source("pin.svg", "\n<path d=\"M5 12h14\" opacity=\"0.5\"/>");
        let error = generate(&[source("add.svg", BAR), broken]).err().unwrap();
        assert_eq!(error, "pin.svg: line 2: opacity is not supported on <path>");
    }

    #[test]
    fn files_that_do_not_fit_the_family_are_refused() {
        for (file, expected) in [
            ("notes.txt", "notes.txt: only .svg files belong here"),
            ("Add.svg", "Add.svg: the name must be lower case words"),
            ("add_circle.svg", "add_circle.svg: the name must be"),
            ("-add.svg", "-add.svg: the name must be"),
            ("2x.svg", "2x.svg: the name must be"),
            ("self.svg", "self.svg: the name must be"),
            ("pin-fill.svg", "pin-fill.svg: there is no pin.svg"),
        ] {
            let error = generate(&[source(file, BAR)]).err().unwrap();
            assert!(error.contains(expected), "{file} gave {error:?}");
        }
        assert_eq!(generate(&[]).err().unwrap(), "there are no drawings");
    }
}
