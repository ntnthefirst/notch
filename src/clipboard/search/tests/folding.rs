//! Searches that lean on folding: accents, ligatures and other scripts.

use super::*;

#[test]
fn diacritics_do_not_count_either_way() {
    let items = items(&[
        "Caf\u{e9} au lait",
        "cafe noir",
        "Cr\u{e8}me br\u{fb}l\u{e9}e",
    ]);
    assert_eq!(shown(&items, "cafe"), ["Caf\u{e9} au lait", "cafe noir"]);
    assert_eq!(
        shown(&items, "caf\u{e9}"),
        ["Caf\u{e9} au lait", "cafe noir"]
    );
    assert_eq!(
        shown(&items, "creme brulee"),
        ["Cr\u{e8}me br\u{fb}l\u{e9}e"]
    );
    assert_eq!(marked("Caf\u{e9} au lait", "cafe"), ["Caf\u{e9}"]);
    assert_eq!(
        marked("\u{c5}ngstr\u{f6}m", "angstrom"),
        ["\u{c5}ngstr\u{f6}m"]
    );
}

#[test]
fn a_letter_and_its_loose_accent_are_found_and_marked_as_one() {
    let loose = "cafe\u{301} noir";
    assert_eq!(marked(loose, "cafe"), ["cafe\u{301}"]);
    assert_eq!(marked(loose, "caf\u{e9}"), ["cafe\u{301}"]);
    assert_eq!(marked(loose, "e n"), ["e\u{301}", "n"]);
    assert_eq!(marked("a\u{301}\u{308}b", "a"), ["a\u{301}\u{308}"]);
    assert_eq!(marked("caf\u{e9}", "cafe\u{301}"), ["caf\u{e9}"]);
}

#[test]
fn letters_that_are_typed_as_two_are_found_and_marked_whole() {
    assert_eq!(marked("Stra\u{df}e", "strasse"), ["Stra\u{df}e"]);
    assert_eq!(marked("Stra\u{df}e", "stras"), ["Stra\u{df}"]);
    assert_eq!(marked("Stra\u{df}e", "se"), ["\u{df}e"]);
    assert_eq!(marked("strasse", "stra\u{df}e"), ["strasse"]);
    assert_eq!(marked("\u{152}uvre", "oeuvre"), ["\u{152}uvre"]);
    assert_eq!(marked("\u{133}sje", "ijs"), ["\u{133}s"]);
    assert_eq!(
        marked("Sm\u{f8}rrebr\u{f8}d", "smorrebrod"),
        ["Sm\u{f8}rrebr\u{f8}d"]
    );
    assert_eq!(
        marked("\u{141}\u{f3}d\u{17a}", "lodz"),
        ["\u{141}\u{f3}d\u{17a}"]
    );
}

#[test]
fn other_scripts_are_found_whatever_their_case() {
    let russian = "\u{41f}\u{420}\u{418}\u{412}\u{415}\u{422} \u{43c}\u{438}\u{440}";
    assert_eq!(
        marked(russian, "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}").len(),
        1
    );
    assert_eq!(
        marked(
            "\u{39a}\u{391}\u{39b}\u{397}\u{39c}\u{395}\u{3a1}\u{391}",
            "\u{3ba}\u{3b1}\u{3bb}"
        )
        .len(),
        1
    );
    assert_eq!(marked("\u{130}stanbul", "istanbul"), ["\u{130}stanbul"]);
    assert_eq!(marked("\u{65e5}\u{672c}\u{8a9e}", "\u{672c}"), ["\u{672c}"]);
    assert_eq!(
        marked("feest \u{1f389} vanavond", "\u{1f389}"),
        ["\u{1f389}"]
    );
    assert_eq!(
        marked("feest \u{1f389} vanavond", "\u{1f600}"),
        Vec::<String>::new()
    );
}

#[test]
fn marks_always_fall_between_characters() {
    let texts = [
        "Stra\u{df}e \u{130}stanbul \u{133}sje \u{152}uvre e\u{301}\u{301} \u{1f389}\u{1f3fd}",
        "\u{301}\u{301}a\u{300}",
        "\u{fb01}ets \u{1e9e} \u{df}\u{df}\u{df}",
        "a\u{200d}b\u{fe0f}c",
    ];
    let queries = [
        "s",
        "ss",
        "sss",
        "i",
        "j",
        "oe",
        "e",
        "a",
        "ets",
        "b",
        "c",
        "\u{1f389}",
    ];
    for text in texts {
        let items = items(&[text]);
        for query in queries {
            for hit in search(&items, &typed(query)).hits() {
                for range in &hit.ranges {
                    assert!(
                        text.get(range.clone()).is_some(),
                        "{text:?} {query:?} {range:?}"
                    );
                    assert!(!range.is_empty(), "{text:?} {query:?}");
                }
            }
        }
    }
}
