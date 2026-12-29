//! Web links: full `http` and `https` addresses, and bare domains that can
//! hardly be anything else.

use std::fmt;

use crate::theme::clipboard::LINK_MAX_LENGTH;

const SCHEMES: [&str; 2] = ["https://", "http://"];
/// The scheme a bare domain gets.
const DEFAULT_SCHEME: &str = "https://";
/// Longest part between two dots of a host name.
const LABEL_MAX: usize = 63;
const PORT_MAX: u32 = 65_535;

/// Endings that make a bare name a domain on their own.
const SURE_ENDINGS: &[&str] = &[
    "com", "org", "net", "edu", "gov", "eu", "be", "nl", "de", "fr", "uk", "lu", "es", "ch", "se",
    "dk", "fi", "pt", "cz", "ie", "us", "ca", "au", "nz", "jp", "cn", "br", "ru", "za", "info",
    "biz", "dev", "app", "io", "co", "tv", "xyz", "online", "site", "shop", "store", "tech",
    "cloud", "blog",
];

/// Endings that are real, but also a file type or an everyday word:
/// `main.rs`, `notes.md`, `logo.ai`. They count only with `www.` in front
/// or a path behind.
const SHARED_ENDINGS: &[&str] = &[
    "ai", "it", "in", "to", "is", "at", "no", "pl", "sh", "rs", "md", "py", "cc", "so", "am", "fm",
    "ly", "gg", "me", "ms", "ws", "vc", "im", "la", "li",
];

/// A link that can be opened. The address always starts with a scheme.
#[derive(Clone, PartialEq, Eq)]
pub struct Link {
    url: String,
}

impl Link {
    pub fn url(&self) -> &str {
        &self.url
    }
}

impl fmt::Debug for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Link(..)")
    }
}

/// Reads a text that is one link and nothing else.
pub fn parse(text: &str) -> Option<Link> {
    let text = text.trim();
    if text.is_empty() || text.len() > LINK_MAX_LENGTH || text.chars().any(unfit) {
        return None;
    }
    if let Some(rest) = strip_scheme(text) {
        return has_host(rest).then(|| Link {
            url: text.to_owned(),
        });
    }
    is_bare_domain(text).then(|| Link {
        url: format!("{DEFAULT_SCHEME}{text}"),
    })
}

/// Characters no address is written with. Invisible ones are refused on
/// purpose: they can make an address look like another one.
fn unfit(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || matches!(c, '<' | '>' | '"' | '`')
        || matches!(
            c,
            '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{2069}' | '\u{feff}'
        )
}

fn strip_scheme(text: &str) -> Option<&str> {
    SCHEMES.iter().find_map(|scheme| {
        let (head, rest) = text.split_at_checked(scheme.len())?;
        head.eq_ignore_ascii_case(scheme).then_some(rest)
    })
}

/// Where the host ends and the path, query or fragment begins.
fn split_host(text: &str) -> (&str, &str) {
    let end = text.find(['/', '?', '#']).unwrap_or(text.len());
    text.split_at(end)
}

/// Whether what follows the scheme starts with a usable host.
fn has_host(rest: &str) -> bool {
    let (authority, _) = split_host(rest);
    // A name and password in front of the host is rare in honest links
    // and a classic way to disguise where a link leads.
    if authority.contains('@') {
        return false;
    }
    if let Some(inner) = authority.strip_prefix('[') {
        let Some((address, after)) = inner.split_once(']') else {
            return false;
        };
        let numeric = address
            .chars()
            .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.'));
        let port_fits = after.is_empty() || after.strip_prefix(':').is_some_and(is_port);
        return address.contains(':') && numeric && port_fits;
    }
    match authority.rsplit_once(':') {
        Some((host, port)) => is_port(port) && is_host_name(host),
        None => is_host_name(authority),
    }
}

fn is_port(text: &str) -> bool {
    text.len() <= 5
        && text.bytes().all(|byte| byte.is_ascii_digit())
        && text.parse::<u32>().is_ok_and(|port| port <= PORT_MAX)
}

