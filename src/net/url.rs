//! Which addresses the app will use.
//!
//! Only `https`, and only towards the public internet. An address can
//! come from anywhere: a widget file, a link somebody pasted, a server
//! that sends a request on. None of them must be able to make the app talk
//! to this computer, to the router or to anything else on the user's own
//! network: `localhost`, names without a dot, names under suffixes that
//! only exist inside a network, and addresses in the private and special
//! ranges are all refused. Odd spellings of an address, such as one decimal
//! number or hexadecimal parts, are refused as well, because Windows would
//! read them as an address where a person sees a name.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

use crate::strings::Text;
use crate::theme::net::URL_MAX_CHARS;

const SCHEME: &str = "https://";
const DEFAULT_PORT: u16 = 443;
const NAME_MAX_CHARS: usize = 253;
const LABEL_MAX_CHARS: usize = 63;

/// Endings that never name a server on the public internet.
const LOCAL_SUFFIXES: [&str; 12] = [
    "localhost",
    "local",
    "localdomain",
    "internal",
    "intranet",
    "private",
    "lan",
    "home",
    "corp",
    "arpa",
    "test",
    "invalid",
];

/// Why a text is not an address the app will use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrlError {
    TooLong,
    NotHttps,
    /// A user name or password in front of the server name.
    Credentials,
    BadHost,
    /// This computer or the user's own network.
    Local,
    BadPort,
    BadCharacter,
    /// A `#` part, which a data source has no use for.
    Fragment,
    /// A `.` or `..` as a part of the path.
    Dots,
}

impl UrlError {
    /// The sentence for this error. It follows the path of the field.
    pub const fn text(self) -> Text {
        match self {
            Self::TooLong => Text::UrlTooLong,
            Self::NotHttps => Text::UrlNotHttps,
            Self::Credentials => Text::UrlCredentials,
            Self::BadHost => Text::UrlBadHost,
            Self::Local => Text::UrlLocal,
            Self::BadPort => Text::UrlBadPort,
            Self::BadCharacter => Text::UrlBadCharacter,
            Self::Fragment => Text::UrlFragment,
            Self::Dots => Text::UrlDots,
        }
    }
}

/// What an address is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// Fetched by the app.
    Source,
    /// Opened in the browser when the user presses a button.
    Link,
}

/// An `https` address on the public internet.
#[derive(Clone, PartialEq, Eq)]
pub struct HttpsUrl {
    text: String,
    host: String,
    port: u16,
    /// The path and the query, starting with `/`.
    target: String,
}

/// Without the address. It can be a secret, such as the link of a private
/// calendar, and debug output ends up in places nobody guards.
impl fmt::Debug for HttpsUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HttpsUrl(..)")
    }
}

impl HttpsUrl {
    pub fn parse(text: &str, purpose: Purpose) -> Result<Self, UrlError> {
        if text.len() > URL_MAX_CHARS {
            return Err(UrlError::TooLong);
        }
        let scheme = text.get(..SCHEME.len()).unwrap_or_default();
        if !scheme.eq_ignore_ascii_case(SCHEME) {
            return Err(UrlError::NotHttps);
        }
        if !text.bytes().all(is_url_byte) {
            return Err(UrlError::BadCharacter);
        }
        let rest = &text[SCHEME.len()..];
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (host, port) = split_authority(&rest[..authority_end])?;
        let (target, fragment) = match rest[authority_end..].split_once('#') {
            Some((target, fragment)) => (target, Some(fragment)),
            None => (&rest[authority_end..], None),
        };
        if fragment.is_some() && purpose == Purpose::Source {
            return Err(UrlError::Fragment);
        }
        let target = if target.starts_with('/') {
            target.to_owned()
        } else {
            format!("/{target}")
        };
        let path = target.split('?').next().unwrap_or_default();
        if path.split('/').any(is_dot_part) {
            return Err(UrlError::Dots);
        }
        let mut text = format!("{SCHEME}{host}");
        if port != DEFAULT_PORT {
            text.push_str(&format!(":{port}"));
        }
        text.push_str(&target);
        if let Some(fragment) = fragment {
            text.push('#');
            text.push_str(fragment);
        }
        Ok(Self {
            text,
            host,
            port,
            target,
        })
    }

    /// The whole address, in one fixed spelling.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The server: a name, an IPv4 address, or an IPv6 address in brackets.
    pub fn host(&self) -> &str {
        &self.host
    }

    pub const fn port(&self) -> u16 {
        self.port
    }

    /// The path and the query, as sent to the server.
    pub fn target(&self) -> &str {
        &self.target
    }

    /// Where a `Location` header sends a request for this address. The new
    /// address is held to the same rules, so a server cannot redirect the
    /// app to plain `http` or into the user's network.
    pub fn redirect(&self, location: &str) -> Result<Self, UrlError> {
        // A fragment never reaches a server, so it is not part of the move.
        let location = location.split('#').next().unwrap_or_default().trim();
        if location.starts_with("//") {
            Self::parse(&format!("https:{location}"), Purpose::Source)
        } else if location.starts_with('/') {
            let port = match self.port {
                DEFAULT_PORT => String::new(),
                port => format!(":{port}"),
            };
            let same_server = format!("{SCHEME}{}{port}{location}", self.host);
            Self::parse(&same_server, Purpose::Source)
        } else {
            Self::parse(location, Purpose::Source)
        }
    }
}

