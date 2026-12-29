//! Just enough XML to walk the tags of an SVG file. Text between tags,
//! comments and declarations are skipped.

use super::SvgError;

/// How a tag relates to what follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `<name>`: its content follows.
    Open,
    /// `</name>`.
    Close,
    /// `<name/>`: it has no content.
    Empty,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag<'a> {
    pub name: &'a str,
    pub kind: Kind,
    attributes: Vec<(&'a str, &'a str)>,
}

impl<'a> Tag<'a> {
    /// The value of an attribute, when the tag has it.
    pub fn get(&self, name: &str) -> Option<&'a str> {
        self.attributes
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    }

    /// The value of an attribute the tag cannot do without.
    pub fn need(&self, name: &str) -> Result<&'a str, SvgError> {
        self.get(name)
            .ok_or_else(|| SvgError::new(format!("<{}> has no {name}", self.name)))
    }

    /// Fails when the tag has an attribute that is not in `known`. What
    /// this reader does not understand it must not silently draw wrong.
    pub fn only(&self, known: &[&str]) -> Result<(), SvgError> {
        match self.attributes.iter().find(|(key, _)| !known.contains(key)) {
            Some((key, _)) => Err(SvgError::new(format!(
                "<{}> has {key}, which is not supported",
                self.name
            ))),
            None => Ok(()),
        }
    }
}

/// Every tag of `text`, in order.
pub fn tags(text: &str) -> Result<Vec<Tag<'_>>, SvgError> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        let (skip, end) = if rest.starts_with("<!--") {
            (true, "-->")
        } else if rest.starts_with("<?") {
            (true, "?>")
        } else {
            (rest.starts_with("<!"), ">")
        };
        let length = rest
            .find(end)
            .ok_or_else(|| SvgError::new("a tag is not closed"))?;
        if !skip {
            found.push(tag(&rest[1..length])?);
        }
        rest = &rest[length + end.len()..];
    }
    Ok(found)
}

/// Reads what stands between `<` and `>`.
fn tag(inner: &str) -> Result<Tag<'_>, SvgError> {
    let (inner, kind) = if let Some(name) = inner.strip_prefix('/') {
        (name, Kind::Close)
    } else if let Some(open) = inner.strip_suffix('/') {
        (open, Kind::Empty)
    } else {
        (inner, Kind::Open)
    };
    let inner = inner.trim();
    let name_end = inner.find(char::is_whitespace).unwrap_or(inner.len());
    let (name, mut rest) = inner.split_at(name_end);
    if name.is_empty() {
        return Err(SvgError::new("a tag has no name"));
    }
    let mut attributes = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let (key, value, after) = attribute(rest)
            .ok_or_else(|| SvgError::new(format!("<{name}> has an attribute without a value")))?;
        attributes.push((key, value));
        rest = after;
    }
    Ok(Tag {
        name,
        kind,
        attributes,
    })
}

/// Splits `key="value"` off the front: the key, the value, and the rest.
fn attribute(text: &str) -> Option<(&str, &str, &str)> {
    let (key, after) = text.split_once('=')?;
    let after = after.trim_start();
    let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let (value, rest) = after[1..].split_once(quote)?;
    Some((key.trim_end(), value, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_come_in_order_with_their_kind() {
        let found = tags("<a x='1'><b y=\"2\" z = \"3\"/>text</a>").unwrap();
        let kinds: Vec<(&str, Kind)> = found.iter().map(|tag| (tag.name, tag.kind)).collect();
        assert_eq!(
            kinds,
            [("a", Kind::Open), ("b", Kind::Empty), ("a", Kind::Close)]
        );
        assert_eq!(found[0].get("x"), Some("1"));
        assert_eq!(found[1].get("y"), Some("2"));
        assert_eq!(found[1].get("z"), Some("3"));
        assert_eq!(found[1].get("x"), None);
    }

    #[test]
    fn comments_and_declarations_are_skipped() {
        let text = "<?xml version=\"1.0\"?><!-- <not a=\"tag\"> --><!DOCTYPE svg><svg/>";
        let found = tags(text).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "svg");
    }

    #[test]
    fn attributes_may_span_lines() {
        let found = tags("<path\n  d=\"M0 0\n L1 1\"\n  fill=\"#000\"\n/>").unwrap();
        assert_eq!(found[0].get("d"), Some("M0 0\n L1 1"));
        assert_eq!(found[0].get("fill"), Some("#000"));
    }

    #[test]
    fn a_missing_attribute_is_named() {
        let found = tags("<path/>").unwrap();
        let error = found[0].need("d").unwrap_err();
        assert_eq!(error.to_string(), "<path> has no d");
    }

    #[test]
    fn an_unknown_attribute_is_named() {
        let found = tags("<path d='' stroke='red'/>").unwrap();
        assert!(found[0].only(&["d"]).is_err());
        assert!(found[0].only(&["d", "stroke"]).is_ok());
    }

    #[test]
    fn broken_tags_are_errors() {
        assert!(tags("<svg").is_err());
        assert!(tags("<!-- never ends").is_err());
        assert!(tags("<a b>").is_err());
        assert!(tags("<a b=c>").is_err());
        assert!(tags("< >").is_err());
    }
}
