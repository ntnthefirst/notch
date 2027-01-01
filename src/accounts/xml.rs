//! Reads the XML a calendar server answers with.
//!
//! Only what such an answer needs: elements with their namespace, their text
//! and the one attribute that matters. A document type is refused, and with
//! it every entity a document could define, so nothing in an answer can make
//! the reader open a file, ask a server or grow without end.

/// How deep elements may stand inside each other.
const MAX_DEPTH: usize = 32;
/// The most elements one answer may have.
const MAX_ELEMENTS: usize = 400_000;
/// The longest entity, such as `#x1F600`.
const MAX_ENTITY_BYTES: usize = 10;

/// The namespaces that mean something here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    Dav,
    CalDav,
    /// Extensions Apple's calendar server began and others took over.
    Server,
    Apple,
    Other,
}

impl Space {
    fn of(uri: &str) -> Self {
        match uri {
            "DAV:" => Self::Dav,
            "urn:ietf:params:xml:ns:caldav" => Self::CalDav,
            "http://calendarserver.org/ns/" => Self::Server,
            "http://apple.com/ns/ical/" => Self::Apple,
            _ => Self::Other,
        }
    }
}

/// An element.
#[derive(Default)]
pub struct Node {
    /// `None` only for an element that has no name yet.
    space: Option<Space>,
    name: String,
    /// The attribute `name`, when it has one.
    pub label: String,
    /// The text directly in it, put together.
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    pub fn is(&self, space: Space, name: &str) -> bool {
        self.space == Some(space) && self.name == name
    }

    /// The first child with this name.
    pub fn child(&self, space: Space, name: &str) -> Option<&Self> {
        self.children.iter().find(|child| child.is(space, name))
    }

    /// Every child with this name.
    pub fn all<'n>(&'n self, space: Space, name: &'n str) -> impl Iterator<Item = &'n Self> {
        self.children
            .iter()
            .filter(move |child| child.is(space, name))
    }
}

/// Reads a document and gives its outermost element. `None` when it is not
/// whole, not well formed, or has something in it no server should send.
pub fn parse(bytes: &[u8]) -> Option<Node> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut reader = Reader {
        rest: text.trim_start_matches('\u{feff}'),
        spaces: Vec::new(),
        open: Vec::new(),
        elements: 0,
    };
    let mut root = None;
    while !reader.rest.is_empty() {
        if let Some(node) = reader.step()? {
            // Only one element stands outermost.
            if root.replace(node).is_some() {
                return None;
            }
        }
    }
    reader.open.is_empty().then_some(root)?
}

struct Reader<'t> {
    rest: &'t str,
    /// The prefixes that are declared, with the depth they are declared at.
    spaces: Vec<(usize, &'t str, Space)>,
    /// The elements that are open, outermost first, with their name as it is
    /// written.
    open: Vec<(&'t str, Node)>,
    elements: usize,
}

impl<'t> Reader<'t> {
    /// Takes what is up to and with `end`, and gives what is before it.
    fn until(&mut self, end: &str) -> Option<&'t str> {
        let (before, after) = self.rest.split_once(end)?;
        self.rest = after;
        Some(before)
    }

    /// Reads one piece. Gives the outermost element once it is closed.
    fn step(&mut self) -> Option<Option<Node>> {
        if let Some(rest) = self.rest.strip_prefix("<?") {
            self.rest = rest;
            self.until("?>")?;
        } else if let Some(rest) = self.rest.strip_prefix("<!--") {
            self.rest = rest;
            self.until("-->")?;
        } else if let Some(rest) = self.rest.strip_prefix("<![CDATA[") {
            self.rest = rest;
            let text = self.until("]]>")?;
            self.open.last_mut()?.1.text.push_str(text);
        } else if self.rest.starts_with("<!") {
            return None;
        } else if let Some(rest) = self.rest.strip_prefix("</") {
            self.rest = rest;
            let name = self.until(">")?.trim_end();
            return self.close(name);
        } else if let Some(rest) = self.rest.strip_prefix('<') {
            self.rest = rest;
            return self.element();
        } else {
            let end = self.rest.find('<').unwrap_or(self.rest.len());
            let (text, rest) = self.rest.split_at(end);
            self.rest = rest;
            match self.open.last_mut() {
                Some((_, node)) => unescape(text, &mut node.text)?,
                None if text.trim().is_empty() => {}
                None => return None,
            }
        }
        Some(None)
    }

    /// Reads the start of an element, after its `<`.
    fn element(&mut self) -> Option<Option<Node>> {
        self.elements += 1;
        if self.open.len() >= MAX_DEPTH || self.elements > MAX_ELEMENTS {
            return None;
        }
        let depth = self.open.len();
        let end = self.rest.find([' ', '\t', '\r', '\n', '/', '>'])?;
        let (written, rest) = self.rest.split_at(end);
        self.rest = rest;
        let mut node = Node::default();
        let is_closed = loop {
            self.rest = self.rest.trim_start();
            if let Some(rest) = self.rest.strip_prefix("/>") {
                self.rest = rest;
                break true;
            }
            if let Some(rest) = self.rest.strip_prefix('>') {
                self.rest = rest;
                break false;
            }
            let name = self.until("=")?.trim();
            self.rest = self.rest.trim_start();
            let quote = if self.rest.starts_with('"') {
                "\""
            } else {
                "'"
            };
            self.rest = self.rest.strip_prefix(quote)?;
            let mut value = String::new();
            unescape(self.until(quote)?, &mut value)?;
            if name == "xmlns" {
                self.spaces.push((depth, "", Space::of(&value)));
            } else if let Some(prefix) = name.strip_prefix("xmlns:") {
                self.spaces.push((depth, prefix, Space::of(&value)));
            } else if name == "name" {
                node.label = value;
            }
        };
        let (prefix, name) = written.split_once(':').unwrap_or(("", written));
        if name.is_empty() {
            return None;
        }
        let declared = self
            .spaces
            .iter()
            .rev()
            .find(|(_, known, _)| *known == prefix);
        node.space = Some(declared.map_or(Space::Other, |(_, _, space)| *space));
        name.clone_into(&mut node.name);
        self.open.push((written, node));
        if is_closed {
            return self.close(written);
        }
        Some(None)
    }

    fn close(&mut self, written: &str) -> Option<Option<Node>> {
        let (name, node) = self.open.pop()?;
        if name != written {
            return None;
        }
        let depth = self.open.len();
        self.spaces.retain(|(at, _, _)| *at < depth);
        match self.open.last_mut() {
            Some((_, parent)) => {
                parent.children.push(node);
                Some(None)
            }
            None => Some(Some(node)),
        }
    }
}

