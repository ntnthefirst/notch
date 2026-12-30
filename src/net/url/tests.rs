use super::*;

fn source(text: &str) -> Result<HttpsUrl, UrlError> {
    HttpsUrl::parse(text, Purpose::Source)
}

#[test]
fn an_https_address_is_taken_apart() {
    let url = source("https://api.example.com/v1/forecast?lat=51.05&lon=3.72").unwrap();
    assert_eq!(url.host(), "api.example.com");
    assert_eq!(url.port(), 443);
    assert_eq!(url.target(), "/v1/forecast?lat=51.05&lon=3.72");
    assert_eq!(
        url.as_str(),
        "https://api.example.com/v1/forecast?lat=51.05&lon=3.72"
    );
}

#[test]
fn the_spelling_is_made_the_same() {
    let cases = [
        (
            "HTTPS://API.Example.COM/Path",
            "https://api.example.com/Path",
        ),
        ("https://example.com", "https://example.com/"),
        ("https://example.com?q=1", "https://example.com/?q=1"),
        ("https://example.com:443/x", "https://example.com/x"),
        ("https://example.com:8443/x", "https://example.com:8443/x"),
        (
            "https://xn--caf-dma.example/",
            "https://xn--caf-dma.example/",
        ),
        ("https://8.8.8.8/dns", "https://8.8.8.8/dns"),
        (
            "https://[2606:4700:4700:0:0:0:0:1111]/",
            "https://[2606:4700:4700::1111]/",
        ),
        (
            "https://[2606:4700::1]:8443/x",
            "https://[2606:4700::1]:8443/x",
        ),
        (
            "https://example.com/users/@me",
            "https://example.com/users/@me",
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(source(text).unwrap().as_str(), expected, "{text}");
    }
}

#[test]
fn only_https_is_taken() {
    for text in [
        "",
        "example.com",
        "http://example.com/",
        "file:///C:/Windows/win.ini",
        "file://server/share/x",
        "ftp://example.com/",
        "javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "ms-settings:privacy",
        "shell:startup",
        "vbscript:msgbox(1)",
        "\\\\server\\share",
        "C:\\Windows\\System32\\calc.exe",
        "//example.com/",
        "https:/example.com/",
        "https:example.com",
        " https://example.com/",
        "\thttps://example.com/",
        "https\u{ff1a}//example.com/",
        "h\u{74}tps\u{37e}//example.com/",
    ] {
        assert_eq!(source(text), Err(UrlError::NotHttps), "{text:?}");
        assert_eq!(
            HttpsUrl::parse(text, Purpose::Link),
            Err(UrlError::NotHttps),
            "{text:?}"
        );
    }
}

#[test]
fn names_and_passwords_are_refused() {
    for text in [
        "https://user@example.com/",
        "https://user:secret@example.com/",
        "https://example.com@evil.example/",
        "https://@example.com/",
    ] {
        assert_eq!(source(text), Err(UrlError::Credentials), "{text}");
    }
}

#[test]
fn this_computer_and_the_local_network_are_refused() {
    for text in [
        "https://localhost/",
        "https://LOCALHOST:8443/",
        "https://app.localhost/",
        "https://router/",
        "https://nas:5001/",
        "https://printer.local/",
        "https://server.lan/",
        "https://wiki.corp/",
        "https://db.internal/",
        "https://box.home/",
        "https://gw.home.arpa/",
        "https://1.0.0.127.in-addr.arpa/",
        "https://127.0.0.1/",
        "https://127.255.255.254/",
        "https://0.0.0.0/",
        "https://10.0.0.1/",
        "https://172.16.0.1/",
        "https://172.31.255.255/",
        "https://192.168.1.1/",
        "https://169.254.169.254/latest/meta-data/",
        "https://100.64.0.1/",
        "https://224.0.0.1/",
        "https://255.255.255.255/",
        "https://[::1]/",
        "https://[::]/",
        "https://[0:0:0:0:0:0:0:1]:8443/",
        "https://[::ffff:127.0.0.1]/",
        "https://[::ffff:192.168.1.1]/",
        "https://[::ffff:c0a8:101]/",
        "https://[::10.0.0.1]/",
        "https://[64:ff9b::7f00:1]/",
        "https://[2002:c0a8:101::1]/",
        "https://[fc00::1]/",
        "https://[fd12:3456:789a::1]/",
        "https://[fe80::1]/",
        "https://[fec0::1]/",
        "https://[ff02::1]/",
        "https://[2001:db8::1]/",
        "https://[2001::1]/",
    ] {
        assert_eq!(source(text), Err(UrlError::Local), "{text}");
        assert_eq!(
            HttpsUrl::parse(text, Purpose::Link),
            Err(UrlError::Local),
            "{text}"
        );
    }
}

#[test]
fn odd_spellings_of_an_address_are_refused() {
    for text in [
        "https://2130706433/",
        "https://017700000001/",
        "https://0x7f000001/",
        "https://0x7f.0.0.1/",
        "https://0X7F.1/",
        "https://127.1/",
        "https://127.0.1/",
        "https://0177.0.0.1/",
        "https://127.0.0.01/",
        "https://1.2.3.4.5/",
        "https://256.1.1.1/",
        "https://example.0x10/",
        "https://example.123/",
        "https://[::1%eth0]/",
        "https://[fe80::1%25eth0]/",
        "https://[::1/",
        "https://[::1]x/",
        "https://[127.0.0.1]/",
        "https://[]/",
    ] {
        assert_eq!(source(text), Err(UrlError::BadHost), "{text}");
    }
}

#[test]
fn broken_server_names_are_refused() {
    let long_label = format!("https://{}.example/", "a".repeat(64));
    let long_name = format!("https://{}example.com/", "a.".repeat(125));
    for text in [
        "https://",
        "https:///path",
        "https://?q=1",
        "https://.example.com/",
        "https://example.com./",
        "https://example..com/",
        "https://-example.com/",
        "https://example-.com/",
        "https://exa_mple.com/",
        "https://exa%6dple.com/",
        "https://example.com%2f.evil.example/",
        "https://exa*mple.com/",
        long_label.as_str(),
        long_name.as_str(),
    ] {
        assert_eq!(source(text), Err(UrlError::BadHost), "{text}");
    }
}

#[test]
fn broken_ports_are_refused() {
    for text in [
        "https://example.com:/",
        "https://example.com:0/",
        "https://example.com:65536/",
        "https://example.com:99999999/",
        "https://example.com:+443/",
        "https://example.com:44a/",
        "https://example.com:443:443/",
        "https://[2606:4700::1]:/",
        "https://[2606:4700::1]:x/",
    ] {
        assert_eq!(source(text), Err(UrlError::BadPort), "{text}");
    }
}

#[test]
fn characters_that_do_not_belong_in_an_address_are_refused() {
    for text in [
        "https://example.com/a b",
        "https://example.com/a\tb",
        "https://example.com/a\nHost: evil.example",
        "https://example.com/\r\nSet-Cookie: x=1",
        "https://example.com/\0",
        "https://example.com\\@evil.example/",
        "https://example.com/<script>",
        "https://example.com/\"quoted\"",
        "https://example.com/{{param.x}}",
        "https://example.com/caf\u{e9}",
        "https://ex\u{430}mple.com/",
        "https://example.com/\u{202e}",
    ] {
        assert_eq!(source(text), Err(UrlError::BadCharacter), "{text:?}");
    }
}

#[test]
fn an_address_has_a_longest_length() {
    let fits = format!("https://example.com/{}", "a".repeat(URL_MAX_CHARS - 20));
    assert_eq!(fits.len(), URL_MAX_CHARS);
    assert!(source(&fits).is_ok());
    assert_eq!(source(&format!("{fits}a")), Err(UrlError::TooLong));
    assert_eq!(source(&"a".repeat(10_000_000)), Err(UrlError::TooLong));
}

#[test]
fn a_fragment_is_for_links_only() {
    assert_eq!(
        source("https://example.com/page#part"),
        Err(UrlError::Fragment)
    );
    let link = HttpsUrl::parse("https://example.com/page#part", Purpose::Link).unwrap();
    assert_eq!(link.as_str(), "https://example.com/page#part");
    assert_eq!(link.target(), "/page");
}

#[test]
fn a_path_has_no_dot_parts() {
    for path in [
        "/a/../b",
        "/..",
        "/../",
        "/a/./b",
        "/.",
        "/a/%2e%2e/b",
        "/a/%2E%2e/b",
        "/a/.%2e/b",
        "/%2e",
        "/a/..?x=1",
    ] {
        let text = format!("https://example.com{path}");
        assert_eq!(source(&text), Err(UrlError::Dots), "{path}");
    }
    // Dots inside a name, and anything after the question mark, are fine.
    for path in [
        "/v1.2/data.json",
        "/a/...",
        "/a/..b/c",
        "/.well-known/x",
        "/a?path=../b",
        "/a/..%2Fb",
    ] {
        let text = format!("https://example.com{path}");
        assert!(source(&text).is_ok(), "{path}");
    }
    let from = source("https://example.com/a/b").unwrap();
    assert_eq!(from.redirect("/../admin"), Err(UrlError::Dots));
}

#[test]
fn a_redirect_is_held_to_the_same_rules() {
    let from = source("https://api.example.com:8443/v1/data?x=1").unwrap();
    let to = |location: &str| from.redirect(location).map(|url| url.as_str().to_owned());

    assert_eq!(
        to("https://cdn.example.net/data.json").as_deref(),
        Ok("https://cdn.example.net/data.json")
    );
    assert_eq!(
        to("/v2/data").as_deref(),
        Ok("https://api.example.com:8443/v2/data")
    );
    assert_eq!(
        to("//mirror.example.org/data").as_deref(),
        Ok("https://mirror.example.org/data")
    );
    assert_eq!(
        to(" /v2/data#top ").as_deref(),
        Ok("https://api.example.com:8443/v2/data")
    );

    assert_eq!(
        to("http://api.example.com/v1/data"),
        Err(UrlError::NotHttps)
    );
    assert_eq!(to("data.json"), Err(UrlError::NotHttps));
    assert_eq!(to("../data.json"), Err(UrlError::NotHttps));
    assert_eq!(to(""), Err(UrlError::NotHttps));
    assert_eq!(to("file:///C:/secret.txt"), Err(UrlError::NotHttps));
    assert_eq!(to("https://127.0.0.1/admin"), Err(UrlError::Local));
    assert_eq!(to("https://localhost/admin"), Err(UrlError::Local));
    assert_eq!(to("//192.168.1.1/admin"), Err(UrlError::Local));
    assert_eq!(to("//[::1]/admin"), Err(UrlError::Local));
    assert_eq!(
        to("https://user:pw@example.com/"),
        Err(UrlError::Credentials)
    );
}

#[test]
fn every_error_has_its_own_sentence() {
    let errors = [
        UrlError::TooLong,
        UrlError::NotHttps,
        UrlError::Credentials,
        UrlError::BadHost,
        UrlError::Local,
        UrlError::BadPort,
        UrlError::BadCharacter,
        UrlError::Fragment,
        UrlError::Dots,
    ];
    let mut seen = Vec::new();
    for error in errors {
        assert!(!seen.contains(&error.text()), "{error:?}");
        seen.push(error.text());
    }
}
