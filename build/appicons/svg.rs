//! Reads the one form of SVG file an app glyph is kept in: a view box and
//! a single path filled with `currentColor`.
//!
//! Anything else in a file is an error. A glyph that this step does not
//! fully understand must never end up in the app as a different picture.

/// What a glyph file holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Source<'a> {
    /// The view box: left, top, width, height.
    pub view: [f32; 4],
    /// The path data.
    pub d: &'a str,
    /// Whether the path asks for the even-odd fill rule.
    pub even_odd: bool,
}

/// Reads a glyph file.
pub fn read(text: &str) -> Result<Source<'_>, String> {
    let mut view = None;
    let mut path = None;
    for tag in tags(text)? {
        match tag.name {
            "svg" => {
                tag.only(&["xmlns", "viewBox"])?;
                view = Some(view_box(tag.need("viewBox")?)?);
            }
            "/svg" => {}
            "path" if path.is_none() => {
                tag.only(&["d", "fill", "fill-rule"])?;
                if tag.need("fill")? != "currentColor" {
                    return Err("the path must be filled with currentColor".to_owned());
                }
                let even_odd = match tag.get("fill-rule") {
                    None | Some("nonzero") => false,
                    Some("evenodd") => true,
                    Some(other) => return Err(format!("fill-rule {other} is not known")),
                };
                path = Some((tag.need("d")?, even_odd));
            }
            "path" => return Err("there is more than one path".to_owned()),
            other => return Err(format!("<{other}> is not supported")),
        }
    }
    let view = view.ok_or("there is no <svg> element")?;
    let (d, even_odd) = path.ok_or("there is no path")?;
    Ok(Source { view, d, even_odd })
}

fn view_box(text: &str) -> Result<[f32; 4], String> {
    let numbers: Vec<f32> = text
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f32>().map_err(|_| part))
        .collect::<Result<_, _>>()
        .map_err(|part| format!("{part} in the view box is not a number"))?;
    match numbers[..] {
        [x, y, width, height]
            if numbers.iter().all(|number| number.is_finite()) && width > 0.0 && height > 0.0 =>
        {
            Ok([x, y, width, height])
        }
        _ => Err("the view box must be four numbers with a size".to_owned()),
    }
}

struct Tag<'a> {
    /// The name, with a leading `/` for a closing tag.
    name: &'a str,
    attributes: Vec<(&'a str, &'a str)>,
}

impl<'a> Tag<'a> {
    fn get(&self, name: &str) -> Option<&'a str> {
        self.attributes
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    }

    fn need(&self, name: &str) -> Result<&'a str, String> {
        self.get(name)
            .ok_or_else(|| format!("<{}> has no {name}", self.name))
    }

    fn only(&self, known: &[&str]) -> Result<(), String> {
        match self.attributes.iter().find(|(key, _)| !known.contains(key)) {
            Some((key, _)) => Err(format!("<{}> has {key}, which is not supported", self.name)),
            None => Ok(()),
        }
    }
}

/// Every tag of `text`, in order. Comments are skipped, and nothing but
/// white space may stand between tags.
fn tags(text: &str) -> Result<Vec<Tag<'_>>, String> {
    let mut found = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        if let Some(comment) = rest.strip_prefix("<!--") {
            let (_, after) = comment.split_once("-->").ok_or("a comment is not closed")?;
            rest = after.trim_start();
            continue;
        }
        let inner = rest
            .strip_prefix('<')
            .ok_or("there is text outside the tags")?;
        let (inner, after) = inner.split_once('>').ok_or("a tag is not closed")?;
        found.push(tag(inner.strip_suffix('/').unwrap_or(inner))?);
        rest = after.trim_start();
    }
    Ok(found)
}

/// Reads what stands between `<` and `>`.
fn tag(inner: &str) -> Result<Tag<'_>, String> {
    let inner = inner.trim();
    let name_end = inner.find(char::is_whitespace).unwrap_or(inner.len());
    let (name, mut rest) = inner.split_at(name_end);
    if name.is_empty() {
        return Err("a tag has no name".to_owned());
    }
    let mut attributes = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let (key, after) = rest
            .split_once('=')
            .ok_or_else(|| format!("<{name}> has an attribute without a value"))?;
        let (value, after) = after
            .trim_start()
            .strip_prefix('"')
            .and_then(|quoted| quoted.split_once('"'))
            .ok_or_else(|| format!("<{name}> has a value that is not in double quotes"))?;
        attributes.push((key.trim_end(), value));
        rest = after;
    }
    Ok(Tag { name, attributes })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLYPH: &str = r#"<!-- A comment with a > in it. -->
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <path fill="currentColor" d="M1 1h2v2z"/>
</svg>
"#;

    #[test]
    fn a_glyph_file_gives_its_view_box_and_its_path() {
        let source = read(GLYPH).unwrap();
        assert_eq!(source.view, [0.0, 0.0, 24.0, 24.0]);
        assert_eq!(source.d, "M1 1h2v2z");
        assert!(!source.even_odd);
    }

    #[test]
    fn the_fill_rule_is_read() {
        let text = GLYPH.replace("<path ", r#"<path fill-rule="evenodd" "#);
        assert!(read(&text).unwrap().even_odd);
        let text = GLYPH.replace("<path ", r#"<path fill-rule="odd" "#);
        assert!(read(&text).is_err());
    }

    #[test]
    fn whatever_is_not_understood_is_an_error() {
        let cases = [
            GLYPH.replace("currentColor", "#fff"),
            GLYPH.replace("<path ", r#"<path transform="scale(2)" "#),
            GLYPH.replace("<path ", r#"<path stroke="red" "#),
            GLYPH.replace("</svg>", "<circle r=\"2\"/></svg>"),
            GLYPH.replace("</svg>", "<path fill=\"currentColor\" d=\"M0 0\"/></svg>"),
            GLYPH.replace("</svg>", "text</svg>"),
            GLYPH.replace("0 0 24 24", "0 0 24"),
            GLYPH.replace("0 0 24 24", "0 0 0 24"),
            GLYPH.replace("0 0 24 24", "0 0 x 24"),
            GLYPH.replace(" viewBox=\"0 0 24 24\"", ""),
            GLYPH.replace("<svg ", "<svg onload=\"x()\" "),
            GLYPH.replace("d=\"M1 1h2v2z\"", ""),
            "<svg viewBox=\"0 0 24 24\"></svg>".to_owned(),
            "<path fill=\"currentColor\" d=\"M0 0\"/>".to_owned(),
            "<svg viewBox='0 0 24 24'></svg>".to_owned(),
            "<!-- never ends".to_owned(),
            "<svg".to_owned(),
        ];
        for text in cases {
            assert!(read(&text).is_err(), "{text}");
        }
    }
}
