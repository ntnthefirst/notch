use super::*;

/// The pieces as lines of text, with a link as `[words](address)`.
fn shown(body: &Body) -> Vec<String> {
    let line = |piece: &Piece| match piece {
        Piece::Text(text) => text.clone(),
        Piece::Link { words, url } => format!("[{words}]({})", url.as_str()),
    };
    body.pieces.iter().map(line).collect()
}

fn html(text: &str) -> Vec<String> {
    shown(&read(
        format!("Content-Type: text/html; charset=utf-8\r\n\r\n{text}").as_bytes(),
        false,
    ))
}

fn plain_text(text: &str) -> Vec<String> {
    shown(&read(format!("Subject: x\r\n\r\n{text}").as_bytes(), false))
}

#[test]
fn html_becomes_paragraphs_and_lines() {
    assert_eq!(
        html(
            "<html><head><title>T</title><style>p{}</style></head><body><p>Dag  Zo&euml;,</p>\n<p>Tot <b>morgen</b>.<br>Jan</p></body></html>"
        ),
        ["Dag Zo\u{eb},", "Tot morgen.\nJan"]
    );
    // How a mail program writes lines and an empty line between them.
    assert_eq!(
        html("<div>een</div><div>twee</div><div><br></div><div>drie</div>"),
        ["een\ntwee", "drie"]
    );
    assert_eq!(
        html("<ul><li>melk</li><li>brood</li></ul>"),
        ["\u{2022} melk\n\u{2022} brood"]
    );
    assert_eq!(
        html("1 < 2 &amp; 3 &gt; 2 &#8364; &#x41; &onbekend; &"),
        ["1 < 2 & 3 > 2 \u{20ac} A &onbekend; &"]
    );
}

#[test]
fn what_is_hidden_or_runs_is_left_out() {
    let text = "a<script>if (1 < 2) alert('x')</script><!-- <p>b -->\
        <div style=\"Display: none\">c<div>d</div>e</div>\
        <img src=\"https://example.com/track.gif\" alt=\"f\"><span>g</span>";
    assert_eq!(html(text), ["ag"]);
    // One that never ends hides nothing but itself.
    assert_eq!(html("<div style='display:none'>a"), ["a"]);
}

#[test]
fn a_link_shows_its_words_and_where_it_really_goes() {
    assert_eq!(
        html("<p>Zie <a href=\"https://example.com/a?b=1&amp;c=2\">de agenda</a> van morgen.</p>"),
        [
            "Zie de agenda van morgen.",
            "[de agenda](https://example.com/a?b=1&c=2)"
        ]
    );
    // A paragraph that is only a link, and a button that is a picture.
    assert_eq!(
        html(
            "<p><a href='https://example.com/ok'>Bevestigen</a></p><a href='https://example.com/p'><img alt='Bekijk'></a>"
        ),
        [
            "[Bevestigen](https://example.com/ok)",
            "[Bekijk](https://example.com/p)"
        ]
    );
}

#[test]
fn only_https_links_to_the_internet_are_links() {
    for address in [
        "http://example.com/",
        "javascript:alert(1)",
        "file:///C:/Windows/notepad.exe",
        "https://user:pass@example.com/",
        "https://192.168.1.1/",
        "ms-settings:privacy",
        "data:text/html,x",
        "",
    ] {
        assert_eq!(
            html(&format!("<a href=\"{address}\">hier</a>")),
            ["hier"],
            "{address}"
        );
    }
}

#[test]
fn plain_text_gets_its_broken_lines_back() {
    let long = "Dit is een regel die door het mailprogramma is afgebroken omdat hij";
    assert_eq!(
        plain_text(&format!(
            "{long}\r\nte lang was.\r\n\r\nGroet,\r\nJan\r\n> eerder\r\n"
        )),
        [
            format!("{long} te lang was."),
            "Groet,\nJan\n> eerder".to_owned()
        ]
    );
}

#[test]
fn addresses_in_plain_text_are_links_too() {
    assert_eq!(
        plain_text("Kijk op (https://example.com/a).\n\n<https://example.com/b>\n"),
        [
            "Kijk op (https://example.com/a).",
            "[https://example.com/a](https://example.com/a)",
            "[https://example.com/b](https://example.com/b)",
        ]
    );
}

#[test]
fn the_html_is_read_before_the_plain_text_unless_there_is_nothing_in_it() {
    let mail = |html: &str| {
        let text = format!(
            "Content-Type: multipart/alternative; boundary=\"b 1\"\r\n\r\n\
             --b 1\r\nContent-Type: text/plain\r\n\r\nplat\r\n\
             --b 1\r\nContent-Type: text/html\r\n\r\n{html}\r\n--b 1--\r\n"
        );
        shown(&read(text.as_bytes(), false))
    };
    assert_eq!(mail("<p>mooi</p>"), ["mooi"]);
    assert_eq!(mail("<img src=x>"), ["plat"]);
}

#[test]
fn a_message_without_end_stays_within_its_limits() {
    let body = read(format!("\r\n{}", "woord ".repeat(50_000)).as_bytes(), false);
    assert!(body.cut);
    let text = |piece: &Piece| match piece {
        Piece::Text(text) => text.chars().filter(|c| !c.is_whitespace()).count(),
        Piece::Link { .. } => 0,
    };
    assert_eq!(body.pieces.iter().map(text).sum::<usize>(), MAX_TEXT_CHARS);
    let many = "<p>a <a href='https://example.com/1'>b</a></p>".repeat(1_000);
    let body = read(
        format!("Content-Type: text/html\r\n\r\n{many}").as_bytes(),
        false,
    );
    assert!(body.cut && body.pieces.len() <= MAX_PIECES + MAX_LINKS);
    // Deep and broken input comes to an end as well.
    html(&"<div style='display:none'>".repeat(20_000));
    html(&"<".repeat(20_000));
    html("<a href=\"https://example.com");
}

#[test]
fn what_was_written_never_shows_up_in_debug_output() {
    let body = read(b"\r\ngeheim", false);
    assert_eq!(format!("{body:?}"), "Body(1 pieces)");
}