/// Visible ASCII without the characters that have no place in an address.
/// Anything else has to be percent-encoded by whoever wrote the address.
const fn is_url_byte(byte: u8) -> bool {
    byte.is_ascii_graphic()
        && !matches!(
            byte,
            b'"' | b'<' | b'>' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}'
        )
}

/// Whether a part of a path is `.` or `..`, written plainly or with `%2e`.
/// A server or a proxy may fold such a part away, and then the address
/// that is asked for is not the one that was checked.
fn is_dot_part(part: &str) -> bool {
    let plain = part.replace("%2e", ".").replace("%2E", ".");
    plain == "." || plain == ".."
}

/// Splits `name`, `name:port`, `[v6]` or `[v6]:port` and checks both parts.
fn split_authority(authority: &str) -> Result<(String, u16), UrlError> {
    if authority.contains('@') {
        return Err(UrlError::Credentials);
    }
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let (address, after) = rest.split_once(']').ok_or(UrlError::BadHost)?;
        let port = match after.strip_prefix(':') {
            Some(port) => Some(port),
            None if after.is_empty() => None,
            None => return Err(UrlError::BadHost),
        };
        (check_v6(address)?, port)
    } else {
        let (name, port) = match authority.split_once(':') {
            Some((name, port)) => (name, Some(port)),
            None => (authority, None),
        };
        (check_name(&name.to_ascii_lowercase())?, port)
    };
    Ok((host, port.map_or(Ok(DEFAULT_PORT), parse_port)?))
}

fn parse_port(text: &str) -> Result<u16, UrlError> {
    let digits = !text.is_empty() && text.len() <= 5 && text.bytes().all(|b| b.is_ascii_digit());
    text.parse::<u16>()
        .ok()
        .filter(|port| digits && *port != 0)
        .ok_or(UrlError::BadPort)
}

fn check_v6(address: &str) -> Result<String, UrlError> {
    // The standard parser takes no zone such as `%eth0`, which is right:
    // a zone only means something on this computer.
    let address = Ipv6Addr::from_str(address).map_err(|_| UrlError::BadHost)?;
    if is_public(IpAddr::V6(address)) {
        Ok(format!("[{address}]"))
    } else {
        Err(UrlError::Local)
    }
}

fn check_name(name: &str) -> Result<String, UrlError> {
    let label_ok = |label: &str| {
        !label.is_empty()
            && label.len() <= LABEL_MAX_CHARS
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    if name.is_empty() || name.len() > NAME_MAX_CHARS || !name.split('.').all(label_ok) {
        return Err(UrlError::BadHost);
    }
    let last = name.rsplit('.').next().unwrap_or(name);
    if ends_in_number(last) {
        // Windows reads such a name as an address, whatever it looks like.
        let address = Ipv4Addr::from_str(name).map_err(|_| UrlError::BadHost)?;
        return if is_public(IpAddr::V4(address)) {
            Ok(address.to_string())
        } else {
            Err(UrlError::Local)
        };
    }
    if !name.contains('.') || LOCAL_SUFFIXES.contains(&last) {
        return Err(UrlError::Local);
    }
    Ok(name.to_owned())
}

/// Whether the last part of a name makes the whole name an IPv4 address:
/// all digits, or `0x` and hexadecimal digits.
fn ends_in_number(label: &str) -> bool {
    let hex = label
        .strip_prefix("0x")
        .is_some_and(|digits| digits.bytes().all(|b| b.is_ascii_hexdigit()));
    hex || label.bytes().all(|b| b.is_ascii_digit())
}

/// Whether an address belongs to the public internet. Loopback, private,
/// link-local, shared, documentation, multicast and reserved ranges do not,
/// and neither does an IPv6 address that wraps an IPv4 address of that kind.
pub fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    let special = match a {
        0 | 10 | 127 => true,
        100 => (64..=127).contains(&b),
        169 => b == 254,
        172 => (16..=31).contains(&b),
        192 => b == 168 || (b == 0 && (c == 0 || c == 2)) || (b == 88 && c == 99),
        198 => b == 18 || b == 19 || (b == 51 && c == 100),
        203 => b == 0 && c == 113,
        _ => a >= 224,
    };
    !special
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let parts = address.segments();
    let v4 = |high: u16, low: u16| {
        let [a, b] = high.to_be_bytes();
        let [c, d] = low.to_be_bytes();
        is_public_v4(Ipv4Addr::new(a, b, c, d))
    };
    match parts {
        // IPv4-mapped and IPv4-compatible, which also covers `::` and `::1`.
        [0, 0, 0, 0, 0, 0xffff | 0, high, low] => v4(high, low),
        // The well-known NAT64 prefix.
        [0x64, 0xff9b, 0, 0, 0, 0, high, low] => v4(high, low),
        // 6to4.
        [0x2002, high, low, ..] => v4(high, low),
        // 2001::/23 holds Teredo and other special blocks; 2001:db8::/32
        // is for documentation.
        [0x2001, second, ..] => second > 0x01ff && second != 0x0db8,
        // 3fff::/20 is for documentation as well.
        [0x3fff, second, ..] => second > 0x0fff,
        // Everything public is global unicast, 2000::/3.
        [first, ..] => first & 0xe000 == 0x2000,
    }
}

#[cfg(test)]
mod range_tests;
#[cfg(test)]
mod tests;
