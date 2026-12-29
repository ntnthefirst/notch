//! Just enough XML to read an icon drawing: elements, attributes and
//! comments. Anything else is refused, so nothing in a source file is ever
//! silently ignored.

/// One element with what it carries.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Element>,
    /// The line the element starts on, counted from one.
    pub line: usize,
}

impl Element {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// Reads a document with exactly one root element.
pub fn parse(text: &str) -> Result<Element, String> {
    let mut reader = Reader {
        rest: text,
        line: 1,
    };
    reader.skip_filler()?;
    let root = reader.element()?;
    reader.skip_filler()?;
    if reader.rest.is_empty() {
        Ok(root)
    } else {
        Err(reader.fail("there is something after the root element"))
    }
}

struct Reader<'a> {
    rest: &'a str,
    line: usize,
}

impl Reader<'_> {
    fn fail(&self, what: &str) -> String {
        format!("line {}: {what}", self.line)
    }

    /// Moves past `count` bytes, keeping the line number right.
    fn advance(&mut self, count: usize) {
        let (passed, rest) = self.rest.split_at(count);
        self.line += passed.matches('\n').count();
        self.rest = rest;
    }

    fn eat(&mut self, token: &str) -> bool {
        let found = self.rest.starts_with(token);
        if found {
            self.advance(token.len());
        }
        found
    }

    fn skip_space(&mut self) {
        let trimmed = self.rest.trim_start();
        self.advance(self.rest.len() - trimmed.len());
    }

    /// Skips white space and comments between elements.
    fn skip_filler(&mut self) -> Result<(), String> {
        loop {
            self.skip_space();
            if !self.eat("<!--") {
                return Ok(());
            }
            match self.rest.find("-->") {
                Some(end) => self.advance(end + "-->".len()),
                None => return Err(self.fail("a comment is not closed")),
            }
        }
    }

    fn name(&mut self) -> Result<String, String> {
        let length = self
            .rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.')))
            .unwrap_or(self.rest.len());
        if length == 0 {
            return Err(self.fail("a name is expected here"));
        }
        let name = self.rest[..length].to_owned();
        self.advance(length);
        Ok(name)
    }

    fn element(&mut self) -> Result<Element, String> {
        let line = self.line;
        if !self.eat("<") {
            return Err(self.fail("an element is expected here; text is not supported"));
        }
        let name = self.name()?;
        let mut element = Element {
            name,
            attributes: Vec::new(),
            children: Vec::new(),
            line,
        };
        loop {
            self.skip_space();
            if self.eat("/>") {
                return Ok(element);
            }
            if self.eat(">") {
                break;
            }
            let (key, value) = self.attribute()?;
            if element.attribute(&key).is_some() {
                return Err(self.fail(&format!("attribute {key} is given twice")));
            }
            element.attributes.push((key, value));
        }
        self.children(&mut element)?;
        Ok(element)
    }

    fn attribute(&mut self) -> Result<(String, String), String> {
        let key = self.name()?;
        self.skip_space();
        if !self.eat("=") {
            return Err(self.fail(&format!("attribute {key} has no value")));
        }
        self.skip_space();
        let quote = match self.rest.chars().next() {
            Some(quote @ ('"' | '\'')) => quote,
            _ => return Err(self.fail(&format!("the value of {key} is not quoted"))),
        };
        self.advance(1);
        let Some(length) = self.rest.find(quote) else {
            return Err(self.fail(&format!("the value of {key} is not closed")));
        };
        let value = self.rest[..length].to_owned();
        if value.contains(['&', '<']) {
            return Err(self.fail(&format!("the value of {key} uses an unsupported character")));
        }
        self.advance(length + 1);
        Ok((key, value))
    }

    /// Reads child elements up to and including the closing tag.
    fn children(&mut self, parent: &mut Element) -> Result<(), String> {
        loop {
            self.skip_filler()?;
            if self.eat("</") {
                let name = self.name()?;
                self.skip_space();
                if name != parent.name || !self.eat(">") {
                    return Err(self.fail(&format!("</{}> is expected here", parent.name)));
                }
                return Ok(());
            }
            if self.rest.is_empty() {
                return Err(self.fail(&format!("<{}> is not closed", parent.name)));
            }
            parent.children.push(self.element()?);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elements_attributes_and_comments_are_read() {
        let root = parse(
            "<!-- a drawing -->\n<svg width=\"24\" kind='plain'>\n  <path d=\"M0 0\"/>\n  \
             <!-- note -->\n  <g><line x1=\"1\"/></g>\n</svg>\n",
        )
        .unwrap();
        assert_eq!(root.name, "svg");
        assert_eq!(root.line, 2);
        assert_eq!(root.attribute("width"), Some("24"));
        assert_eq!(root.attribute("kind"), Some("plain"));
        assert_eq!(root.attribute("height"), None);
        assert_eq!(root.children.len(), 2);
        assert_eq!(root.children[0].attribute("d"), Some("M0 0"));
        assert_eq!(root.children[0].line, 3);
        assert_eq!(root.children[1].children[0].name, "line");
    }

    #[test]
    fn what_is_not_supported_is_refused_with_its_line() {
        for (text, expected) in [
            ("<svg>\n<a>text</a></svg>", "line 2: an element is expected"),
            (
                "<svg a=\"1\" a=\"2\"/>",
                "line 1: attribute a is given twice",
            ),
            ("<svg a=1/>", "line 1: the value of a is not quoted"),
            ("<svg a=\"1/>", "line 1: the value of a is not closed"),
            ("<svg a=\"&amp;\"/>", "unsupported character"),
            ("<svg>\n<a/>\n", "line 3: <svg> is not closed"),
            ("<svg><a></b></svg>", "</a> is expected here"),
            ("<svg/><svg/>", "something after the root element"),
            ("<svg><!-- open</svg>", "a comment is not closed"),
            ("<?xml version=\"1.0\"?><svg/>", "a name is expected here"),
            ("", "an element is expected here"),
        ] {
            let error = parse(text).unwrap_err();
            assert!(error.contains(expected), "{text:?} gave {error:?}");
        }
    }
}
