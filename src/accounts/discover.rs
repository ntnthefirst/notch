//! Finds the calendars of an account: who the user is for the server, where
//! their calendars are, and what those are called.

use super::dav::{self, Item};
use super::door::Door;
use super::xml::Space;
use crate::calendar::limits::MAX_TITLE_CHARS;
use crate::calendar::sync::Failure;
use crate::net::HttpsUrl;
use crate::theme::calendar::COLOURS;

/// The most calendars of one account that are shown.
pub const MAX_FOUND: usize = 64;
const MANY: u16 = 207;

/// A calendar of an account as the server has it.
#[derive(Clone, PartialEq, Eq)]
pub struct Seen {
    pub url: String,
    pub name: String,
    /// The colour of the palette nearest to the one it has there.
    pub colour: Option<u8>,
    /// Whether the user may change what is in it.
    pub writable: bool,
    /// What the server calls the state it is in.
    pub ctag: String,
    pub token: String,
}

impl Seen {
    /// Whether this is the calendar that was at `url`. Its server may have
    /// another name by now, since a provider spreads accounts over many.
    pub fn is_at(&self, url: &str) -> bool {
        let path = |url: &str| {
            let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
            rest.split_once('/').map(|(_, path)| path.to_owned())
        };
        path(&self.url) == path(url)
    }
}

/// Without its name and address.
impl std::fmt::Debug for Seen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Seen")
            .field("writable", &self.writable)
            .finish_non_exhaustive()
    }
}

/// Where the calendars of the user are, asked at each of `doors` in turn.
pub fn home(door: &Door<'_>, doors: &[HttpsUrl]) -> Result<HttpsUrl, Failure> {
    let mut problem = Failure::BadLink;
    for start in doors {
        match ask(door, start) {
            Ok(Found::Home(home)) => return Ok(home),
            Ok(Found::Principal(principal)) => {
                return match ask(door, &principal)? {
                    Found::Home(home) => Ok(home),
                    // A server that keeps the calendars at the user itself.
                    Found::Principal(_) | Found::Nothing => Ok(principal),
                };
            }
            // What was typed can be the place of the calendars itself.
            Ok(Found::Nothing) => return Ok(start.clone()),
            Err(Failure::Server) => problem = Failure::Server,
            Err(Failure::BadLink) => {}
            Err(other) => return Err(other),
        }
    }
    Err(problem)
}

enum Found {
    Home(HttpsUrl),
    Principal(HttpsUrl),
    Nothing,
}

fn ask(door: &Door<'_>, url: &HttpsUrl) -> Result<Found, Failure> {
    let answer = door.propfind(url, false, dav::PRINCIPAL)?;
    match answer.response.status {
        MANY => {}
        403 => return Err(Failure::SignIn),
        400..500 => return Err(Failure::BadLink),
        _ => return Err(Failure::Server),
    }
    let many = dav::read(&answer.response.body).ok_or(Failure::Server)?;
    let leads = |space: Space, name: &str| {
        let mut props = many.items.iter().filter_map(|item| item.prop(space, name));
        let href = props.find_map(|prop| prop.child(Space::Dav, "href"))?;
        answer.from.redirect(href.text.trim()).ok()
    };
    if let Some(home) = leads(Space::CalDav, "calendar-home-set") {
        return Ok(Found::Home(home));
    }
    Ok(leads(Space::Dav, "current-user-principal").map_or(Found::Nothing, Found::Principal))
}

/// The calendars at `home` that hold events.
pub fn list(door: &Door<'_>, home: &HttpsUrl) -> Result<Vec<Seen>, Failure> {
    let answer = door.propfind(home, true, dav::CALENDARS)?;
    match answer.response.status {
        MANY => {}
        403 | 404 | 410 => return Err(Failure::Gone),
        _ => return Err(Failure::Server),
    }
    let many = dav::read(&answer.response.body).ok_or(Failure::Server)?;
    let found = many
        .items
        .iter()
        .filter_map(|item| seen(&answer.from, item));
    Ok(found.take(MAX_FOUND).collect())
}

fn seen(base: &HttpsUrl, item: &Item) -> Option<Seen> {
    let kind = item.prop(Space::Dav, "resourcetype")?;
    kind.child(Space::CalDav, "calendar")?;
    let holds = item.prop(Space::CalDav, "supported-calendar-component-set");
    let events = holds.is_none_or(|set| {
        let mut parts = set.all(Space::CalDav, "comp").peekable();
        parts.peek().is_none() || parts.any(|comp| comp.label.eq_ignore_ascii_case("VEVENT"))
    });
    if !events {
        return None;
    }
    let tag = |space: Space, name: &str| item.text(space, name).and_then(dav::tag);
    let name = item.text(Space::Dav, "displayname").unwrap_or_default();
    let plain = name.chars().filter(|character| !character.is_control());
    Some(Seen {
        url: base.redirect(&item.href).ok()?.as_str().to_owned(),
        name: plain.take(MAX_TITLE_CHARS).collect(),
        colour: item.text(Space::Apple, "calendar-color").and_then(nearest),
        writable: may_write(item),
        ctag: tag(Space::Server, "getctag").unwrap_or_default(),
        token: tag(Space::Dav, "sync-token").unwrap_or_default(),
    })
}

/// A server that does not say what the user may do finds out by refusing.
fn may_write(item: &Item) -> bool {
    let Some(set) = item.prop(Space::Dav, "current-user-privilege-set") else {
        return true;
    };
    let mut given = set.all(Space::Dav, "privilege");
    given.any(|privilege| {
        ["all", "write", "bind"]
            .iter()
            .any(|name| privilege.child(Space::Dav, name).is_some())
    })
}

/// The colour of the palette nearest to one written as `#RRGGBB`, with or
/// without an opacity behind it.
fn nearest(colour: &str) -> Option<u8> {
    let digits = colour.strip_prefix('#')?;
    let part = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    let wanted = [part(0)?, part(2)?, part(4)?].map(|part| f32::from(part) / 255.0);
    let away = |index: usize| {
        let known = COLOURS[index];
        let known = [known.r, known.g, known.b];
        let squares = known.iter().zip(wanted).map(|(a, b)| (a - b) * (a - b));
        squares.sum::<f32>()
    };
    let best = (0..COLOURS.len()).min_by(|a, b| away(*a).total_cmp(&away(*b)))?;
    u8::try_from(best).ok()
}
