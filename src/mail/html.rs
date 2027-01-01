//! Turns the HTML of a message into plain text. This is no browser: it
//! knows which tags begin a line, what a link is, and what to leave out.
//! Pictures, styles, scripts and forms are left out, and nothing is ever
//! fetched.

use super::body::Writer;
use crate::theme::mail::MAX_SKIPS;

/// What is inside these is not text.
const HIDDEN: [&str; 8] = [
    "head", "style", "script", "title", "template", "svg", "select", "noscript",
];
/// These stand apart from what is around them.
const APART: [&str; 13] = [
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "table",
    "blockquote",
    "hr",
    "pre",
];
/// These begin a line.
const LINES: [&str; 11] = [
    "div", "tr", "li", "dt", "dd", "section", "article", "header", "footer", "center", "address",
];

const ENTITIES: [(&str, &str); 32] = [
    ("amp", "&"),
    ("lt", "<"),
    ("gt", ">"),
    ("quot", "\""),
    ("apos", "'"),
    ("nbsp", " "),
    ("ensp", " "),
    ("emsp", " "),
    ("thinsp", " "),
    ("euro", "\u{20ac}"),
    ("pound", "\u{a3}"),
    ("cent", "\u{a2}"),
    ("copy", "\u{a9}"),
    ("reg", "\u{ae}"),
    ("trade", "\u{2122}"),
    ("hellip", "\u{2026}"),
    ("ndash", "\u{2013}"),
    ("mdash", "\u{2014}"),
    ("lsquo", "\u{2018}"),
    ("rsquo", "\u{2019}"),
    ("ldquo", "\u{201c}"),
    ("rdquo", "\u{201d}"),
    ("laquo", "\u{ab}"),
    ("raquo", "\u{bb}"),
    ("bull", "\u{2022}"),
    ("middot", "\u{b7}"),
    ("deg", "\u{b0}"),
    ("times", "\u{d7}"),
    ("frac12", "\u{bd}"),
    ("szlig", "\u{df}"),
    ("zwnj", ""),
    ("shy", ""),
];

/// The letters with a mark that have names, such as `eacute`: the letter,
/// then the mark as the character that puts it there.
const MARKS: [(&str, &str, &str); 7] = [
    (
        "grave",
        "AEIOUaeiou",
        "\u{c0}\u{c8}\u{cc}\u{d2}\u{d9}\u{e0}\u{e8}\u{ec}\u{f2}\u{f9}",
    ),
    (
        "acute",
        "AEIOUaeiou",
        "\u{c1}\u{c9}\u{cd}\u{d3}\u{da}\u{e1}\u{e9}\u{ed}\u{f3}\u{fa}",
    ),
    (
        "circ",
        "AEIOUaeiou",
        "\u{c2}\u{ca}\u{ce}\u{d4}\u{db}\u{e2}\u{ea}\u{ee}\u{f4}\u{fb}",
    ),
    (
        "uml",
        "AEIOUaeiou",
        "\u{c4}\u{cb}\u{cf}\u{d6}\u{dc}\u{e4}\u{eb}\u{ef}\u{f6}\u{fc}",
    ),
    ("tilde", "ANOano", "\u{c3}\u{d1}\u{d5}\u{e3}\u{f1}\u{f5}"),
    ("cedil", "Cc", "\u{c7}\u{e7}"),
    ("ring", "Aa", "\u{c5}\u{e5}"),
];

/// The longest name of a character that is looked for.
const MAX_ENTITY: usize = 10;

/// A link that was begun and not ended.
struct Anchor {
    from: (usize, usize),
    address: String,
    /// What the picture in it is said to show.
    picture: String,
}

pub(super) fn read(html: &str, writer: &mut Writer) {
    let mut rest = html;
    let mut anchor: Option<Anchor> = None;
    let mut skips = 0;
    while let Some(at) = rest.find('<') {
        words(&rest[..at], writer);
        rest = &rest[at..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let Some(tag) = Tag::read(rest) else {
            writer.letter('<');
            rest = &rest[1..];
            continue;
        };
        rest = &rest[tag.length..];
        if !tag.closes && skips < MAX_SKIPS && tag.is_hidden() {
            skips += 1;
            rest = after(rest, &tag.name).unwrap_or(rest);
            continue;
        }
        if tag.name == "a" {
            if let Some(Anchor {
                from,
                address,
                picture,
            }) = anchor.take()
            {
                writer.link(from, &address, &picture);
            }
            if !tag.closes {
                let address = tag.value("href").map(unescaped);
                anchor = address.map(|address| Anchor {
                    from: writer.mark(),
                    address,
                    picture: String::new(),
                });
            }
        } else if let ("img", Some(anchor)) = (tag.name.as_str(), &mut anchor) {
            let said = tag.value("alt").map(unescaped);
            anchor.picture = said.unwrap_or_default();
        }
        tag.write(writer);
    }
    words(rest, writer);
    if let Some(anchor) = anchor {
        writer.link(anchor.from, &anchor.address, &anchor.picture);
    }
}

struct Tag<'a> {
    /// In small letters.
    name: String,
    closes: bool,
    inside: &'a str,
    /// How much of the text it takes, with its brackets.
    length: usize,
}