/// Names separated by dots, each of letters, digits and inner hyphens.
fn is_host_name(host: &str) -> bool {
    host.split('.').all(|label| {
        !label.is_empty()
            && label.chars().count() <= LABEL_MAX
            && label.chars().all(|c| c.is_alphanumeric() || c == '-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    })
}

/// A domain written without a scheme, such as `example.com/page`.
fn is_bare_domain(text: &str) -> bool {
    let (host, tail) = split_host(text);
    if !is_host_name(host) {
        return false;
    }
    let labels: Vec<&str> = host.split('.').collect();
    let [.., name, ending] = labels.as_slice() else {
        return false;
    };
    let ending = ending.to_ascii_lowercase();
    // "1.2.dev" is a version, not a site.
    if !name.chars().any(char::is_alphabetic) {
        return false;
    }
    let spelled_out = ending.len() >= 2 && ending.bytes().all(|byte| byte.is_ascii_alphabetic());
    let www = labels.len() >= 3 && labels[0].eq_ignore_ascii_case("www");
    (www && spelled_out)
        || SURE_ENDINGS.contains(&ending.as_str())
        || (tail.starts_with('/') && SHARED_ENDINGS.contains(&ending.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Option<String> {
        parse(text).map(|link| link.url().to_owned())
    }

    #[test]
    fn full_addresses_are_kept_as_written() {
        for text in [
            "https://example.com",
            "http://example.com/path?q=1&r=2#frag",
            "HTTPS://EXAMPLE.COM/A",
            "https://sub.domain.example.co.uk/",
            "http://localhost:3000",
            "http://intranet/",
            "https://192.168.1.10:8443/admin",
            "https://[::1]:8080/x",
            "https://[2001:db8::1]/",
            "https://example.com/pad/met%20spatie",
            "https://xn--mnchen-3ya.de",
            "https://example.com/a_(b)?c=d,e;f",
        ] {
            assert_eq!(url(text).as_deref(), Some(text), "{text}");
        }
    }

    #[test]
    fn addresses_outside_ascii_are_links_too() {
        for text in [
            "https://m\u{fc}nchen.de/stra\u{df}e",
            "https://example.com/\u{65e5}\u{672c}\u{8a9e}",
            "https://\u{4f8b}\u{3048}.jp",
        ] {
            assert_eq!(url(text).as_deref(), Some(text), "{text}");
        }
        assert_eq!(
            url("m\u{fc}nchen.de").as_deref(),
            Some("https://m\u{fc}nchen.de")
        );
    }

    #[test]
    fn surrounding_white_space_is_dropped() {
        assert_eq!(
            url("  https://example.com\r\n").as_deref(),
            Some("https://example.com")
        );
    }

    #[test]
    fn clear_bare_domains_get_a_scheme() {
        for (text, expected) in [
            ("example.com", "https://example.com"),
            ("Example.COM", "https://Example.COM"),
            ("ucll.be", "https://ucll.be"),
            ("www.example.com", "https://www.example.com"),
            ("nos.nl/artikel/123", "https://nos.nl/artikel/123"),
            ("sub.example.org/a?b=c", "https://sub.example.org/a?b=c"),
            ("bbc.co.uk", "https://bbc.co.uk"),
            ("example.com/", "https://example.com/"),
            ("example.com?x=1", "https://example.com?x=1"),
        ] {
            assert_eq!(url(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn shared_endings_need_www_or_a_path() {
        for text in [
            "claude.ai/chat",
            "docs.rs/serde",
            "bit.ly/3abc",
            "www.logo.ai",
        ] {
            assert!(parse(text).is_some(), "{text}");
        }
        for text in [
            "logo.ai",
            "main.rs",
            "notes.md",
            "run.sh",
            "app.py",
            "main.rs#L10",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
        assert!(parse("www.something.museum").is_some());
    }

    #[test]
    fn other_schemes_are_not_links() {
        for text in [
            "ftp://example.com",
            "mailto:jan@example.com",
            "javascript:alert(1)",
            "file:///C:/x.txt",
            "data:text/plain,hi",
            "htp://example.com",
            "https:/example.com",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn broken_hosts_are_not_links() {
        for text in [
            "https://",
            "http:///path",
            "https://-bad.com",
            "https://bad-.com",
            "https://example..com",
            "https://.com",
            "https://example.com.",
            "https://example.com:port/",
            "https://example.com:999999/",
            "https://example.com:70000/",
            "https://[::1",
            "https://[example.com]/",
            "https://exa_mple.com",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_name_in_front_of_the_host_is_refused() {
        for text in [
            "https://user:pw@example.com",
            "https://example.com@evil.example/",
            "jan@example.com",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
        // Further on, an at sign is an ordinary character.
        assert!(parse("https://example.com/@jan").is_some());
    }

    #[test]
    fn text_with_spaces_or_hidden_characters_is_not_a_link() {
        for text in [
            "https:// example.com",
            "https://exa mple.com",
            "example.com en meer",
            "two words.com",
            "https://example.com\nhttps://example.org",
            "https://exam\u{200b}ple.com",
            "https://example.com/\u{202e}gpj.exe",
            "exa\u{ad}mple.com",
            "https://example.com/\u{7}",
            "https://example.com/<script>",
            "\"https://example.com\"",
            "https://example.com/a\u{a0}b",
        ] {
            assert_eq!(parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn words_files_and_numbers_are_not_bare_domains() {
        for text in [
            "",
            "example",
            "com",
            ".com",
            "e.g.",
            "i.e.",
            "etc.",
            "photo.png",
            "notes.txt",
            "v1.2.3",
            "3.14",
            "1.000",
            "1.2.dev",
            "Hello.World",
            "example.com:8080",
            "example.com.",
            "www.example",
            "example.c",
            "a..b.com",
            "-a.com",
            "foo.bar/baz",
            "and/or",
            "src/main.rs",
            "C:\\Users\\x.com",
            "192.168.1.1",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn very_long_text_is_not_looked_at() {
        let long = format!("https://example.com/{}", "a".repeat(LINK_MAX_LENGTH));
        assert_eq!(parse(&long), None);
    }

    #[test]
    fn the_address_stays_out_of_debug_output() {
        let link = parse("https://example.com/secret").unwrap();
        assert_eq!(format!("{link:?}"), "Link(..)");
    }
}
