//! Brings a calendar of an account and its copy here together: first the
//! changes of the user go out, then what changed on the server comes in.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::dav::{self, Many};
use super::discover::Seen;
use super::door::{Door, Only};
use super::shelf::{Act, Change, Fresh, Item, MAX_ITEMS, MAX_SHELF_BYTES, Mark, Shelf};
use super::xml::Space;
use crate::calendar::date::Date;
use crate::calendar::ical;
use crate::calendar::sync::Failure;
use crate::net::{HttpsUrl, Purpose};

/// The events that are kept: from a year ago to three years on.
const MONTHS_BACK: i32 = -12;
const MONTHS_AHEAD: i32 = 36;
/// How many days may go by before the events of the next ones are asked
/// for.
const DRIFT_DAYS: i64 = 60;
/// How many events are fetched with one request.
const AT_ONCE: usize = 50;
/// How often a server may say there is more to come.
const PIECES_MAX: usize = 50;

const MANY: u16 = 207;
const FULL: u16 = 507;

/// What came of a sync of one calendar. What was done before something went
/// wrong is in `changes` all the same.
#[derive(Default)]
pub struct Done {
    pub changes: Vec<Change>,
    /// The state the shelf is up to date with, when it is.
    pub mark: Option<Mark>,
    pub failure: Option<Failure>,
}

/// One calendar that is to be brought up to date.
pub struct Sync<'a> {
    pub door: &'a Door<'a>,
    /// How the server listed it a moment ago.
    pub seen: &'a Seen,
    pub shelf: &'a Shelf,
    pub today: Date,
    /// An event whose change is not to go out yet: the user can still take
    /// it back.
    pub held: Option<&'a str>,
}

