//! A calendar server that lives in memory, for the tests. It behaves as the
//! format asks and contacts nobody.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::door::Door;
use super::provider::Provider;
use super::secret::{Credential, Secret};
use super::xml::{self, Node, Space, escape};
use crate::net::{Call, FetchError, Fetcher, HttpsUrl, Purpose, Request, Response};

pub(crate) const SERVER: &str = "https://cal.example.com/";
pub(crate) const USER: &str = "sam";
pub(crate) const PASSWORD: &str = "abcd-efgh";
const HOME: &str = "/dav/c/sam/";
pub(crate) const WORK: &str = "/dav/c/sam/werk/";

#[derive(Default)]
struct State {
    /// The events, by path, with the number of their version.
    items: BTreeMap<String, (u64, String)>,
    /// What changed, by the number of the state after it.
    log: Vec<(u64, String)>,
    asked: Vec<String>,
    headers: Vec<Vec<(String, String)>>,
    forced: VecDeque<(String, Result<Response, FetchError>)>,
    rules: Rules,
}

/// How this server differs from a good one.
#[derive(Clone, Default)]
pub(crate) struct Rules {
    /// Does not say what an event is called after it was put.
    pub quiet: bool,
    /// States up to this one are forgotten.
    pub forgotten: u64,
    /// Keeps no states.
    pub stateless: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Server(Arc<Mutex<State>>);

/// One event in a file.
pub(crate) fn ics(uid: &str, summary: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:x\r\nBEGIN:VEVENT\r\nUID:{uid}\r\n\
         DTSTAMP:20260101T000000Z\r\nDTSTART:20260304T090000Z\r\nDTEND:20260304T100000Z\r\n\
         SUMMARY:{summary}\r\nX-KEEP:ja\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

pub(crate) fn url(text: &str) -> HttpsUrl {
    HttpsUrl::parse(text, Purpose::Source).unwrap()
}

pub(crate) fn password(text: &str) -> Credential {
    Credential::Password(Secret::new(text).unwrap())
}

impl Server {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A door to this server with the right password.
    pub(crate) fn with_door<T>(&self, use_it: impl FnOnce(&Door<'_>) -> T) -> T {
        let server = url(SERVER);
        let credential = password(PASSWORD);
        use_it(&Door::new(
            self,
            Provider::Other,
            &server,
            USER,
            &credential,
        ))
    }

    /// Somebody else puts an event in the calendar.
    pub(crate) fn set(&self, name: &str, data: &str) {
        self.state().set(&format!("{WORK}{name}"), data);
    }

    /// Somebody else deletes one.
    pub(crate) fn drop_item(&self, name: &str) {
        self.state().remove(&format!("{WORK}{name}"));
    }

    pub(crate) fn get(&self, name: &str) -> Option<String> {
        let state = self.state();
        let item = state.items.get(&format!("{WORK}{name}"));
        item.map(|(_, data)| data.clone())
    }

    pub(crate) fn names(&self) -> Vec<String> {
        let state = self.state();
        let names = state.items.keys().map(|href| href.replace(WORK, ""));
        names.collect()
    }

    /// Answers the next request with this method in another way.
    pub(crate) fn force(&self, method: &str, answer: Result<Response, FetchError>) {
        self.state().forced.push_back((method.to_owned(), answer));
    }

    pub(crate) fn rules(&self, rules: Rules) {
        self.state().rules = rules;
    }

    /// What was asked since the last call: the method and the address.
    pub(crate) fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.state().asked)
    }

    /// The headers of the last request with this name, if it had it.
    pub(crate) fn last_header(&self, name: &str) -> Option<String> {
        let state = self.state();
        let last = state.headers.last()?;
        let found = last.iter().find(|(known, _)| known == name);
        found.map(|(_, value)| value.clone())
    }
}

pub(crate) fn plain(status: u16) -> Response {
    Response {
        status,
        ..Response::default()
    }
}

fn many(inside: &str) -> Response {
    let body = format!(
        "<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\" \
         xmlns:c=\"urn:ietf:params:xml:ns:caldav\" xmlns:s=\"http://calendarserver.org/ns/\" \
         xmlns:a=\"http://apple.com/ns/ical/\">{inside}</d:multistatus>"
    );
    Response {
        status: 207,
        body: body.into_bytes(),
        ..Response::default()
    }
}

fn found(href: &str, props: &str) -> String {
    format!(
        "<d:response><d:href>{}</d:href><d:propstat><d:prop>{props}</d:prop>\
         <d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
        escape(href)
    )
}

fn missing(href: &str) -> String {
    let href = escape(href);
    format!(
        "<d:response><d:href>{href}</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>"
    )
}

impl State {
    fn now(&self) -> u64 {
        self.log.last().map_or(0, |(at, _)| *at)
    }

    fn set(&mut self, href: &str, data: &str) -> u64 {
        let now = self.now() + 1;
        self.items.insert(href.to_owned(), (now, data.to_owned()));
        self.log.push((now, href.to_owned()));
        now
    }

    fn remove(&mut self, href: &str) {
        self.items.remove(href);
        let now = self.now() + 1;
        self.log.push((now, href.to_owned()));
    }

    fn token(&self) -> String {
        if self.rules.stateless {
            return String::new();
        }
        format!("<d:sync-token>t-{}</d:sync-token>", self.now())
    }

