//! The mail accounts of the user, and `mail/accounts.json`, the file they
//! are kept in. A password is in there sealed for the signed-in user (see
//! [`protect`]) and is only opened for the moment it is sent.

mod standing;
#[cfg(test)]
mod tests;

use std::fmt;

use super::imap::{Credential, Login};
pub use standing::{Entry, Standing};

use crate::json::{self, Object, Value};
use crate::net::{HttpsUrl, Purpose};
use crate::platform::protect::{self, Plain};
use crate::storage::{DataDir, Note};
use crate::strings::{Lang, Text};
use crate::theme::mail::{MAX_ACCOUNTS, MAX_ADDRESS_CHARS, MAX_PASSWORD_BYTES, MAX_SEALED_BYTES};

const FILE: &str = "mail/accounts.json";
/// The layout of the file. One with a higher number comes from a newer
/// version of the app and is not guessed at.
const VERSION: u32 = 1;

/// Who keeps the mail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Provider {
    #[default]
    Gmail,
    Apple,
    Fastmail,
    /// Outlook.com and Microsoft 365. They take no password from a mail
    /// program any more, only a sign-in with Microsoft, which the app does
    /// not have yet. So there is no account of this kind.
    Microsoft,
    Other,
}

impl Provider {
    pub const ALL: [Self; 5] = [
        Self::Gmail,
        Self::Apple,
        Self::Fastmail,
        Self::Microsoft,
        Self::Other,
    ];

    const fn code(self) -> &'static str {
        match self {
            Self::Gmail => "gmail",
            Self::Apple => "apple",
            Self::Fastmail => "fastmail",
            Self::Microsoft => "microsoft",
            Self::Other => "other",
        }
    }

    /// The server with the mail, when it is the same for everyone.
    pub const fn server(self) -> Option<&'static str> {
        match self {
            Self::Gmail => Some("imap.gmail.com"),
            Self::Apple => Some("imap.mail.me.com"),
            Self::Fastmail => Some("imap.fastmail.com"),
            Self::Microsoft | Self::Other => None,
        }
    }

    /// The page where the user makes a password for this app.
    pub const fn password_page(self) -> Option<&'static str> {
        match self {
            Self::Gmail => Some("https://myaccount.google.com/apppasswords"),
            Self::Apple => Some("https://account.apple.com/"),
            Self::Fastmail => Some("https://app.fastmail.com/settings/security"),
            Self::Microsoft | Self::Other => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    /// Stays the same for as long as the account is here.
    pub id: u32,
    pub provider: Provider,
    /// The address, which is also the name to sign in with.
    pub address: String,
    pub server: String,
    sealed: Vec<u8>,
}

/// Without the address and the password.
impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Account({}, {:?})", self.id, self.provider)
    }
}

impl Account {
    /// What signs in with the server. `None` when the password does not
    /// open: it was sealed by another user or on another PC.
    pub fn login(&self) -> Option<Login> {
        let password = protect::open(&self.sealed).ok()?;
        let mut users = vec![self.address.clone()];
        if self.provider == Provider::Apple {
            // Apple asks for the part before the sign, and for the whole
            // address where that does not work.
            let name = self.address.split('@').next().unwrap_or_default();
            users.insert(0, name.to_owned());
        }
        Some(Login {
            users,
            credential: Credential::Password(password),
        })
    }

    /// The page that shows this message, or the inbox, in the browser.
    pub fn page_of(&self, message_id: &str) -> Option<String> {
        match self.provider {
            Provider::Gmail => {
                let id = escaped(message_id);
                let user = escaped(&self.address);
                let place = if id.is_empty() {
                    "inbox".to_owned()
                } else {
                    format!("search/rfc822msgid%3A{id}")
                };
                Some(format!("https://mail.google.com/mail/u/{user}/#{place}"))
            }
            Provider::Apple => Some("https://www.icloud.com/mail/".to_owned()),
            Provider::Fastmail => Some("https://app.fastmail.com/mail/Inbox/".to_owned()),
            Provider::Microsoft | Provider::Other => None,
        }
    }
}

/// `text` as it can stand in an address.
fn escaped(text: &str) -> String {
    let letter = |byte: u8| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            char::from(byte).to_string()
        } else {
            format!("%{byte:02X}")
        }
    };
    text.bytes().map(letter).collect()
}

/// Something the user wants with an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    Add(Box<Entered>),
    Remove(u32),
}

/// An account as it was typed.
#[derive(Clone, PartialEq, Eq)]
pub struct Entered {
    pub provider: Provider,
    pub address: String,
    /// Only for a provider without a server of its own.
    pub server: String,
    pub password: Plain,
}

impl fmt::Debug for Entered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Entered({:?})", self.provider)
    }
}

/// Why an account was not added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAdded {
    BadAddress,
    BadServer,
    BadPassword,
    /// It is one of Microsoft, which takes no password.
    Microsoft,
    TooMany,
    /// It could not be written, or the password could not be sealed.
    NotKept,
}

impl NotAdded {
    pub const fn sentence(self, lang: Lang) -> &'static str {
        let text = match self {
            Self::BadAddress => Text::MailBadAddress,
            Self::BadServer => Text::MailBadServer,
            Self::BadPassword => Text::MailBadPassword,
            Self::Microsoft => Text::MailMicrosoft,
            Self::TooMany => Text::MailTooMany,
            Self::NotKept => Text::MailNotKept,
        };
        text.get(lang)
    }
}

