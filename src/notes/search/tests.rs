use super::*;
use crate::notes::model::{NoteId, Notes};

const T0: u64 = 1_800_000_000_000;

/// Notes with these texts, the first one the oldest. A text that starts
/// with `*` is pinned.
fn notes(texts: &[&str]) -> Notes {
    let mut notes = Notes::default();
    for (text, second) in texts.iter().zip(0..) {
        let now = T0 + second * 1_000;
        let (pinned, text) = match text.strip_prefix('*') {
            Some(text) => (true, text),
            None => (false, *text),
        };
        let id = notes.create_from_text(now, text).unwrap();
        notes.get_mut(id).unwrap().set_pinned(pinned, now);
    }
    notes
}

/// The titles a query shows, in order.
fn shown<'a>(notes: &'a Notes, query: &str) -> Vec<&'a str> {
    search(notes.ordered(), query)
        .iter()
        .map(|hit| hit.note.title())
        .collect()
}

/// What a query highlights in the one note it finds.
fn lit<'a>(notes: &'a Notes, query: &str) -> Vec<&'a str> {
    let hits = search(notes.ordered(), query);
    assert_eq!(hits.len(), 1, "{query:?}");
    let text = hits[0].note.text();
    hits[0]
        .ranges
        .iter()
        .map(|range| &text[range.clone()])
        .collect()
}

#[test]
fn nothing_typed_shows_every_note_as_the_list_has_them() {
    let notes = notes(&["oud", "*vast", "nieuw"]);
    assert_eq!(shown(&notes, ""), ["vast", "nieuw", "oud"]);
    assert_eq!(shown(&notes, "  \t "), ["vast", "nieuw", "oud"]);
    assert!(
        search(notes.ordered(), "")
            .iter()
            .all(|hit| hit.ranges.is_empty())
    );
    assert!(search(Notes::default().ordered(), "x").is_empty());
}

#[test]
fn words_are_found_in_any_order_whatever_their_capitals_and_accents() {
    let notes = notes(&[
        "Boodschappen\nmelk en brood",
        "Caf\u{e9} Het Hoekje, reserveren",
        "Re\u{301}sume\u{301} bijwerken",
        "IJsje halen",
    ]);
    assert_eq!(shown(&notes, "cafe"), ["Caf\u{e9} Het Hoekje, reserveren"]);
    assert_eq!(
        shown(&notes, "HOEKJE caf\u{e9}"),
        ["Caf\u{e9} Het Hoekje, reserveren"]
    );
    assert_eq!(shown(&notes, "resume"), ["Re\u{301}sume\u{301} bijwerken"]);
    assert_eq!(
        shown(&notes, "r\u{e9}sum\u{e9}"),
        ["Re\u{301}sume\u{301} bijwerken"]
    );
    assert_eq!(shown(&notes, "brood melk"), ["Boodschappen"]);
    assert_eq!(shown(&notes, "ijs"), ["IJsje halen"]);
    // Every word has to be there.
    assert!(shown(&notes, "melk kaas").is_empty());
    assert!(shown(&notes, "xyz").is_empty());
}

#[test]
fn pinned_notes_come_first_whatever_else_matches_better() {
    let notes = notes(&[
        "*Lijst\nvergeet de melk niet",
        "Melk kopen",
        "*Karnemelk",
        "melk",
    ]);
    assert_eq!(
        shown(&notes, "melk"),
        ["Karnemelk", "Lijst", "melk", "Melk kopen"]
    );
}

#[test]
fn a_title_comes_before_other_text_and_a_start_before_a_middle() {
    let notes = notes(&[
        "Recept\nmet melk",
        "Karnemelk",
        "Warme melk",
        "Melk kopen",
        "Dit\nmelk staat vooraan in de tweede regel",
    ]);
    assert_eq!(
        shown(&notes, "melk"),
        ["Melk kopen", "Warme melk", "Karnemelk", "Dit", "Recept"]
    );
}