    fn propfind(&self, path: &str, deep: bool) -> Response {
        match path {
            "/.well-known/caldav" => Response {
                status: 301,
                location: Some("/dav/".to_owned()),
                ..Response::default()
            },
            "/dav/" => many(&found(
                path,
                "<d:current-user-principal><d:href>/dav/p/sam/</d:href></d:current-user-principal>",
            )),
            "/dav/p/sam/" => many(&found(
                path,
                &format!("<c:calendar-home-set><d:href>{HOME}</d:href></c:calendar-home-set>"),
            )),
            HOME if deep => many(&self.calendars()),
            _ => plain(404),
        }
    }

    fn calendars(&self) -> String {
        let calendar = "<d:resourcetype><d:collection/><c:calendar/></d:resourcetype>";
        let holds = |part: &str| {
            format!(
                "<c:supported-calendar-component-set><c:comp name=\"{part}\"/>\
                 </c:supported-calendar-component-set>"
            )
        };
        let work = format!(
            "{calendar}<d:displayname>Werk &amp; zo</d:displayname>\
             <a:calendar-color>#FF0000FF</a:calendar-color>{}\
             <s:getctag>c-{}</s:getctag>{}",
            holds("VEVENT"),
            self.now(),
            self.token()
        );
        let shared = format!(
            "{calendar}<d:displayname>Gedeeld</d:displayname>{}<d:current-user-privilege-set>\
             <d:privilege><d:read/></d:privilege></d:current-user-privilege-set>",
            holds("VEVENT")
        );
        [
            found(HOME, "<d:resourcetype><d:collection/></d:resourcetype>"),
            found(WORK, &work),
            found("/dav/c/sam/gedeeld/", &shared),
            found(
                "/dav/c/sam/taken/",
                &format!("{calendar}{}", holds("VTODO")),
            ),
        ]
        .concat()
    }

    fn report(&self, path: &str, body: &[u8]) -> Response {
        let root = xml::parse(body).unwrap();
        if let Some(token) = root.child(Space::Dav, "sync-token") {
            return self.changes(path, token);
        }
        if root.is(Space::CalDav, "calendar-multiget") {
            let hrefs = root.all(Space::Dav, "href").map(|href| {
                let Some((etag, data)) = self.items.get(&href.text) else {
                    return missing(&href.text);
                };
                let data = escape(data);
                let props = format!(
                    "<d:getetag>\"v{etag}\"</d:getetag><c:calendar-data>{data}</c:calendar-data>"
                );
                found(&href.text, &props)
            });
            return many(&hrefs.collect::<String>());
        }
        let here = self.items.iter().filter(|(href, _)| href.starts_with(path));
        let items = here
            .map(|(href, (etag, _))| found(href, &format!("<d:getetag>\"v{etag}\"</d:getetag>")));
        many(&items.collect::<String>())
    }

    fn changes(&self, path: &str, token: &Node) -> Response {
        let since: u64 = token.text.strip_prefix("t-").unwrap().parse().unwrap();
        if since < self.rules.forgotten {
            return plain(403);
        }
        let changed = self.log.iter();
        let changed = changed.filter(|(at, href)| *at > since && href.starts_with(path));
        let mut changed: Vec<&String> = changed.map(|(_, href)| href).collect();
        changed.sort();
        changed.dedup();
        let items = changed.into_iter().map(|href| match self.items.get(href) {
            Some((etag, _)) => found(href, &format!("<d:getetag>\"v{etag}\"</d:getetag>")),
            None => missing(href),
        });
        many(&(items.collect::<String>() + &self.token()))
    }

    fn change(&mut self, call: &Call<'_>) -> Response {
        let href = call.url.target();
        let header = |name: &str| {
            let mut headers = call.headers.iter();
            headers.find_map(|(known, value)| (*known == name).then_some(*value))
        };
        let etag = self.items.get(href).map(|(etag, _)| format!("\"v{etag}\""));
        let fits = match (header("If-Match"), header("If-None-Match")) {
            (Some(wanted), None) => etag.as_deref() == Some(wanted),
            (None, Some("*")) => etag.is_none(),
            _ => panic!("a change without a condition"),
        };
        if !fits {
            let gone = call.method == "DELETE" && etag.is_none();
            return plain(if gone { 404 } else { 412 });
        }
        if call.method == "DELETE" {
            self.remove(href);
            return plain(204);
        }
        let now = self.set(href, std::str::from_utf8(call.body).unwrap());
        Response {
            status: 201,
            etag: (!self.rules.quiet).then(|| format!("\"v{now}\"")),
            ..Response::default()
        }
    }
}

impl Fetcher for Server {
    fn get(&self, _: &Request<'_>) -> Result<Response, FetchError> {
        Err(FetchError::Unreachable)
    }

    fn call(&self, call: &Call<'_>) -> Result<Response, FetchError> {
        let mut state = self.state();
        state
            .asked
            .push(format!("{} {}", call.method, call.url.as_str()));
        let headers = call.headers.iter();
        let headers = headers.map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
        state.headers.push(headers.collect());
        let forced = state
            .forced
            .iter()
            .position(|(method, _)| method == call.method);
        if let Some((_, answer)) = forced.and_then(|at| state.forced.remove(at)) {
            return answer;
        }
        let expected = password(PASSWORD).header(USER);
        let signed = call
            .headers
            .iter()
            .any(|(name, value)| *name == "Authorization" && value.as_bytes() == &*expected);
        if !signed {
            return Ok(plain(401));
        }
        let deep = call.headers.contains(&("Depth", "1"));
        Ok(match call.method {
            "PROPFIND" => state.propfind(call.url.target(), deep),
            "REPORT" => state.report(call.url.target(), call.body),
            _ => state.change(call),
        })
    }
}
