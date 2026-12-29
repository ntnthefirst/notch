use super::*;
use crate::clipboard::item::{Capture, Content, Image, ItemId, PixelHandle};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

mod folding;

/// Time one keystroke may take over a few thousand items. Tests run in a
/// debug build, at low priority, next to other work: there a search takes
/// some 10 to 25 ms, and a release build a small part of that. The margin
/// is wide so that only a search that got slow by design trips it.
const KEYSTROKE_BUDGET: Duration = Duration::from_millis(250);

fn item(id: u64, content: Content) -> Item {
    let capture = Capture {
        content,
        copied_at: SystemTime::UNIX_EPOCH,
        source_app: None,
    };
    Item::new(ItemId(id), capture)
}

fn items(texts: &[&str]) -> Vec<Item> {
    (0..)
        .zip(texts)
        .map(|(id, text)| item(id, Content::text(*text)))
        .collect()
}

fn typed(text: &str) -> Query<'_> {
    Query {
        text,
        kinds: KindSet::ALL,
    }
}

/// The texts a query shows, in order.
fn shown<'a>(items: &'a [Item], text: &str) -> Vec<&'a str> {
    search(items, &typed(text))
        .hits()
        .iter()
        .filter_map(|hit| hit.item.text())
        .collect()
}

/// The highlighted parts of the one item a query finds.
fn marked(text: &str, query: &str) -> Vec<String> {
    let items = items(&[text]);
    let results = search(&items, &typed(query));
    let Some(hit) = results.hits().first() else {
        return Vec::new();
    };
    hit.ranges
        .iter()
        .map(|range| text[range.clone()].to_owned())
        .collect()
}

#[test]
fn an_empty_query_shows_everything_in_order() {
    let items = items(&["drie", "twee", "een"]);
    for query in ["", "   ", "\t\u{a0}", "\u{301}"] {
        let results = search(&items, &typed(query));
        assert_eq!(results.len(), 3, "{query:?}");
        assert!(results.hits().iter().all(|hit| hit.ranges.is_empty()));
    }
    assert_eq!(shown(&items, ""), ["drie", "twee", "een"]);
}

#[test]
fn case_does_not_count() {
    let items = items(&["Hello World", "HELLO", "goodbye"]);
    assert_eq!(shown(&items, "hello"), ["Hello World", "HELLO"]);
    assert_eq!(shown(&items, "HeLLo"), ["Hello World", "HELLO"]);
    assert_eq!(marked("Hello World", "WORLD"), ["World"]);
}

#[test]
fn a_start_beats_a_word_start_beats_the_inside_of_a_word() {
    let items = items(&[
        "xhello",
        "say hello",
        "hello there",
        "othello",
        "  hello again",
    ]);
    assert_eq!(
        shown(&items, "hello"),
        [
            "hello there",
            "  hello again",
            "say hello",
            "xhello",
            "othello"
        ]
    );
}

#[test]
fn punctuation_starts_a_word() {
    let items = items(&["resize", "max_size", "font-size: 12px", "(size)", "size"]);
    assert_eq!(
        shown(&items, "size"),
        ["size", "max_size", "font-size: 12px", "(size)", "resize"]
    );
}

#[test]
fn the_best_place_of_a_word_is_the_one_that_counts_and_shows() {
    assert_eq!(marked("resize the size", "size"), ["size"]);
    let items = items(&["resize the size"]);
    let results = search(&items, &typed("size"));
    assert_eq!(results.hits()[0].ranges.first(), Some(&(11..15)));
}

#[test]
fn the_order_of_the_history_breaks_ties() {
    let items = items(&["appel nieuw", "banaan", "appel ouder", "appel oudst"]);
    assert_eq!(
        shown(&items, "appel"),
        ["appel nieuw", "appel ouder", "appel oudst"]
    );
}

