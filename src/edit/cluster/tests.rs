use super::*;

const THUMB: &str = "\u{1f44d}";
const SKIN: &str = "\u{1f3fd}";
const MAN: &str = "\u{1f468}";
const WOMAN: &str = "\u{1f469}";
const GIRL: &str = "\u{1f467}";
const HEART: &str = "\u{2764}\u{fe0f}";
const BE: &str = "\u{1f1e7}\u{1f1ea}";
const NL: &str = "\u{1f1f3}\u{1f1f1}";
const ZWJ: &str = "\u{200d}";

/// The characters of a text as a caret steps over them.
fn clusters(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let end = next(text, at);
        found.push(&text[at..end]);
        at = end;
    }
    found
}

#[test]
fn plain_text_is_one_character_per_letter() {
    assert_eq!(clusters("Hallo"), ["H", "a", "l", "l", "o"]);
    assert_eq!(clusters(""), Vec::<&str>::new());
    assert_eq!(clusters("a b"), ["a", " ", "b"]);
}

#[test]
fn dutch_letters_with_accents_stay_whole() {
    // Written as one code point each.
    assert_eq!(clusters("één"), ["é", "é", "n"]);
    assert_eq!(clusters("coöperatie").len(), 10);
    assert_eq!(clusters("reëel"), ["r", "e", "ë", "e", "l"]);
    // The same words with loose accents, as some programs paste them.
    assert_eq!(clusters("e\u{301}e\u{301}n"), ["e\u{301}", "e\u{301}", "n"]);
    assert_eq!(
        clusters("coo\u{308}peratie"),
        ["c", "o", "o\u{308}", "p", "e", "r", "a", "t", "i", "e"]
    );
    // The ij ligature is one letter; typed as two it is two.
    assert_eq!(clusters("\u{133}s"), ["\u{133}", "s"]);
    assert_eq!(clusters("ijs"), ["i", "j", "s"]);
    // An accented ij is written with an accent on each half.
    assert_eq!(
        clusters("bli\u{301}j\u{301}f"),
        ["b", "l", "i\u{301}", "j\u{301}", "f"]
    );
}

#[test]
fn english_text_with_loose_marks_stays_whole() {
    assert_eq!(
        clusters("nai\u{308}ve cafe\u{301}"),
        [
            "n", "a", "i\u{308}", "v", "e", " ", "c", "a", "f", "e\u{301}"
        ]
    );
    // Several marks on one letter.
    assert_eq!(clusters("a\u{301}\u{323}b"), ["a\u{301}\u{323}", "b"]);
    assert_eq!(clusters("it\u{2019}s"), ["i", "t", "\u{2019}", "s"]);
}

#[test]
fn a_windows_line_end_is_one_character() {
    assert_eq!(clusters("a\r\nb"), ["a", "\r\n", "b"]);
    assert_eq!(clusters("\r\n\r\n"), ["\r\n", "\r\n"]);
    assert_eq!(clusters("\r\r\n"), ["\r", "\r\n"]);
    assert_eq!(clusters("\n\r"), ["\n", "\r"]);
    assert_eq!(clusters("\n\n"), ["\n", "\n"]);
    assert!(!is_boundary("a\r\nb", 2));
}

#[test]
fn a_mark_after_a_line_break_or_tab_stands_alone() {
    assert_eq!(clusters("\n\u{301}"), ["\n", "\u{301}"]);
    assert_eq!(clusters("\t\u{301}a"), ["\t", "\u{301}", "a"]);
    assert_eq!(clusters("\u{200b}\u{301}"), ["\u{200b}", "\u{301}"]);
    // At the very start there is nothing to belong to.
    assert_eq!(clusters("\u{301}a"), ["\u{301}", "a"]);
}

#[test]
fn emoji_with_a_skin_tone_or_a_selector_is_one() {
    let waving = format!("{THUMB}{SKIN}");
    assert_eq!(clusters(&waving), [waving.as_str()]);
    assert_eq!(clusters(HEART), [HEART]);
    let both = format!("a{THUMB}{SKIN}{HEART}b");
    assert_eq!(clusters(&both), ["a", waving.as_str(), HEART, "b"]);
    assert_eq!(clusters(&format!("{THUMB}{THUMB}")), [THUMB, THUMB]);
}

