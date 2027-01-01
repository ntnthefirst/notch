//! Who an account is with: where its server is, and which other servers it
//! may send the app on to with the password in hand.

use crate::net::{HttpsUrl, Purpose, UrlError};

/// Where programs are told to look for calendars first (RFC 6764).
const WELL_KNOWN: &str = "/.well-known/caldav";
const ICLOUD: &str = "caldav.icloud.com";
const FASTMAIL: &str = "caldav.fastmail.com";
const NEXTCLOUD_PATH: &str = "/remote.php/dav/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Icloud,
    Fastmail,
    Nextcloud,
    /// Any other server that speaks CalDAV.
    Other,
}

impl Provider {
    pub const ALL: [Self; 4] = [Self::Icloud, Self::Fastmail, Self::Nextcloud, Self::Other];

    /// The name in the file of accounts.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Icloud => "icloud",
            Self::Fastmail => "fastmail",
            Self::Nextcloud => "nextcloud",
            Self::Other => "other",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|provider| provider.key() == key)
    }

    /// Whether the user has to say where the server is.
    pub const fn asks_server(self) -> bool {
        matches!(self, Self::Nextcloud | Self::Other)
    }

    /// The server of an account, from what the user typed where it is not
    /// known. An address without `https://` in front gets it.
    pub fn server(self, typed: &str) -> Result<HttpsUrl, UrlError> {
        let typed = typed.trim();
        let address = match self {
            Self::Icloud => format!("https://{ICLOUD}/"),
            Self::Fastmail => format!("https://{FASTMAIL}/"),
            Self::Nextcloud | Self::Other if typed.contains("://") => typed.to_owned(),
            Self::Nextcloud | Self::Other => format!("https://{typed}"),
        };
        HttpsUrl::parse(&address, Purpose::Source)
    }

    /// The addresses to ask who the user is, in order, until one answers.
    pub fn doors(self, server: &HttpsUrl, user: &str) -> Vec<HttpsUrl> {
        let path = server.target().trim_end_matches('/');
        let mut paths = Vec::new();
        match self {
            Self::Icloud => paths.push("/".to_owned()),
            Self::Fastmail => {
                paths.push(WELL_KNOWN.to_owned());
                paths.push(format!("/dav/principals/user/{}/", escaped(user)));
            }
            Self::Nextcloud if !path.contains("/remote.php") => {
                paths.push(format!("{path}{NEXTCLOUD_PATH}"));
            }
            _ if path.is_empty() => {
                paths.push(WELL_KNOWN.to_owned());
                paths.push("/".to_owned());
            }
            _ => paths.push(server.target().to_owned()),
        }
        let found = paths.iter().map(|path| server.redirect(path));
        found.filter_map(Result::ok).collect()
    }

    /// Whether the password of an account with `server` may go to `other`:
    /// the same server, one below it in name, or one of the servers the
    /// provider is known to spread its accounts over. A neighbour under the
    /// same domain is not enough, since many of those belong to somebody
    /// else, as with free host names.
    pub fn trusts(self, server: &HttpsUrl, other: &HttpsUrl) -> bool {
        let host = other.host();
        let below = host
            .strip_suffix(server.host())
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'));
        let partition = self == Self::Icloud && is_icloud_partition(host);
        (below || partition) && other.port() == server.port()
    }
}

/// `p42-caldav.icloud.com`: iCloud keeps each account at one of these.
fn is_icloud_partition(host: &str) -> bool {
    host.strip_prefix('p')
        .and_then(|rest| rest.strip_suffix(ICLOUD))
        .and_then(|rest| rest.strip_suffix('-'))
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// A name as one part of a path.
fn escaped(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for byte in part.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~@".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> HttpsUrl {
        HttpsUrl::parse(text, Purpose::Source).unwrap()
    }

    #[test]
    fn a_password_goes_to_the_server_and_what_is_below_it() {
        let trusts = |provider: Provider, server: &str, other: &str| {
            provider.trusts(&url(server), &url(other))
        };
        let cloud = "https://cloud.example.com/";
        assert!(trusts(
            Provider::Other,
            cloud,
            "https://cloud.example.com/x"
        ));
        assert!(trusts(
            Provider::Other,
            cloud,
            "https://dav.cloud.example.com/"
        ));
        for foreign in [
            "https://example.com/",
            "https://evil.example.com/",
            "https://notcloud.example.com/",
            "https://cloud.example.com.evil.net/",
            "https://cloud.example.com:8443/",
            "https://p42-caldav.icloud.com/",
        ] {
            assert!(!trusts(Provider::Other, cloud, foreign), "{foreign}");
        }
        let icloud = "https://caldav.icloud.com/";
        assert!(trusts(
            Provider::Icloud,
            icloud,
            "https://p42-caldav.icloud.com/1/"
        ));
        for foreign in [
            "https://www.icloud.com/",
            "https://p-caldav.icloud.com/",
            "https://px1-caldav.icloud.com/",
            "https://p42-caldav.icloud.com.evil.net/",
            "https://p42caldav.icloud.com/",
        ] {
            assert!(!trusts(Provider::Icloud, icloud, foreign), "{foreign}");
        }
    }

    #[test]
    fn the_server_is_known_or_typed_in_any_usual_way() {
        let server = |provider: Provider, typed: &str| {
            provider.server(typed).map(|url| url.as_str().to_owned())
        };
        assert_eq!(
            server(Provider::Icloud, "wat dan ook").unwrap(),
            "https://caldav.icloud.com/"
        );
        assert_eq!(
            server(Provider::Nextcloud, " cloud.example.com ").unwrap(),
            "https://cloud.example.com/"
        );
        assert!(server(Provider::Other, "http://cloud.example.com").is_err());
        assert!(server(Provider::Other, "nas.local").is_err());
        assert!(server(Provider::Other, "192.168.1.4").is_err());
        assert!(server(Provider::Other, "").is_err());
    }

    #[test]
    fn each_provider_is_asked_at_the_right_door() {
        let doors = |provider: Provider, typed: &str| -> Vec<String> {
            let server = provider.server(typed).unwrap();
            let doors = provider.doors(&server, "sam p@example.com");
            doors.iter().map(|url| url.target().to_owned()).collect()
        };
        assert_eq!(doors(Provider::Icloud, ""), ["/"]);
        assert_eq!(
            doors(Provider::Fastmail, ""),
            [WELL_KNOWN, "/dav/principals/user/sam%20p@example.com/"]
        );
        assert_eq!(
            doors(Provider::Nextcloud, "c.example.com"),
            ["/remote.php/dav/"]
        );
        assert_eq!(
            doors(Provider::Nextcloud, "c.example.com/nc/"),
            ["/nc/remote.php/dav/"]
        );
        assert_eq!(
            doors(Provider::Nextcloud, "https://c.example.com/remote.php/dav"),
            ["/remote.php/dav"]
        );
        assert_eq!(doors(Provider::Other, "c.example.com"), [WELL_KNOWN, "/"]);
        assert_eq!(
            doors(Provider::Other, "c.example.com/radicale/"),
            ["/radicale/"]
        );
    }

    #[test]
    fn names_in_the_file_come_back() {
        for provider in Provider::ALL {
            assert_eq!(Provider::from_key(provider.key()), Some(provider));
        }
        assert_eq!(Provider::from_key("google"), None);
    }
}