#[test]
fn every_word_must_be_found_in_any_order() {
    let items = items(&["foo only", "bar and foo", "foo bar", "barfoo"]);
    assert_eq!(
        shown(&items, "foo bar"),
        ["bar and foo", "foo bar", "barfoo"]
    );
    assert_eq!(marked("bar and foo", "foo bar"), ["bar", "foo"]);
    assert_eq!(shown(&items, "foo bar baz"), Vec::<&str>::new());
}

#[test]
fn the_weakest_word_decides_the_rank() {
    let items = items(&["xfoo bar", "bar foo"]);
    assert_eq!(shown(&items, "bar foo"), ["bar foo", "xfoo bar"]);
}

#[test]
fn marks_that_overlap_or_touch_become_one() {
    assert_eq!(marked("abcdef", "ab abc"), ["abc"]);
    assert_eq!(marked("abcdef", "abc def"), ["abcdef"]);
    assert_eq!(marked("abcdef", "ab ef"), ["ab", "ef"]);
    assert_eq!(marked("aaa", "a a"), ["a"]);
}

#[test]
fn a_kind_filter_lets_only_its_kinds_through() {
    let items = items(&[
        "https://example.com",
        "#ff8800",
        "gewoon",
        "www.example.org",
    ]);
    let links = Query {
        text: "",
        kinds: KindSet::only(Kind::Link),
    };
    let found: Vec<_> = search(&items, &links)
        .hits()
        .iter()
        .filter_map(|hit| hit.item.text())
        .collect();
    assert_eq!(found, ["https://example.com", "www.example.org"]);

    let typed_links = Query {
        text: "org",
        kinds: KindSet::only(Kind::Link).with(Kind::Colour),
    };
    assert_eq!(
        search(&items, &typed_links).first().and_then(Item::text),
        Some("www.example.org")
    );
    let nothing = Query {
        text: "",
        kinds: KindSet::NONE,
    };
    assert!(search(&items, &nothing).is_empty());
}

#[test]
fn kind_sets_hold_what_was_put_in() {
    let set = KindSet::only(Kind::Image).with(Kind::Files);
    assert!(set.contains(Kind::Image) && set.contains(Kind::Files));
    assert!(!set.contains(Kind::Text));
    assert!(Kind::ALL.iter().all(|&kind| KindSet::ALL.contains(kind)));
    assert!(Kind::ALL.iter().all(|&kind| !KindSet::NONE.contains(kind)));
    let all = Kind::ALL
        .iter()
        .fold(KindSet::NONE, |set, &kind| set.with(kind));
    assert_eq!(all, KindSet::ALL);
    assert_eq!(KindSet::default(), KindSet::ALL);
}

#[test]
fn files_are_found_by_name_and_pictures_only_without_typing() {
    let files = Content::Files(vec![
        PathBuf::from(r"C:\Users\jan\verslag.pdf"),
        PathBuf::from(r"C:\Users\jan\Foto's\zomer.png"),
    ]);
    let picture = Content::Image(Image {
        width: 4,
        height: 4,
        pixels: PixelHandle(1),
        byte_len: 64,
    });
    let items = vec![item(1, picture), item(2, files)];
    assert_eq!(search(&items, &typed("")).len(), 2);

    let results = search(&items, &typed("zomer"));
    assert_eq!(results.first().map(Item::id), Some(ItemId(2)));
    let label = results.hits()[0].item.label();
    assert_eq!(&label[results.hits()[0].ranges[0].clone()], "zomer");
    // The folder a file sits in is not part of what the list shows.
    assert!(search(&items, &typed("jan")).is_empty());
    assert!(
        search(&items, &typed("a"))
            .first()
            .is_some_and(|item| item.id() == ItemId(2))
    );
}