#[test]
fn emoji_glued_by_joiners_are_one() {
    let family = format!("{MAN}{ZWJ}{WOMAN}{ZWJ}{GIRL}");
    assert_eq!(clusters(&family), [family.as_str()]);
    // With skin tones and selectors between pictograph and joiner.
    let couple = format!("{WOMAN}{SKIN}{ZWJ}{HEART}{ZWJ}{MAN}{SKIN}");
    assert_eq!(clusters(&couple), [couple.as_str()]);
    let rainbow_flag = "\u{1f3f3}\u{fe0f}\u{200d}\u{1f308}";
    assert_eq!(clusters(rainbow_flag), [rainbow_flag]);
    let two = format!("{family}{family}");
    assert_eq!(clusters(&two), [family.as_str(), family.as_str()]);
}

#[test]
fn a_joiner_only_glues_pictographs() {
    // The joiner belongs to the letter before it, the next letter is new.
    assert_eq!(clusters("a\u{200d}b"), ["a\u{200d}", "b"]);
    // A pictograph after a joiner that follows a letter starts anew.
    let text = format!("a{ZWJ}{MAN}");
    assert_eq!(clusters(&text), ["a\u{200d}", MAN]);
    // A joiner that ends the text is no reason to wait for more.
    let open = format!("{MAN}{ZWJ}");
    assert_eq!(clusters(&open), [open.as_str()]);
}

#[test]
fn flags_pair_up_from_the_left() {
    assert_eq!(clusters(BE), [BE]);
    assert_eq!(clusters(&format!("{BE}{NL}")), [BE, NL]);
    // Three halves: one flag and a loose half.
    let half = "\u{1f1f3}";
    assert_eq!(clusters(&format!("{BE}{half}")), [BE, half]);
    assert_eq!(clusters(&format!("{BE}{NL}{BE}")), [BE, NL, BE]);
    // A letter between two halves keeps them apart.
    assert_eq!(
        clusters("\u{1f1e7}a\u{1f1ea}"),
        ["\u{1f1e7}", "a", "\u{1f1ea}"]
    );
}

#[test]
fn keycaps_and_tag_flags_are_one() {
    let keycap = "1\u{fe0f}\u{20e3}";
    assert_eq!(clusters(&format!("{keycap}2")), [keycap, "2"]);
    let scotland = "\u{1f3f4}\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}";
    assert_eq!(clusters(&format!("{scotland}!")), [scotland, "!"]);
}

#[test]
fn other_scripts_keep_their_marks() {
    // Hindi "ki": a consonant with a vowel sign.
    assert_eq!(clusters("\u{915}\u{93f}"), ["\u{915}\u{93f}"]);
    // Arabic letter with a vowel sign, then another letter.
    assert_eq!(
        clusters("\u{628}\u{64e}\u{628}"),
        ["\u{628}\u{64e}", "\u{628}"]
    );
    // Hebrew letter with a point.
    assert_eq!(clusters("\u{5d1}\u{5b4}"), ["\u{5d1}\u{5b4}"]);
    // Thai consonant with a vowel above and a tone mark.
    assert_eq!(
        clusters("\u{e01}\u{e34}\u{e48}\u{e01}"),
        ["\u{e01}\u{e34}\u{e48}", "\u{e01}"]
    );
    // Japanese kana with a loose voicing mark.
    assert_eq!(clusters("\u{304b}\u{3099}"), ["\u{304b}\u{3099}"]);
}

#[test]
fn korean_letters_form_syllables() {
    // "han" as three loose letters, and as one code point.
    assert_eq!(
        clusters("\u{1112}\u{1161}\u{11ab}"),
        ["\u{1112}\u{1161}\u{11ab}"]
    );
    assert_eq!(clusters("\u{d55c}\u{ae00}"), ["\u{d55c}", "\u{ae00}"]);
    // An open syllable takes a loose tail; a closed one takes no vowel.
    assert_eq!(clusters("\u{ac00}\u{11a8}"), ["\u{ac00}\u{11a8}"]);
    assert_eq!(clusters("\u{ac01}\u{1161}"), ["\u{ac01}", "\u{1161}"]);
    // Two leads start one syllable; a tail does not start one.
    assert_eq!(
        clusters("\u{1100}\u{1100}\u{1161}"),
        ["\u{1100}\u{1100}\u{1161}"]
    );
    assert_eq!(clusters("\u{11a8}\u{1100}"), ["\u{11a8}", "\u{1100}"]);
}