impl<'a> Tag<'a> {
    /// Reads the tag at the start of `text`. `None` when it is no tag but
    /// only a bracket.
    fn read(text: &'a str) -> Option<Self> {
        let inner = text.strip_prefix('<')?;
        let closes = inner.starts_with('/');
        let inner = inner.strip_prefix('/').unwrap_or(inner);
        if !inner.starts_with(|first: char| first.is_ascii_alphabetic() || "!?".contains(first)) {
            return None;
        }
        // A bracket between quotes does not end it.
        let mut quote = None;
        let end = inner.char_indices().find(|(_, letter)| match quote {
            Some(open) => {
                if *letter == open {
                    quote = None;
                }
                false
            }
            None => {
                let before = matches!(letter, '"' | '\'');
                quote = before.then_some(*letter);
                *letter == '>'
            }
        });
        // One that never ends was cut off.
        let end = end.map_or(inner.len(), |(at, _)| at);
        let inside = &inner[..end];
        let name = inside.split(|letter: char| !letter.is_ascii_alphanumeric());
        let length = text.len() - inner.len() + end + 1;
        Some(Self {
            name: name.into_iter().next()?.to_ascii_lowercase(),
            closes,
            inside,
            length: length.min(text.len()),
        })
    }

    /// The value of an attribute.
    fn value(&self, name: &str) -> Option<&'a str> {
        let mut rest = self.inside;
        while let Some(at) = rest.find('=') {
            let (before, after) = rest.split_at(at);
            let after = after[1..].trim_start();
            let named = before.trim_end().rsplit(char::is_whitespace).next()?;
            let (value, left) = match after.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    after[1..].split_once(quote).unwrap_or((&after[1..], ""))
                }
                _ => after.split_at(after.find(char::is_whitespace).unwrap_or(after.len())),
            };
            if named.eq_ignore_ascii_case(name) {
                return Some(value);
            }
            rest = left;
        }
        None
    }

    fn is_hidden(&self) -> bool {
        let style = || {
            let style = self.value("style").unwrap_or_default();
            let bare: String = style.chars().filter(|c| !c.is_whitespace()).collect();
            bare.to_ascii_lowercase().contains("display:none")
        };
        HIDDEN.contains(&self.name.as_str()) || (self.name != "img" && style())
    }

    /// The lines it begins or ends.
    fn write(&self, writer: &mut Writer) {
        let name = self.name.as_str();
        if name == "br" {
            writer.skip();
        } else if APART.contains(&name) {
            writer.paragraph();
        } else if LINES.contains(&name) {
            writer.line();
        } else if matches!(name, "td" | "th") {
            writer.letter(' ');
        }
        if name == "li" && !self.closes {
            writer.letter('\u{2022}');
            writer.letter(' ');
        }
    }
}

/// What follows the end of the element `name` that `text` is inside of.
fn after<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let mut depth = 1;
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let Some(tag) = Tag::read(rest).filter(|tag| tag.name == name) else {
            rest = &rest[1..];
            continue;
        };
        rest = &rest[tag.length..];
        depth = if tag.closes { depth - 1 } else { depth + 1 };
        if depth == 0 {
            return Some(rest);
        }
    }
    None
}

fn words(text: &str, writer: &mut Writer) {
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        rest[..at].chars().for_each(|letter| writer.letter(letter));
        rest = &rest[at..];
        let (said, length) = entity(rest).unwrap_or_else(|| ("&".to_owned(), 1));
        said.chars().for_each(|letter| writer.letter(letter));
        rest = &rest[length..];
    }
    rest.chars().for_each(|letter| writer.letter(letter));
}

fn unescaped(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        plain.push_str(&rest[..at]);
        rest = &rest[at..];
        let (said, length) = entity(rest).unwrap_or_else(|| ("&".to_owned(), 1));
        plain.push_str(&said);
        rest = &rest[length..];
    }
    plain + rest
}

/// The character that is written out at the start of `text`, and how many
/// bytes that takes.
fn entity(text: &str) -> Option<(String, usize)> {
    let end = text
        .bytes()
        .take(MAX_ENTITY + 2)
        .position(|byte| byte == b';')?;
    let name = &text[1..end];
    let length = end + 1;
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(digits) => u32::from_str_radix(digits, 16).ok()?,
            None => number.parse().ok()?,
        };
        return Some((char::from_u32(code)?.to_string(), length));
    }
    let known = ENTITIES.iter().find(|(known, _)| *known == name);
    if let Some((_, said)) = known {
        return Some(((*said).to_owned(), length));
    }
    let first = name.chars().next()?;
    let (_, letters, marked) = MARKS
        .iter()
        .find(|(mark, _, _)| Some(*mark) == name.get(1..))?;
    let at = letters.find(first)?;
    Some((marked.chars().nth(at)?.to_string(), length))
}