impl Sync<'_> {
    pub fn run(&self) -> Done {
        let mut done = Done::default();
        let end = self.push(&mut done).and_then(|()| self.pull(&mut done));
        match end {
            Ok(mark) => done.mark = mark,
            Err(failure) => done.failure = Some(failure),
        }
        done
    }

    fn base(&self) -> Result<HttpsUrl, Failure> {
        HttpsUrl::parse(&self.seen.url, Purpose::Source).map_err(Failure::from)
    }

    /// Sends what the user changed. An event the server has trouble with
    /// does not keep the others back.
    fn push(&self, done: &mut Done) -> Result<(), Failure> {
        let base = self.base()?;
        for (href, item) in &self.shelf.items {
            let Some(pending) = &item.pending else {
                continue;
            };
            if self.held == Some(href.as_str()) {
                continue;
            }
            let url = base.redirect(href).map_err(Failure::from)?;
            if item.data.is_some() && item.etag.is_empty() {
                // Which version this is for is found out below.
                continue;
            }
            let change = match &pending.act {
                Act::Put(data) => self.put(&url, href, pending.edit, item, data)?,
                Act::Delete if item.data.is_none() => Some(Change::Gone { href: href.clone() }),
                Act::Delete => self.delete(&url, href, pending.edit, &item.etag)?,
            };
            match change {
                Some(change) => done.changes.push(change),
                None => done.failure = Some(Failure::Server),
            }
        }
        Ok(())
    }

    /// `None` when the server could not say: the change waits.
    fn put(
        &self,
        url: &HttpsUrl,
        href: &str,
        edit: u64,
        item: &Item,
        data: &Arc<str>,
    ) -> Result<Option<Change>, Failure> {
        let only = match item.data {
            Some(_) => Only::Version(&item.etag),
            None => Only::New,
        };
        let response = self.door.put(url, only, data)?.response;
        let href = href.to_owned();
        Ok(match response.status {
            200..300 => Some(Change::Kept {
                href,
                edit,
                etag: response
                    .etag
                    .as_deref()
                    .and_then(dav::tag)
                    .unwrap_or_default(),
                data: Arc::clone(data),
            }),
            status if is_for_later(status) => None,
            _ => Some(Change::Refused { href, edit }),
        })
    }

    fn delete(
        &self,
        url: &HttpsUrl,
        href: &str,
        edit: u64,
        etag: &str,
    ) -> Result<Option<Change>, Failure> {
        let status = self.door.delete(url, etag)?.response.status;
        let href = href.to_owned();
        Ok(match status {
            200..300 | 404 | 410 => Some(Change::Gone { href }),
            status if is_for_later(status) => None,
            _ => Some(Change::Refused { href, edit }),
        })
    }

    /// Fetches what is new. Gives the state the shelf is then up to date
    /// with.
    fn pull(&self, done: &mut Done) -> Result<Option<Mark>, Failure> {
        let trouble = done.failure.take();
        let old = &self.shelf.mark;
        let from = self.today.first_of_month().add_months(MONTHS_BACK);
        let reaches = old
            .from
            .is_some_and(|known| (0..=DRIFT_DAYS).contains(&from.days_since(known)));
        // Events whose version is not known, and those that were just sent
        // without an answer to what they are called now.
        let mut wanted: BTreeSet<String> = BTreeSet::new();
        for (href, item) in &self.shelf.items {
            if item.data.is_some() && item.etag.is_empty() {
                wanted.insert(href.clone());
            }
        }
        let mut sent = BTreeSet::new();
        for change in &done.changes {
            match change {
                Change::Kept { href, etag, .. } => {
                    sent.insert(href.clone());
                    if etag.is_empty() {
                        wanted.insert(href.clone());
                    }
                }
                Change::Refused { href, .. } => {
                    wanted.insert(href.clone());
                }
                _ => {}
            }
        }
        let is_current = reaches
            && done.changes.is_empty()
            && !old.ctag.is_empty()
            && old.ctag == self.seen.ctag;
        let mark = if is_current {
            old.clone()
        } else {
            let since = match old.token.as_str() {
                token if reaches && !token.is_empty() => self.since(token, done, &mut wanted)?,
                _ => None,
            };
            let (token, from) = match since {
                Some(token) => (token, old.from),
                None => {
                    self.everything(from, &sent, done, &mut wanted)?;
                    (self.seen.token.clone(), Some(from))
                }
            };
            Mark {
                ctag: self.seen.ctag.clone(),
                token,
                from,
            }
        };
        self.fetch(wanted.into_iter().collect(), done)?;
        match trouble {
            Some(failure) => Err(failure),
            None => Ok(Some(mark)),
        }
    }

    /// Asks what changed since the state named `token`. `None` when the
    /// server does not know that state any more, or keeps no states.
    fn since(
        &self,
        token: &str,
        done: &mut Done,
        wanted: &mut BTreeSet<String>,
    ) -> Result<Option<String>, Failure> {
        let base = self.base()?;
        let mut token = token.to_owned();
        for _ in 0..PIECES_MAX {
            let answer = self.door.report(&base, "0", &dav::changes_since(&token))?;
            match answer.response.status {
                MANY => {}
                400..500 => return Ok(None),
                _ => return Err(Failure::Server),
            }
            let many = dav::read(&answer.response.body).ok_or(Failure::Server)?;
            let more = self.compare(&answer.from, &many, done, wanted);
            let Some(next) = many.token else {
                return Ok(None);
            };
            token = next;
            if !more {
                return Ok(Some(token));
            }
        }
        Ok(None)
    }

    /// Notes what in an answer is another version than the one here, and
    /// what is gone. Returns whether the server has more to say.
    fn compare(
        &self,
        base: &HttpsUrl,
        many: &Many,
        done: &mut Done,
        wanted: &mut BTreeSet<String>,
    ) -> bool {
        let mut more = false;
        for item in &many.items {
            let Some(href) = path(base, &item.href) else {
                continue;
            };
            match (item.status, item.etag()) {
                (Some(FULL), _) => more = true,
                (Some(404 | 410), _) => {
                    wanted.remove(&href);
                    done.changes.push(Change::Gone { href });
                }
                (_, Some(etag)) if !self.has(&href, &etag, done) => {
                    wanted.insert(href);
                }
                _ => {}
            }
        }
        more
    }

    /// Whether this version is here, or was sent a moment ago.
    fn has(&self, href: &str, etag: &str, done: &Done) -> bool {
        let sent = done.changes.iter().any(|change| match change {
            Change::Kept {
                href: at,
                etag: now,
                ..
            } => at == href && now == etag,
            _ => false,
        });
        let known = self.shelf.items.get(href);
        sent || known.is_some_and(|item| item.data.is_some() && item.etag == etag)
    }

    /// Compares every event in the days that are kept.
    fn everything(
        &self,
        from: Date,
        sent: &BTreeSet<String>,
        done: &mut Done,
        wanted: &mut BTreeSet<String>,
    ) -> Result<(), Failure> {
        let to = self.today.first_of_month().add_months(MONTHS_AHEAD);
        let query = dav::events_between(from, to);
        let answer = self.door.report(&self.base()?, "1", &query)?;
        match answer.response.status {
            MANY => {}
            403 | 404 | 410 => return Err(Failure::Gone),
            _ => return Err(Failure::Server),
        }
        let many = dav::read(&answer.response.body).ok_or(Failure::Server)?;
        if many.items.len() > MAX_ITEMS {
            return Err(Failure::TooLarge);
        }
        self.compare(&answer.from, &many, done, wanted);
        let there: BTreeSet<String> = many
            .items
            .iter()
            .filter_map(|item| path(&answer.from, &item.href))
            .collect();
        for (href, item) in &self.shelf.items {
            // Not in these days any more, or deleted there. What was sent
            // just now may not be in the list yet.
            if item.data.is_some() && !there.contains(href) && !sent.contains(href) {
                wanted.remove(href);
                done.changes.push(Change::Gone { href: href.clone() });
            }
        }
        Ok(())
    }

    /// Fetches the events at `hrefs`.
    fn fetch(&self, hrefs: Vec<String>, done: &mut Done) -> Result<(), Failure> {
        let base = self.base()?;
        let mut room = MAX_SHELF_BYTES.saturating_sub(self.shelf.size());
        let mut waiting: Vec<Vec<String>> = hrefs.chunks(AT_ONCE).map(<[_]>::to_vec).collect();
        while let Some(mut hrefs) = waiting.pop() {
            let answer = match self.door.report(&base, "1", &dav::events_at(&hrefs)) {
                Ok(answer) => answer,
                Err(Failure::TooLarge) if hrefs.len() > 1 => {
                    let rest = hrefs.split_off(hrefs.len() / 2);
                    waiting.extend([hrefs, rest]);
                    continue;
                }
                // One event as large as this is mostly attachments.
                Err(Failure::TooLarge) => continue,
                Err(failure) => return Err(failure),
            };
            if answer.response.status != MANY {
                return Err(Failure::Server);
            }
            let many = dav::read(&answer.response.body).ok_or(Failure::Server)?;
            for item in &many.items {
                let Some(href) = path(&answer.from, &item.href) else {
                    continue;
                };
                if matches!(item.status, Some(404 | 410)) {
                    done.changes.push(Change::Gone { href });
                    continue;
                }
                let (Some(data), Some(etag)) =
                    (item.text(Space::CalDav, "calendar-data"), item.etag())
                else {
                    continue;
                };
                room = room.checked_sub(data.len()).ok_or(Failure::TooLarge)?;
                if let Ok(feed) = ical::parse(data.as_bytes()) {
                    done.changes.push(Change::Fresh(Box::new(Fresh {
                        href,
                        etag,
                        data: data.into(),
                        events: feed.events,
                        zones: feed.zones,
                    })));
                }
            }
        }
        Ok(())
    }
}

/// The path of something an answer names, as it is kept.
fn path(base: &HttpsUrl, href: &str) -> Option<String> {
    let url = base.redirect(href).ok()?;
    (url.host() == base.host()).then(|| url.target().to_owned())
}

/// Whether an answer says nothing about the change itself: the server is
/// busy or broken, and it can be sent again.
const fn is_for_later(status: u16) -> bool {
    status >= 500 || matches!(status, 408 | 423 | 425 | 429)
}