#[test]
fn enter_takes_the_first_result_and_digits_take_one_to_nine() {
    let texts: Vec<String> = (1..=12).map(|n| format!("item {n}")).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let items = items(&texts);
    let all = search(&items, &typed(""));
    assert_eq!(all.first().and_then(Item::text), Some("item 1"));
    assert_eq!(all.slot(1).and_then(Item::text), Some("item 1"));
    assert_eq!(all.slot(9).and_then(Item::text), Some("item 9"));
    assert_eq!(all.slot(0), None);
    assert_eq!(all.slot(10), None);
    assert_eq!(all.slot(usize::MAX), None);

    // Digits count what is shown, not what the history holds.
    let some = search(&items, &typed("item 1"));
    assert_eq!(
        shown(&items, "item 1"),
        ["item 1", "item 10", "item 11", "item 12"]
    );
    assert_eq!(some.slot(2).and_then(Item::text), Some("item 10"));
    assert_eq!(some.slot(5), None);

    let none = search(&items, &typed("niets"));
    assert_eq!(none.first(), None);
    assert_eq!(none.slot(1), None);
}

#[test]
fn only_the_start_of_a_long_item_is_searched() {
    let long = format!("{}naald", "hooi ".repeat(SEARCH_WINDOW_BYTES));
    let wide = format!("{}naald", "\u{e9}".repeat(SEARCH_WINDOW_BYTES));
    let items = items(&[&long, &wide, "naald"]);
    assert_eq!(shown(&items, "naald"), ["naald"]);
    assert_eq!(shown(&items, "hooi").len(), 1);
    assert_eq!(shown(&items, "e").len(), 1);
}

#[test]
fn what_was_typed_stays_out_of_debug_output() {
    let shown = format!("{:?}", typed("geheim"));
    assert!(!shown.contains("geheim"), "{shown}");
}

#[test]
fn a_keystroke_over_a_few_thousand_items_is_fast() {
    let texts: Vec<String> = (0..3_000)
        .map(|n| {
            format!(
                "Regel {n}: de snelle bruine vos springt over de luie h\u{f3}nd, keer op keer #{n}"
            )
        })
        .collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let items = items(&texts);
    for (query, expected) in [
        ("v", 3_000),
        ("vos", 3_000),
        ("luie hond", 3_000),
        ("regel 29", 159),
        ("zzz", 0),
        ("", 3_000),
    ] {
        // The best of a few runs: a pause forced by other work on the
        // machine says nothing about the search.
        let mut best = Duration::MAX;
        for _ in 0..5 {
            let start = Instant::now();
            let found = search(&items, &typed(query)).len();
            best = best.min(start.elapsed());
            assert_eq!(found, expected, "{query:?}");
        }
        assert!(best < KEYSTROKE_BUDGET, "{query:?} took {best:?}");
    }
}

#[test]
fn a_needle_finds_the_typed_words_in_any_text() {
    let mut scratch = String::new();
    let name = "Visual Studio Code";
    let found = Needle::new("stu co").find(name, &mut scratch).unwrap();
    assert_eq!(found.rank, Rank::WordStart);
    assert_eq!(found.ranges, [7..10, 14..16]);
    let rank = |typed| {
        Needle::new(typed)
            .find(name, &mut String::new())
            .map(|found| found.rank)
    };
    assert_eq!(rank("VIS"), Some(Rank::Prefix));
    assert_eq!(rank("sual"), Some(Rank::Inside));
    assert_eq!(rank("code vis"), Some(Rank::WordStart));
    assert_eq!(rank("studio x"), None);
}

#[test]
fn an_empty_needle_fits_every_text() {
    let nothing = Found {
        rank: Rank::Prefix,
        ranges: Vec::new(),
    };
    for typed in ["", "   "] {
        let needle = Needle::new(typed);
        assert!(needle.is_empty());
        let found = needle.find("anything", &mut String::new());
        assert_eq!(found, Some(nothing.clone()));
    }
    assert!(!Needle::new("a").is_empty());
}

#[test]
fn a_needle_does_not_show_what_was_typed() {
    assert_eq!(format!("{:?}", Needle::new("secret")), "Needle(6 bytes)");
}
