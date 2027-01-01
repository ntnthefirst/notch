//! Keeps the accounts on disk, in the data folder of the app.
//!
//! - `calendar/accounts.json` lists the accounts and their calendars. The
//!   password is in there sealed for the signed-in user and in no other
//!   form, so the file opens no account on another PC.
//! - `calendar/account-<number>.json` is a calendar as the server sent it,
//!   with the changes that still have to go there. They must not get lost,
//!   so this file is as much worth as the user's own events.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::provider::Provider;
use super::secret::{MAX_USER_BYTES, Secret};
use super::shelf::{Act, Item, MAX_ITEMS, Mark, Pending, Shelf};
use crate::calendar::date::Date;
use crate::calendar::limits::{MAX_CALENDARS, MAX_TITLE_CHARS};
use crate::calendar::saved::SaveError;
use crate::hex;
use crate::json::{self, Limits, Object, Value};
use crate::storage::{DataDir, Note, StorageError};

const FILE: &str = "calendar/accounts.json";
/// The layout of the files. A higher number comes from a newer version of
/// the app and is not guessed at.
const VERSION: u32 = 1;
/// The most accounts that are kept.
pub const MAX_ACCOUNTS: usize = 8;
/// The longest sealed password that is read, in hexadecimal digits.
const MAX_SEALED_DIGITS: usize = 16 * 1024;
/// What a whole calendar may take in its file, escapes included.
const MAX_SHELF_FILE_BYTES: usize = 16 * 1024 * 1024;

/// A calendar of an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linked {
    pub url: String,
    pub name: String,
    pub colour: u8,
    pub writable: bool,
    /// The number it has among the calendars of the app while it is on.
    pub calendar: Option<u32>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    /// Stays the same for as long as the account is in the app.
    pub id: u32,
    pub provider: Provider,
    /// Where its server is.
    pub server: String,
    pub user: String,
    /// `None` when it was sealed on another PC or by another user.
    pub secret: Option<Secret>,
    pub calendars: Vec<Linked>,
}

/// Without who it belongs to.
impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Account")
            .field("id", &self.id)
            .field("provider", &self.provider)
            .field("calendars", &self.calendars.len())
            .finish_non_exhaustive()
    }
}

/// The accounts of the user.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accounts {
    pub all: Vec<Account>,
    /// The calendar new events go to. Without one they stay in Notch.
    pub target: Option<u32>,
}

impl Accounts {
    /// The calendar with this number among those of the app.
    pub fn linked(&self, calendar: u32) -> Option<&Linked> {
        let mut all = self.all.iter().flat_map(|account| &account.calendars);
        all.find(|linked| linked.calendar == Some(calendar))
    }
}

/// Reads the accounts, and says what was wrong with the file.
pub fn load(dir: &DataDir) -> (Accounts, Option<Note>) {
    let loaded = dir.load(FILE, read);
    (loaded.value, loaded.note)
}

/// Writes the accounts, each password sealed.
pub fn save(dir: &DataDir, accounts: &Accounts) -> Result<(), SaveError> {
    let mut entries: Vec<Value> = Vec::new();
    for account in &accounts.all {
        let mut entry = Object::new();
        entry.insert("id", account.id);
        entry.insert("provider", account.provider.key());
        entry.insert("server", account.server.as_str());
        entry.insert("user", account.user.as_str());
        if let Some(secret) = &account.secret {
            let sealed = secret.seal().map_err(|_| SaveError::Seal)?;
            entry.insert("secret", hex::encode(&sealed));
        }
        let calendars = account.calendars.iter().map(|linked| {
            let mut entry = Object::new();
            entry.insert("url", linked.url.as_str());
            entry.insert("name", linked.name.as_str());
            entry.insert("colour", u32::from(linked.colour));
            entry.insert("writable", linked.writable);
            if let Some(calendar) = linked.calendar {
                entry.insert("calendar", calendar);
            }
            Value::from(entry)
        });
        entry.insert("calendars", calendars.collect::<Vec<Value>>());
        entries.push(entry.into());
    }
    let mut file = Object::new();
    file.insert("version", VERSION);
    if let Some(target) = accounts.target {
        file.insert("target", target);
    }
    file.insert("accounts", entries);
    let mut text = json::to_pretty(&Value::from(file));
    text.push('\n');
    dir.write(FILE, text.as_bytes()).map_err(SaveError::Storage)
}

/// A file of this version, or `None`.
fn open(bytes: &[u8]) -> Option<Value> {
    let limits = Limits {
        max_bytes: MAX_SHELF_FILE_BYTES,
        ..Limits::default()
    };
    let file = json::parse_with(std::str::from_utf8(bytes).ok()?, limits).ok()?;
    let version = file.get("version")?.as_u64()?;
    (version == u64::from(VERSION)).then_some(file)
}

fn text(entry: &Value, key: &str) -> Option<String> {
    entry.get(key)?.as_str().map(str::to_owned)
}

fn number(entry: &Value, key: &str) -> Option<u32> {
    let number = u32::try_from(entry.get(key)?.as_u64()?).ok()?;
    (number > 0).then_some(number)
}

