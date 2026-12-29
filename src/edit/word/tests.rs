use super::*;

/// Splits a picture of a text at its `|` into the text and that place.
fn place(picture: &str) -> (String, usize) {
    let at = picture.find('|').unwrap();
    (picture.replacen('|', "", 1), at)
}

/// The same picture with the `|` moved to `at`.
fn draw(text: &str, at: usize) -> String {
    format!("{}|{}", &text[..at], &text[at..])
}

fn forward(picture: &str) -> String {
    let (text, at) = place(picture);
    draw(&text, next_start(&text, at))
}

fn backward(picture: &str) -> String {
    let (text, at) = place(picture);
    draw(&text, prev_start(&text, at))
}

/// The word a double click at the `|` selects, between brackets.
fn clicked(picture: &str) -> String {
    let (text, at) = place(picture);
    let word = around(&text, at);
    format!(
        "{}<{}>{}",
        &text[..word.start],
        &text[word.clone()],
        &text[word.end..]
    )
}

#[test]
fn forward_lands_on_the_start_of_the_next_word() {
    let cases = [
        ("|een twee drie", "een |twee drie"),
        ("e|en twee drie", "een |twee drie"),
        ("een| twee drie", "een |twee drie"),
        ("een |twee drie", "een twee |drie"),
        ("een twee |drie", "een twee drie|"),
        ("een twee drie|", "een twee drie|"),
        ("|een   twee", "een   |twee"),
        ("|", "|"),
        ("|   ", "   |"),
    ];
    for (from, to) in cases {
        assert_eq!(forward(from), to, "{from}");
    }
}

#[test]
fn backward_lands_on_the_start_of_the_word_before() {
    let cases = [
        ("een twee drie|", "een twee |drie"),
        ("een twee dr|ie", "een twee |drie"),
        ("een twee |drie", "een |twee drie"),
        ("een twee| drie", "een |twee drie"),
        ("een| twee", "|een twee"),
        ("|een", "|een"),
        ("een   |twee", "|een   twee"),
        ("   |", "|   "),
        ("|", "|"),
    ];
    for (from, to) in cases {
        assert_eq!(backward(from), to, "{from}");
    }
}

#[test]
fn punctuation_is_a_run_of_its_own() {
    let cases = [
        ("|foo(bar), baz", "foo|(bar), baz"),
        ("foo|(bar), baz", "foo(|bar), baz"),
        ("foo(|bar), baz", "foo(bar|), baz"),
        ("foo(bar|), baz", "foo(bar), |baz"),
        ("|e-mail", "e|-mail"),
        ("e|-mail", "e-|mail"),
        ("|... en dan", "... |en dan"),
    ];
    for (from, to) in cases {
        assert_eq!(forward(from), to, "{from}");
    }
    let cases = [
        ("foo(bar), baz|", "foo(bar), |baz"),
        ("foo(bar), |baz", "foo(bar|), baz"),
        ("foo(bar|), baz", "foo(|bar), baz"),
        ("foo(|bar), baz", "foo|(bar), baz"),
        ("e-mail|", "e-|mail"),
    ];
    for (from, to) in cases {
        assert_eq!(backward(from), to, "{from}");
    }
}

#[test]
fn an_apostrophe_between_letters_belongs_to_the_word() {
    let cases = [
        ("|zo'n dag", "zo'n |dag"),
        ("|auto's kopen", "auto's |kopen"),
        ("|don\u{2019}t stop", "don\u{2019}t |stop"),
        ("|it's", "it's|"),
        // At the edge of a word it is punctuation.
        ("|'s avonds", "'|s avonds"),
        ("|'quoted'", "'|quoted'"),
        ("'|quoted'", "'quoted|'"),
    ];
    for (from, to) in cases {
        assert_eq!(forward(from), to, "{from}");
    }
    assert_eq!(backward("zo'n|"), "|zo'n");
    assert_eq!(backward("'s avonds|"), "'s |avonds");
}

#[test]
fn accents_digits_and_underscores_are_word_characters() {
    let cases = [
        ("|één twee", "één |twee"),
        ("|e\u{301}e\u{301}n twee", "e\u{301}e\u{301}n |twee"),
        ("|coo\u{308}peratie nu", "coo\u{308}peratie |nu"),
        ("|\u{133}sbeer", "\u{133}sbeer|"),
        ("|naam_2 = 3", "naam_2 |= 3"),
        ("|14u30 tandarts", "14u30 |tandarts"),
    ];
    for (from, to) in cases {
        assert_eq!(forward(from), to, "{from}");
    }
    assert_eq!(backward("één twee|"), "één |twee");
    assert_eq!(backward("e\u{301}e\u{301}n|"), "|e\u{301}e\u{301}n");
}