impl Entered {
    /// The name of the server, once all of it can be used.
    pub fn check(&self) -> Result<String, NotAdded> {
        let address = &self.address;
        let plain = |c: char| !c.is_whitespace() && !c.is_control();
        let fits = address.chars().count() <= MAX_ADDRESS_CHARS && address.chars().all(plain);
        let whole = address.split_once('@');
        let whole = whole.is_some_and(|(name, host)| !name.is_empty() && host.contains('.'));
        if self.provider == Provider::Microsoft {
            return Err(NotAdded::Microsoft);
        }
        if !fits || address.is_empty() || !(whole || self.provider == Provider::Other) {
            return Err(NotAdded::BadAddress);
        }
        let server = match self.provider.server() {
            Some(server) => server.to_owned(),
            None => {
                let typed = format!("https://{}/", self.server.trim());
                let url = HttpsUrl::parse(&typed, Purpose::Source);
                let url = url
                    .ok()
                    .filter(|url| url.as_str().matches('/').count() == 3);
                let url = url.filter(|_| !self.server.contains(':'));
                url.ok_or(NotAdded::BadServer)?.host().to_owned()
            }
        };
        let of_microsoft = ["office365.com", "outlook.com", "hotmail.com", "live.com"];
        if of_microsoft.iter().any(|end| server.ends_with(end)) {
            return Err(NotAdded::Microsoft);
        }
        if self.password.is_empty() || self.password.len() > MAX_PASSWORD_BYTES {
            return Err(NotAdded::BadPassword);
        }
        Ok(server)
    }
}

/// The accounts, and the file behind them.
#[derive(Debug)]
pub struct Accounts {
    data: DataDir,
    list: Vec<Account>,
    /// The file is there but could not be read. Nothing is written over it.
    is_locked: bool,
}

impl Accounts {
    pub fn load(data: DataDir) -> Self {
        let loaded = data.load(FILE, read);
        Self {
            is_locked: matches!(loaded.note, Some(Note::Unreadable(_))),
            list: loaded.value,
            data,
        }
    }

    pub fn list(&self) -> &[Account] {
        &self.list
    }

    pub fn get(&self, id: u32) -> Option<&Account> {
        self.list.iter().find(|account| account.id == id)
    }

    /// Adds an account and returns its number. The same address with the
    /// same server gets the new password.
    pub fn add(&mut self, entered: &Entered) -> Result<u32, NotAdded> {
        let server = entered.check()?;
        let same = |known: &Account| known.address == entered.address && known.server == server;
        let known = self.list.iter().position(same);
        if known.is_none() && self.list.len() >= MAX_ACCOUNTS {
            return Err(NotAdded::TooMany);
        }
        let highest = self.list.iter().map(|account| account.id).max();
        let id = highest
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(NotAdded::TooMany)?;
        let account = Account {
            id,
            provider: entered.provider,
            address: entered.address.clone(),
            server,
            sealed: protect::seal(&entered.password).map_err(|_| NotAdded::NotKept)?,
        };
        let mut list = self.list.clone();
        match known {
            Some(at) => list[at] = account,
            None => list.push(account),
        }
        self.keep(list)?;
        Ok(id)
    }

    /// Takes an account out, with its password.
    pub fn remove(&mut self, id: u32) -> Result<(), NotAdded> {
        let mut list = self.list.clone();
        list.retain(|account| account.id != id);
        self.keep(list)
    }

    fn keep(&mut self, list: Vec<Account>) -> Result<(), NotAdded> {
        let written = !self.is_locked && self.data.write(FILE, write(&list).as_bytes()).is_ok();
        if !written {
            return Err(NotAdded::NotKept);
        }
        self.list = list;
        Ok(())
    }
}

fn write(accounts: &[Account]) -> String {
    let listed = accounts.iter().map(|account| {
        let sealed: String = account
            .sealed
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let mut entry = Object::new();
        entry.insert("id", account.id);
        entry.insert("provider", account.provider.code());
        entry.insert("address", account.address.as_str());
        entry.insert("server", account.server.as_str());
        entry.insert("password", sealed);
        Value::from(entry)
    });
    let mut file = Object::new();
    file.insert("version", VERSION);
    file.insert("accounts", listed.collect::<Vec<Value>>());
    json::to_pretty(&Value::from(file)) + "\n"
}

/// What the file holds, or `None` when it is not this kind of file. An
/// entry that makes no sense is left out.
fn read(bytes: &[u8]) -> Option<Vec<Account>> {
    let file = json::parse_bytes(bytes).ok()?;
    if file.get("version")?.as_u64()? != u64::from(VERSION) {
        return None;
    }
    let mut accounts: Vec<Account> = Vec::new();
    for account in file.get("accounts")?.as_array()?.iter().filter_map(entry) {
        let known = accounts.iter().any(|known| known.id == account.id);
        if !known && accounts.len() < MAX_ACCOUNTS {
            accounts.push(account);
        }
    }
    Some(accounts)
}

fn entry(entry: &Value) -> Option<Account> {
    let word = |name: &str| entry.get(name).and_then(Value::as_str);
    let provider = Provider::ALL
        .into_iter()
        .find(|one| Some(one.code()) == word("provider"))?;
    // Whatever the file says, a password only goes where it was typed for.
    let entered = Entered {
        provider,
        address: word("address")?.to_owned(),
        server: word("server")?.to_owned(),
        password: Plain::from(vec![b'x']),
    };
    Some(Account {
        id: u32::try_from(entry.get("id")?.as_u64()?).ok()?,
        provider,
        server: entered.check().ok()?,
        address: entered.address,
        sealed: unhex(word("password")?)?,
    })
}

fn unhex(digits: &str) -> Option<Vec<u8>> {
    let digits = digits.as_bytes();
    if digits.len() > 2 * MAX_SEALED_BYTES || digits.len() % 2 != 0 {
        return None;
    }
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let pairs = digits.chunks_exact(2);
    pairs
        .map(|pair| Some((digit(pair[0])? * 16 + digit(pair[1])?) as u8))
        .collect()
}
