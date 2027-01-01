//! What is asked of a calendar server, and how its answers are read.

use super::xml::{self, Node, Space, escape};
use crate::calendar::date::Date;

/// The longest path of something on a server that is kept.
pub const MAX_HREF_BYTES: usize = 1_024;
/// The longest name of a version, and of a state of a whole calendar.
pub const MAX_TAG_BYTES: usize = 1_024;

const OK: u16 = 200;

/// Who the user is, and where their calendars are when the server says so
/// right away.
pub const PRINCIPAL: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:current-user-principal/><c:calendar-home-set/></d:prop></d:propfind>"#;

/// The calendars, with the name of the state each is in.
pub const CALENDARS: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:s="http://calendarserver.org/ns/" xmlns:a="http://apple.com/ns/ical/"><d:prop><d:resourcetype/><d:displayname/><a:calendar-color/><c:supported-calendar-component-set/><d:current-user-privilege-set/><s:getctag/><d:sync-token/></d:prop></d:propfind>"#;

/// What changed since the state named `token`.
pub fn changes_since(token: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<d:sync-collection xmlns:d="DAV:"><d:sync-token>{}</d:sync-token><d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>"#,
        escape(token)
    )
}

/// The versions of every event between two days.
pub fn events_between(from: Date, to: Date) -> String {
    let day = |day: Date| {
        format!(
            "{:04}{:02}{:02}T000000Z",
            day.year(),
            day.month(),
            day.day()
        )
    };
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:getetag/></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"><c:time-range start="{}" end="{}"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#,
        day(from),
        day(to)
    )
}

/// The events at these paths, whole.
pub fn events_at(hrefs: &[String]) -> String {
    let hrefs = hrefs
        .iter()
        .map(|href| format!("<d:href>{}</d:href>", escape(href)));
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<c:calendar-multiget xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:getetag/><c:calendar-data/></d:prop>{}</c:calendar-multiget>"#,
        hrefs.collect::<String>()
    )
}

/// What a server said about one thing.
pub struct Item {
    /// Where it is: a path, or a whole address.
    pub href: String,
    /// The status of the thing itself, when that is all that is said.
    pub status: Option<u16>,
    /// The properties that were found.
    props: Vec<Node>,
}

impl Item {
    pub fn prop(&self, space: Space, name: &str) -> Option<&Node> {
        self.props.iter().find(|prop| prop.is(space, name))
    }

    /// The text of a property, when it has any.
    pub fn text(&self, space: Space, name: &str) -> Option<&str> {
        let text = self.prop(space, name)?.text.trim();
        (!text.is_empty()).then_some(text)
    }

    /// The name of its version.
    pub fn etag(&self) -> Option<String> {
        tag(self.text(Space::Dav, "getetag")?)
    }
}

/// An answer about a number of things.
pub struct Many {
    pub items: Vec<Item>,
    /// The name of the state this answer brings the asker to.
    pub token: Option<String>,
}

/// Reads an answer with the status 207. `None` when it is not one.
pub fn read(body: &[u8]) -> Option<Many> {
    let root = xml::parse(body)?;
    if !root.is(Space::Dav, "multistatus") {
        return None;
    }
    let token = root.child(Space::Dav, "sync-token");
    let token = token.and_then(|token| tag(token.text.trim()));
    let mut items = Vec::new();
    for mut node in root.children {
        if !node.is(Space::Dav, "response") {
            continue;
        }
        let Some(href) = node.child(Space::Dav, "href").map(|href| href.text.trim()) else {
            continue;
        };
        if href.is_empty() || href.len() > MAX_HREF_BYTES {
            continue;
        }
        let href = href.to_owned();
        let status = node.child(Space::Dav, "status").and_then(status);
        let mut props = Vec::new();
        for part in &mut node.children {
            let found = part.child(Space::Dav, "status").and_then(self::status);
            if part.is(Space::Dav, "propstat") && found.is_none_or(|status| status == OK) {
                for prop in &mut part.children {
                    if prop.is(Space::Dav, "prop") {
                        props.append(&mut prop.children);
                    }
                }
            }
        }
        items.push(Item {
            href,
            status,
            props,
        });
    }
    Some(Many { items, token })
}

/// The number in a line such as `HTTP/1.1 404 Not Found`.
fn status(node: &Node) -> Option<u16> {
    node.text.split_whitespace().nth(1)?.parse().ok()
}

/// The name of a version or a state, if it is fit to be sent back: short
/// and plain. A weak version is named as the strong one, since a change is
/// never made for a weak one.
pub fn tag(text: &str) -> Option<String> {
    let text = text.trim();
    let text = text.strip_prefix("W/").unwrap_or(text);
    let plain = |byte: u8| byte == b' ' || byte.is_ascii_graphic();
    let fits = !text.is_empty() && text.len() <= MAX_TAG_BYTES;
    (fits && text.bytes().all(plain)).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::testing::date;

    #[test]
    fn only_what_was_found_is_read() {
        let body = br#"<multistatus xmlns="DAV:"><response><href>/c/1.ics</href>
            <propstat><prop><getetag>W/"een"</getetag></prop><status>HTTP/1.1 200 OK</status></propstat>
            <propstat><prop><displayname>fout</displayname></prop><status>HTTP/1.1 404 Not Found</status></propstat>
            </response><response><href>/c/2.ics</href><status>HTTP/1.1 404 Not Found</status></response>
            <response><href> </href></response>
            <sync-token>http://x/7</sync-token></multistatus>"#;
        let many = read(body).unwrap();
        assert_eq!(many.token.as_deref(), Some("http://x/7"));
        assert_eq!(many.items.len(), 2);
        assert_eq!(many.items[0].etag().as_deref(), Some("\"een\""));
        assert!(many.items[0].text(Space::Dav, "displayname").is_none());
        assert_eq!(many.items[1].status, Some(404));
    }

    #[test]
    fn something_else_is_not_an_answer() {
        for body in [
            "",
            "<html/>",
            "<multistatus/>",
            "<multistatus xmlns='DAV:'>",
        ] {
            assert!(read(body.as_bytes()).is_none(), "{body}");
        }
    }

    #[test]
    fn what_is_asked_is_well_formed_whatever_is_in_it() {
        let hrefs = vec!["/a&b/<1>.ics".to_owned()];
        let (from, to) = (date(2025, 1, 1), date(2028, 2, 3));
        for body in [
            PRINCIPAL.to_owned(),
            CALENDARS.to_owned(),
            changes_since("a\"&<b>"),
            events_between(from, to),
            events_at(&hrefs),
        ] {
            assert!(xml::parse(body.as_bytes()).is_some(), "{body}");
        }
        assert!(events_between(from, to).contains("start=\"20250101T000000Z\" end=\"20280203"));
    }

    #[test]
    fn a_name_that_could_be_a_header_of_its_own_is_not_kept() {
        assert!(tag("\"a\"\r\nX: y").is_none());
        assert!(tag("").is_none());
        assert!(tag(&"a".repeat(MAX_TAG_BYTES + 1)).is_none());
    }
}