#[test]
fn a_line_break_is_a_stop_of_its_own() {
    let cases = [
        ("een|\ntwee", "een\n|twee"),
        ("een|\r\ntwee", "een\r\n|twee"),
        ("een |\ntwee", "een \n|twee"),
        ("|een \ntwee", "een |\ntwee"),
        ("een|\n\n\ntwee", "een\n|\n\ntwee"),
        ("een\n|  twee", "een\n  |twee"),
    ];
    for (from, to) in cases {
        assert_eq!(forward(from), to, "{from:?}");
    }
    let cases = [
        ("een\n|twee", "een|\ntwee"),
        ("een\r\n|twee", "een|\r\ntwee"),
        ("een\n\n|twee", "een\n|\ntwee"),
        ("een\n  |twee", "een\n|  twee"),
        ("een\ntwee|", "een\n|twee"),
    ];
    for (from, to) in cases {
        assert_eq!(backward(from), to, "{from:?}");
    }
}

#[test]
fn emoji_are_stepped_over_whole() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let flag = "\u{1f1e7}\u{1f1ea}";
    assert_eq!(
        forward(&format!("|{family}{flag} hallo")),
        format!("{family}{flag} |hallo")
    );
    assert_eq!(
        forward(&format!("|hallo{family}")),
        format!("hallo|{family}")
    );
    assert_eq!(
        backward(&format!("hallo {family}{flag}|")),
        format!("hallo |{family}{flag}")
    );
}

#[test]
fn a_double_click_selects_the_word_it_touches() {
    let cases = [
        ("een tw|ee drie", "een <twee> drie"),
        ("een |twee drie", "een <twee> drie"),
        // Just behind the last letter still means that word.
        ("een twee| drie", "een <twee> drie"),
        ("|een", "<een>"),
        ("een|", "<een>"),
        ("zo'|n dag", "<zo'n> dag"),
        ("e\u{301}e\u{301}|n", "<e\u{301}e\u{301}n>"),
        ("naam_2|", "<naam_2>"),
    ];
    for (from, to) in cases {
        assert_eq!(clicked(from), to, "{from}");
    }
}

#[test]
fn a_double_click_beside_no_word_selects_space_or_one_symbol() {
    let flag = "\u{1f1e7}\u{1f1ea}";
    let cases = [
        ("een  | twee", "een<   >twee".to_owned()),
        ("a, |.b", "a, <.>b".to_owned()),
        ("wat|?!", "<wat>?!".to_owned()),
        ("wat?|!", "wat?<!>".to_owned()),
        ("wat?!|", "wat?<!>".to_owned()),
        (&format!("|{flag}{flag}"), format!("<{flag}>{flag}")),
        ("|", "<>".to_owned()),
        ("een\n|\ntwee", "een\n<>\ntwee".to_owned()),
        ("een  |\ntwee", "een<  >\ntwee".to_owned()),
        ("een\n|twee", "een\n<twee>".to_owned()),
        ("een|\ntwee", "<een>\ntwee".to_owned()),
    ];
    for (from, to) in cases {
        assert_eq!(clicked(from), to, "{from:?}");
    }
}

#[test]
fn every_position_of_a_mixed_text_gives_a_valid_answer() {
    let text = "Zo'n e\u{301}e\u{301}n-daags\r\n\r\n  \u{1f468}\u{200d}\u{1f469} (klaar)!\n";
    for at in 0..=text.len() {
        if !cluster::is_boundary(text, at) {
            continue;
        }
        let (next, prev) = (next_start(text, at), prev_start(text, at));
        assert!(cluster::is_boundary(text, next) && cluster::is_boundary(text, prev));
        assert!(next > at || at == text.len(), "{at}");
        assert!(prev < at || at == 0, "{at}");
        let word = around(text, at);
        assert!(word.start <= at && at <= word.end, "{at}");
        assert!(cluster::is_boundary(text, word.start) && cluster::is_boundary(text, word.end));
    }
}