#[test]
fn notes_that_match_equally_well_keep_the_order_of_the_list() {
    let mut notes = notes(&["melk een", "melk twee", "melk drie"]);
    assert_eq!(
        shown(&notes, "melk"),
        ["melk drie", "melk twee", "melk een"]
    );
    // Working on the oldest brings it to the top of the list, and so of
    // what is found.
    let oldest: NoteId = notes.ordered()[2].id();
    notes.get_mut(oldest).unwrap().type_text(T0 + 60_000, "!");
    assert_eq!(
        shown(&notes, "melk"),
        ["melk een!", "melk drie", "melk twee"]
    );
}

#[test]
fn what_was_found_is_marked_in_the_text_of_the_note() {
    let milk = notes(&["Boodschappen\n[ ] Melk halen\n[x] karnemelk"]);
    assert_eq!(lit(&milk, "melk"), ["Melk"]);
    assert_eq!(lit(&milk, "bood melk"), ["Bood", "Melk"]);
    let hit = &search(milk.ordered(), "halen")[0];
    assert_eq!(hit.ranges.len(), 1);
    assert_eq!(hit.ranges.first(), Some(&(22..27)));
    assert!(!hit.in_title);

    // In a title that is not the first thing in the text.
    let listed = notes(&["  [ ] Tandarts bellen\nvoor vrijdag"]);
    let hit = &search(listed.ordered(), "bellen tand")[0];
    assert!(hit.in_title);
    assert_eq!(hit.ranges, [6..10, 15..21]);
    assert!(hit.ranges.iter().all(|range| {
        let title = hit.note.title_range();
        title.start <= range.start && range.end <= title.end
    }));
    assert_eq!(lit(&listed, "bellen tand"), ["Tand", "bellen"]);
    assert_eq!(lit(&listed, "vrij"), ["vrij"]);
}

#[test]
fn a_mark_never_splits_a_letter_from_its_accent() {
    let loose = notes(&["Cre\u{300}me bru\u{302}le\u{301}e\nvoor za\u{301}terdag"]);
    assert_eq!(lit(&loose, "creme"), ["Cre\u{300}me"]);
    assert_eq!(lit(&loose, "brule"), ["bru\u{302}le\u{301}"]);
    assert_eq!(lit(&loose, "za"), ["za\u{301}"]);
    let sharp = notes(&["Stra\u{df}e 12"]);
    assert_eq!(lit(&sharp, "stras"), ["Stra\u{df}"]);
}

#[test]
fn touching_matches_are_marked_as_one() {
    let notes = notes(&["boodschappenlijst"]);
    assert_eq!(lit(&notes, "bood schappen"), ["boodschappen"]);
    assert_eq!(lit(&notes, "lijst bood"), ["bood", "lijst"]);
}

#[test]
fn a_very_long_note_is_found_by_how_it_starts() {
    // Two-byte letters, so that the end of the part that is searched
    // falls inside a character when the line before it has an odd length.
    let filler = "\u{e9}".repeat(SEARCH_WINDOW_BYTES);
    let long = notes(&[&format!("Lang\nx vooraan {filler} achteraan")]);
    assert_eq!(shown(&long, "vooraan"), ["Lang"]);
    assert!(shown(&long, "achteraan").is_empty());
    assert_eq!(shown(&long, "lang"), ["Lang"]);
    let even = notes(&[&format!("Lang\nvooraan {filler} achteraan")]);
    assert_eq!(shown(&even, "vooraan"), ["Lang"]);
    assert!(shown(&even, "achteraan").is_empty());
}

#[test]
fn the_trash_can_be_searched_the_same_way() {
    let mut notes = notes(&["melk kopen", "brood bakken"]);
    let milk = notes.ordered()[1].id();
    notes.delete(milk);
    assert_eq!(shown(&notes, "melk"), Vec::<&str>::new());
    let hits = search(notes.deleted(), "melk");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].note.id(), milk);
}

#[test]
fn what_was_found_does_not_show_in_debug_output() {
    let notes = notes(&["geheim wachtwoord"]);
    let shown = format!("{:?}", search(notes.ordered(), "geheim"));
    assert!(
        !shown.contains("geheim") && !shown.contains("wachtwoord"),
        "{shown}"
    );
    assert!(shown.contains("ranges: [0..6]"), "{shown}");
}