#[test]
fn positions_inside_a_code_point_or_past_the_end_are_no_boundary() {
    let text = "é\u{1f600}";
    assert!(is_boundary(text, 0));
    assert!(!is_boundary(text, 1));
    assert!(is_boundary(text, 2));
    for inside in 3..6 {
        assert!(!is_boundary(text, inside), "{inside}");
    }
    assert!(is_boundary(text, 6));
    assert!(!is_boundary(text, 7));
    assert!(is_boundary("", 0));
    assert!(!is_boundary("", 1));
}

#[test]
fn stepping_stops_at_both_ends() {
    assert_eq!(next("", 0), 0);
    assert_eq!(prev("", 0), 0);
    assert_eq!(next("ab", 2), 2);
    assert_eq!(next("ab", 99), 2);
    assert_eq!(prev("ab", 99), 1);
    assert_eq!(prev("ab", 0), 0);
    let family = format!("{MAN}{ZWJ}{WOMAN}");
    assert_eq!(next(&family, 0), family.len());
    assert_eq!(prev(&family, family.len()), 0);
    // From inside a character, a step lands on its edge.
    assert_eq!(next(&family, 5), family.len());
    assert_eq!(prev(&family, 5), 0);
}

#[test]
fn floor_and_ceil_snap_to_the_edges_of_a_character() {
    let text = format!("a{BE}b");
    let end_of_flag = 1 + BE.len();
    for inside in 2..end_of_flag {
        assert_eq!(floor(&text, inside), 1, "{inside}");
        assert_eq!(ceil(&text, inside), end_of_flag, "{inside}");
    }
    for edge in [0, 1, end_of_flag, text.len()] {
        assert_eq!(floor(&text, edge), edge);
        assert_eq!(ceil(&text, edge), edge);
    }
    assert_eq!(floor(&text, 999), text.len());
    assert_eq!(ceil(&text, 999), text.len());
}

/// Texts that mix everything above, for the checks that must hold for any
/// text at all.
fn nasty_texts() -> Vec<String> {
    vec![
        String::new(),
        "Dit is een gewone zin.\r\nEn nog een.\n".to_owned(),
        format!("e\u{301}{MAN}{ZWJ}{WOMAN}{SKIN}{ZWJ}{GIRL}\r\n{BE}{NL}\u{1f1f3}"),
        format!("{ZWJ}{ZWJ}\u{301}\u{fe0f}{SKIN}{ZWJ}{MAN}"),
        "\r\r\n\n\r\u{301}\t\u{200b}".to_owned(),
        "\u{1112}\u{1161}\u{11ab}\u{915}\u{93f}1\u{fe0f}\u{20e3}".to_owned(),
        "\u{1f1e7}".repeat(7),
    ]
}

#[test]
fn every_text_splits_into_characters_without_loss() {
    for text in nasty_texts() {
        assert_eq!(clusters(&text).concat(), text);
    }
}

#[test]
fn the_rules_agree_with_each_other_at_every_position() {
    for text in nasty_texts() {
        for at in 0..=text.len() + 1 {
            let (down, up) = (floor(&text, at), ceil(&text, at));
            assert!(is_boundary(&text, down) && is_boundary(&text, up));
            assert!(down <= at.min(text.len()) && at.min(text.len()) <= up);
            assert_eq!(down == up, is_boundary(&text, at) || at > text.len());
            if at < text.len() {
                assert!(next(&text, at) > at);
                assert!(is_boundary(&text, next(&text, at)));
            }
            if at > 0 {
                assert!(prev(&text, at) < at);
                assert!(is_boundary(&text, prev(&text, at)));
            }
        }
    }
}

#[test]
fn walking_back_visits_the_same_places_as_walking_forward() {
    for text in nasty_texts() {
        let mut forward = vec![0];
        while forward.last().is_some_and(|at| *at < text.len()) {
            forward.push(next(&text, forward[forward.len() - 1]));
        }
        let mut backward = vec![text.len()];
        while backward.last().is_some_and(|at| *at > 0) {
            backward.push(prev(&text, backward[backward.len() - 1]));
        }
        backward.reverse();
        assert_eq!(forward, backward);
    }
}
