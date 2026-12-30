//! Finds the link to the meeting of an event, and says when it can be
//! joined.
//!
//! Invitations put the link anywhere: in the place, in the description
//! between other links, or in the link of the event itself. [`find`] looks
//! through all three and gives the first link that leads to a meeting of a
//! service it knows.
//!
//! A link is only taken when it is `https` and its host is one of a fixed
//! list: the host itself, or for services that give every customer a name
//! of their own (`company.zoom.us`) a name that ends in the whole domain.
//! Nothing is matched by looking for a word in the link, so
//! `zoom.us.evil.example` and `evil.example/zoom.us/j/1` are not Zoom.
//! Links with a user name, a port or a backslash in them are refused: those
//! are the ways to make a link look like it goes somewhere else.

use std::fmt;

use super::date::{Span, Timestamp};
use super::event::Event;
use super::limits::{JOIN_LEAD_MINUTES, MAX_ID_CHARS};
use crate::strings::{Lang, Text};

#[cfg(test)]
mod tests;

/// A service that hosts meetings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Service {
    Teams,
    Zoom,
    Meet,
    Webex,
    Jitsi,
    Whereby,
}

impl Service {
    /// What the button that joins the meeting says.
    pub fn label(self, lang: Lang) -> &'static str {
        let text = match self {
            Self::Teams => Text::JoinTeams,
            Self::Zoom => Text::JoinZoom,
            Self::Meet => Text::JoinMeet,
            Self::Webex => Text::JoinWebex,
            Self::Jitsi => Text::JoinJitsi,
            Self::Whereby => Text::JoinWhereby,
        };
        text.get(lang)
    }
}

/// A link to a meeting that was checked: `https`, to a host of the
/// service, without anything that hides where it goes.
#[derive(Clone, PartialEq, Eq)]
pub struct JoinLink {
    service: Service,
    link: String,
}

impl JoinLink {
    pub fn service(&self) -> Service {
        self.service
    }

    /// The link, to hand to the browser.
    pub fn as_str(&self) -> &str {
        &self.link
    }
}

/// Leaves the link out: whoever has it can walk into the meeting.
impl fmt::Debug for JoinLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JoinLink")
            .field("service", &self.service)
            .finish_non_exhaustive()
    }
}

/// The meeting link of an event. The link of the event itself goes first,
/// then its place, then its description.
pub fn find(event: &Event) -> Option<JoinLink> {
    [&event.url, &event.location, &event.description]
        .into_iter()
        .find_map(|text| find_in(text))
}

/// The first meeting link in a text. A link inside another link, as a
/// page that sends its visitors on carries one, is not looked at: where
/// that ends up is up to the page.
pub fn find_in(text: &str) -> Option<JoinLink> {
    let mut rest = text;
    while let Some(at) = scheme(rest) {
        let from = &rest[at..];
        let end = from.find(ends_link).unwrap_or(from.len());
        let link = from[..end].trim_end_matches(TRAILING);
        if let Some(found) = check(link) {
            return Some(found);
        }
        rest = &from[end..];
    }
    None
}

/// Whether the meeting of an occurrence can be joined now: from a few
/// minutes before it starts until it ends.
pub fn can_join(now: Timestamp, start: Timestamp, end: Timestamp) -> bool {
    now >= opens(start) && now < end
}

/// The moment from which a meeting that starts at `start` can be joined,
/// for whoever sets a timer to show the button.
pub fn opens(start: Timestamp) -> Timestamp {
    start.plus(-Span::minutes(JOIN_LEAD_MINUTES))
}

const SCHEME: &str = "https://";

/// What a sentence puts after a link without it being part of the link.
const TRAILING: &[char] = &['.', ',', ';', ':', '!', '?', ')', ']', '}', '\''];

/// Where the next `https://` starts, in any case.
fn scheme(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    (0..bytes.len().saturating_sub(SCHEME.len() - 1))
        .find(|&at| bytes[at..at + SCHEME.len()].eq_ignore_ascii_case(SCHEME.as_bytes()))
}

fn ends_link(c: char) -> bool {
    c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"')
}

/// The link as a meeting link, when it is one. `link` starts with the
/// scheme.
fn check(link: &str) -> Option<JoinLink> {
    let plain = |c: char| c.is_ascii_graphic() && c != '\\';
    if link.len() > MAX_ID_CHARS || !link.chars().all(plain) {
        return None;
    }
    let after = &link[SCHEME.len()..];
    let host_end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let (host, rest) = after.split_at(host_end);
    // Only letters, digits, dots and dashes: no user name before an `@`,
    // no port, nothing encoded.
    let named = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    if host.is_empty() || !host.chars().all(named) {
        return None;
    }
    let host = host.to_ascii_lowercase();
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let service = service(&host, path)?;
    Some(JoinLink {
        service,
        link: format!("{SCHEME}{host}{rest}"),
    })
}

/// The service a host and a path lead to a meeting of.
fn service(host: &str, path: &str) -> Option<Service> {
    let mut parts = path.split('/').skip(1).filter(|part| !part.is_empty());
    let first = parts.next()?;
    let second = parts.next();
    let third = parts.next();
    let within = |domain: &str| {
        host.strip_suffix(domain)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'))
    };
    match host {
        "teams.microsoft.com" | "teams.live.com" => {
            let join = first == "l" && second == Some("meetup-join") && third.is_some();
            (join || (first == "meet" && second.is_some())).then_some(Service::Teams)
        }
        "meet.google.com" => {
            let lookup = first == "lookup" && second.is_some();
            (lookup || (is_meet_code(first) && second.is_none())).then_some(Service::Meet)
        }
        "meet.jit.si" => second.is_none().then_some(Service::Jitsi),
        _ if within("zoom.us") || within("zoomgov.com") => {
            let room = ["j", "my", "w", "s"].contains(&first) && second.is_some();
            let web = first == "wc" && second == Some("join") && third.is_some();
            (room || web).then_some(Service::Zoom)
        }
        // Every customer of Webex has a site of its own under the domain.
        _ if within("webex.com") && host != "webex.com" && host != "www.webex.com" => {
            let join = |part: &str| ["meet", "join", "m", "j.php", "wbxmjs"].contains(&part);
            (join(first) || second.is_some_and(join)).then_some(Service::Webex)
        }
        _ if within("whereby.com") && host != "www.whereby.com" => {
            second.is_none().then_some(Service::Whereby)
        }
        _ => None,
    }
}

/// A code of Google Meet: `abc-defg-hij`.
fn is_meet_code(part: &str) -> bool {
    let groups: Vec<&str> = part.split('-').collect();
    let letters = |group: &&str| !group.is_empty() && group.bytes().all(|b| b.is_ascii_lowercase());
    groups.len() == 3 && groups.iter().all(letters)
}