/// An entry that makes no sense is left out; the others are kept.
fn read(bytes: &[u8]) -> Option<Accounts> {
    let file = open(bytes)?;
    let mut all: Vec<Account> = Vec::new();
    for entry in file.get("accounts")?.as_array()? {
        if let Some(account) = account(entry)
            && all.len() < MAX_ACCOUNTS
            && all.iter().all(|known| known.id != account.id)
        {
            all.push(account);
        }
    }
    let mut accounts = Accounts { all, target: None };
    accounts.target = number(&file, "target").filter(|target| {
        let linked = accounts.linked(*target);
        linked.is_some_and(|linked| linked.writable)
    });
    Some(accounts)
}

fn account(entry: &Value) -> Option<Account> {
    let sealed = text(entry, "secret").and_then(|digits| hex::decode(&digits, MAX_SEALED_DIGITS));
    let calendars = entry.get("calendars")?.as_array()?;
    Some(Account {
        id: number(entry, "id")?,
        provider: Provider::from_key(entry.get("provider")?.as_str()?)?,
        server: text(entry, "server")?,
        user: text(entry, "user").filter(|user| user.len() <= MAX_USER_BYTES)?,
        secret: sealed.and_then(|sealed| Secret::open(&sealed)),
        calendars: calendars.iter().filter_map(linked).collect(),
    })
}

fn linked(entry: &Value) -> Option<Linked> {
    let colour = entry.get("colour").and_then(Value::as_u64);
    Some(Linked {
        url: text(entry, "url")?,
        name: text(entry, "name")?.chars().take(MAX_TITLE_CHARS).collect(),
        colour: colour.and_then(|one| u8::try_from(one).ok()).unwrap_or(0),
        writable: entry.get("writable").and_then(Value::as_bool)?,
        calendar: number(entry, "calendar"),
    })
}

fn shelf_file(calendar: u32) -> String {
    format!("calendar/account-{calendar}.json")
}

/// Writes a calendar with the changes that wait.
pub fn save_shelf(dir: &DataDir, calendar: u32, shelf: &Shelf) -> Result<(), StorageError> {
    let items = shelf.items.iter().map(|(href, item)| {
        let mut entry = Object::new();
        entry.insert("href", href.as_str());
        entry.insert("uid", item.uid.as_str());
        entry.insert("etag", item.etag.as_str());
        if let Some(data) = &item.data {
            entry.insert("data", &**data);
        }
        match item.pending.as_ref().map(|pending| &pending.act) {
            Some(Act::Put(data)) => {
                entry.insert("put", &**data);
            }
            Some(Act::Delete) => {
                entry.insert("delete", true);
            }
            None => {}
        }
        Value::from(entry)
    });
    let mut file = Object::new();
    file.insert("version", VERSION);
    file.insert("ctag", shelf.mark.ctag.as_str());
    file.insert("token", shelf.mark.token.as_str());
    if let Some(from) = shelf.mark.from {
        file.insert("from", from.day_number());
    }
    file.insert("items", items.collect::<Vec<Value>>());
    dir.write(
        &shelf_file(calendar),
        json::to_compact(&file.into()).as_bytes(),
    )
}

/// Reads a calendar. Without its file it is empty and is fetched again.
pub fn load_shelf(dir: &DataDir, calendar: u32) -> (Shelf, Option<Note>) {
    let loaded = dir.load(&shelf_file(calendar), |bytes| {
        let file = open(bytes)?;
        let mut items = BTreeMap::new();
        let mut edit = 0;
        for entry in file.get("items")?.as_array()?.iter().take(MAX_ITEMS) {
            edit += 1;
            if let Some((href, item)) = item(entry, edit) {
                items.insert(href, item);
            }
        }
        let from = file.get("from").and_then(Value::as_i64);
        let mark = Mark {
            ctag: text(&file, "ctag")?,
            token: text(&file, "token")?,
            from: from.and_then(Date::from_day_number),
        };
        Some(Shelf::from_parts(mark, items))
    });
    (loaded.value, loaded.note)
}

fn item(entry: &Value, edit: u64) -> Option<(String, Item)> {
    let data = |key: &str| entry.get(key).and_then(Value::as_str).map(Arc::from);
    let is_deleted = entry.get("delete").and_then(Value::as_bool) == Some(true);
    let act = data("put")
        .map(Act::Put)
        .or_else(|| is_deleted.then_some(Act::Delete));
    let item = Item {
        uid: text(entry, "uid")?,
        etag: text(entry, "etag")?,
        data: data("data"),
        pending: act.map(|act| Pending { edit, act }),
    };
    // One that is nowhere says nothing.
    let means = item.data.is_some() || item.pending.is_some();
    means.then_some((text(entry, "href")?, item))
}

/// Removes what was kept of a calendar.
pub fn forget_shelf(dir: &DataDir, calendar: u32) -> Result<(), StorageError> {
    dir.remove(&shelf_file(calendar)).map(|_| ())
}

// Every calendar of every account could be on at once.
const _: () = assert!(MAX_CALENDARS >= MAX_ACCOUNTS);
