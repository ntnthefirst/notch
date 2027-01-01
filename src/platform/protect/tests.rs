//! Sealing and opening happen in memory: nothing here writes a file or
//! changes anything of the user.

use super::*;

const LINK: &str = "https://calendar.example.com/private-0123456789abcdef/basic.ics";

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[test]
fn what_is_sealed_opens_again() {
    for length in [0_usize, 1, 16, 1_000, 100_000] {
        let plain: Vec<u8> = (0..length).map(|index| (index % 251) as u8).collect();
        let sealed = seal(&plain).unwrap();
        assert_eq!(&*open(&sealed).unwrap(), &plain[..], "{length} bytes");
    }
}

#[test]
fn a_seal_does_not_show_what_is_in_it() {
    let secret = b"a secret that must not be readable in the file";
    let sealed = seal(secret).unwrap();
    assert!(!contains(&sealed, secret));
    assert!(!contains(&sealed, &secret[..8]));
    // Two seals of the same secret differ, so a file does not even show
    // that two secrets are the same.
    assert_ne!(sealed, seal(secret).unwrap());
}

#[test]
fn only_a_whole_seal_of_this_app_opens() {
    let sealed = seal(b"secret").unwrap();
    assert!(open(&[]).is_err());
    assert!(open(b"not a seal at all").is_err());
    assert!(open(&sealed[..sealed.len() - 1]).is_err());
    let mut changed = sealed.clone();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    assert!(open(&changed).is_err());

    // What was sealed with other bytes mixed in, as another program
    // would, does not open here.
    let foreign = protect(b"secret", b"another program").unwrap();
    assert!(open(&foreign).is_err());
    assert_eq!(
        &*unprotect(&foreign, b"another program").unwrap(),
        b"secret"
    );
}

#[test]
fn wiping_leaves_only_zeros() {
    let mut bytes = *b"secret";
    wipe(&mut bytes);
    assert_eq!(bytes, [0; 6]);
    wipe::<u8>(&mut []);
}

#[test]
fn what_was_opened_stays_out_of_debug_output() {
    let sealed = seal(b"secret").unwrap();
    let plain = open(&sealed).unwrap();
    assert_eq!(format!("{plain:?}"), "Plain(..)");
}

#[test]
fn a_link_is_never_printed() {
    let link = SecretLink::new(LINK).unwrap();
    for shown in [format!("{link:?}"), format!("{link}"), format!("{link:#?}")] {
        assert!(!shown.contains("example"), "{shown}");
        assert!(!shown.contains("private"), "{shown}");
        assert!(!shown.contains("0123456789abcdef"), "{shown}");
    }
    let wrapped = format!("{:?}", Some((7, link.clone())));
    assert!(!wrapped.contains("example"));
    assert_eq!(link.expose(), LINK);
}

#[test]
fn a_link_is_sealed_and_opened_as_a_link() {
    let link = SecretLink::new(LINK).unwrap();
    let sealed = link.seal().unwrap();
    assert!(!contains(&sealed, LINK.as_bytes()));
    assert!(!contains(&sealed, b"calendar.example.com"));
    assert!(SecretLink::open(&sealed).unwrap() == link);

    // A seal of something else is not a link.
    for other in [
        &b"http://example.com/a.ics"[..],
        b"just some text",
        b"\xff\xfe",
        b"",
    ] {
        assert!(SecretLink::open(&seal(other).unwrap()).is_err());
    }
    assert!(SecretLink::open(b"not a seal").is_err());
}

#[test]
fn only_links_the_app_will_contact_are_taken() {
    let taken = [
        (LINK, LINK),
        ("  https://example.com/a.ics\n", "https://example.com/a.ics"),
        ("HTTPS://Example.com/A.ics", "https://Example.com/A.ics"),
        ("webcal://example.com/a.ics", "https://example.com/a.ics"),
        ("WebCal://example.com/a.ics", "https://example.com/a.ics"),
        ("webcals://example.com/a.ics", "https://example.com/a.ics"),
        (
            "https://example.com:8443/a.ics?key=1&x=%20#top",
            "https://example.com:8443/a.ics?key=1&x=%20#top",
        ),
        ("https://example.com", "https://example.com"),
    ];
    for (given, kept) in taken {
        let link = SecretLink::new(given).unwrap_or_else(|| panic!("{given}"));
        assert_eq!(link.expose(), kept);
    }
    let refused = [
        "",
        "example.com/a.ics",
        "http://example.com/a.ics",
        "ftp://example.com/a.ics",
        "file:///C:/a.ics",
        "https://",
        "https:///a.ics",
        "https://?a=b",
        "https://user:password@example.com/a.ics",
        "https://example.com@evil.example/a.ics",
        "https://example.com/a b.ics",
        "https://example.com/a\\b.ics",
        "https://example.com/a\tb.ics",
        "https://example.com/a\r\nHost: evil.example",
        "https://example.com/\u{e9}.ics",
        "https://example.com/\"quoted\"",
        "htt",
        "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}",
    ];
    for given in refused {
        assert!(SecretLink::new(given).is_none(), "{given:?}");
    }
    let fits = format!("https://example.com/{}", "a".repeat(MAX_LINK_BYTES - 20));
    assert!(SecretLink::new(&fits).is_some());
    assert!(SecretLink::new(&format!("{fits}a")).is_none());
}