/// Adds `text` to `out` with its entities put back: the five of XML itself
/// and characters by their number. Any other is a mistake.
fn unescape(text: &str, out: &mut String) -> Option<()> {
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        let end = after.find(';').filter(|end| *end <= MAX_ENTITY_BYTES)?;
        let entity = &after[..end];
        out.push(match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let number = entity.strip_prefix('#')?;
                let code = match number.strip_prefix('x') {
                    Some(digits) => u32::from_str_radix(digits, 16).ok()?,
                    None => number.parse().ok()?,
                };
                char::from_u32(code)?
            }
        });
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(())
}

/// Text as it goes into a document.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namespaces_count_and_prefixes_do_not() {
        let text = r#"<?xml version="1.0" encoding="utf-8"?>
            <!-- een opmerking -->
            <D:multistatus xmlns:D="DAV:" xmlns:x="urn:ietf:params:xml:ns:caldav">
              <D:response><D:href>/a</D:href></D:response>
              <response xmlns="DAV:"><href>/b &amp; c&#x21;</href>
                <x:comp name='VEVENT'/></response>
              <D:x xmlns:D="http://elders.example/"><D:href/></D:x>
              <D:response/>
            </D:multistatus>"#;
        let root = parse(text.as_bytes()).unwrap();
        assert!(root.is(Space::Dav, "multistatus"));
        let responses: Vec<&Node> = root.all(Space::Dav, "response").collect();
        assert_eq!(responses.len(), 3);
        let href = |node: &Node| node.child(Space::Dav, "href").unwrap().text.clone();
        assert_eq!(href(responses[0]), "/a");
        assert_eq!(href(responses[1]), "/b & c!");
        let comp = responses[1].child(Space::CalDav, "comp").unwrap();
        assert_eq!(comp.label, "VEVENT");
        // A prefix means what the nearest declaration says, and only there.
        assert_eq!(root.children[2].children.len(), 1);
        assert!(root.children[2].children[0].is(Space::Other, "href"));
    }

    #[test]
    fn text_in_cdata_is_taken_as_it_is() {
        let root = parse(b"<a>een <![CDATA[<b> & ]]>twee</a>").unwrap();
        assert_eq!(root.text, "een <b> & twee");
    }

    #[test]
    fn what_is_broken_or_dangerous_is_refused() {
        let deep = "<a>".repeat(MAX_DEPTH + 1) + &"</a>".repeat(MAX_DEPTH + 1);
        for bad in [
            "",
            "geen xml",
            "<a>",
            "<a></b>",
            "<a><b></a></b>",
            "<a/><b/>",
            "</a>",
            "<a b=c/>",
            "<a b='c/>",
            "<a>&nbsp;</a>",
            "<a>&#xD800;</a>",
            "<a>&amp</a>",
            "<!DOCTYPE a [<!ENTITY b SYSTEM \"file:///c:/x\">]><a>&b;</a>",
            "<a><!ELEMENT b></a>",
            "<a",
            "<",
            "< a/>",
            deep.as_str(),
        ] {
            assert!(parse(bad.as_bytes()).is_none(), "{bad}");
        }
        assert!(parse(b"<a>\xff</a>").is_none());
    }

    #[test]
    fn no_cut_of_an_answer_makes_it_panic() {
        let text = "<D:a xmlns:D=\"DAV:\"><!-- x --><b c='d'>\u{e9}&#233;</b><![CDATA[x]]></D:a>";
        assert!(parse(text.as_bytes()).is_some());
        for end in 0..text.len() {
            assert!(parse(&text.as_bytes()[..end]).is_none(), "{end}");
        }
    }

    #[test]
    fn text_that_is_escaped_comes_back() {
        let text = "a<b> & \"c\" 'd'";
        let document = format!("<x y=\"{0}\">{0}</x>", escape(text));
        assert_eq!(parse(document.as_bytes()).unwrap().text, text);
    }
}
