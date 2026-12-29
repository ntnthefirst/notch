use super::*;
use crate::edit::{Editor, Motion};
use crate::strings::Lang;
use crate::theme::notes::{NOTE_MAX_BYTES, TITLE_MAX_BYTES};

mod checklists;

/// A moment on a made-up clock.
const T0: u64 = 1_800_000_000_000;

/// Notes with one note that holds `text`, as if it had been dropped in.
fn one(text: &str) -> (Notes, NoteId) {
    let mut notes = Notes::default();
    let id = notes.create_from_text(T0, text).unwrap();
    (notes, id)
}

fn note(notes: &mut Notes, id: NoteId) -> &mut Note {
    notes.get_mut(id).unwrap()
}

/// The text of a note with a `|` where its caret stands.
fn drawn(note: &Note) -> String {
    let (text, caret) = (note.text(), note.editor().caret());
    format!("{}|{}", &text[..caret], &text[caret..])
}

fn titles(notes: &Notes) -> Vec<&str> {
    notes.ordered().iter().map(|note| note.title()).collect()
}

#[test]
fn a_new_note_is_there_at_once_and_empty() {
    let mut notes = Notes::default();
    assert!(notes.is_empty());
    let id = notes.create(T0);
    assert_eq!(notes.len(), 1);
    let note = notes.get(id).unwrap();
    assert_eq!(note.text(), "");
    assert!(note.is_blank() && !note.is_pinned());
    assert_eq!((note.created_ms(), note.edited_ms()), (T0, T0));
    // Nothing to write until something is typed.
    assert_eq!(note.unsaved(), None);
    let other = notes.create(T0);
    assert_ne!(id, other);
    assert_eq!(notes.len(), 2);
}

#[test]
fn dropped_text_becomes_a_note() {
    let (notes, id) = one("\r\n\r\nBel de tandarts\r\nmorgen 14u30\r\n\n");
    let note = notes.get(id).unwrap();
    assert_eq!(note.text(), "Bel de tandarts\nmorgen 14u30");
    assert_eq!(note.title(), "Bel de tandarts");
    assert_eq!(note.editor().caret(), note.text().len());
    assert_eq!(
        note.unsaved(),
        Some(Unsaved {
            since_ms: T0,
            latest_ms: T0
        })
    );
    // The dropped text is where the note starts: undo does not empty it.
    assert!(!note.editor().can_undo());
}

#[test]
fn dropped_text_that_holds_nothing_makes_no_note() {
    let mut notes = Notes::default();
    for text in ["", "   ", "\r\n\n", " \t\r\n ", "\0\u{7}"] {
        assert_eq!(notes.create_from_text(T0, text), None, "{text:?}");
    }
    assert!(notes.is_empty());
    // And the next note still gets a number of its own.
    let first = notes.create(T0);
    let second = notes.create_from_text(T0, "iets").unwrap();
    assert_ne!(first, second);
}

#[test]
fn dropped_text_is_cut_at_the_size_of_a_note() {
    let mut notes = Notes::default();
    let text = "\u{e9}".repeat(NOTE_MAX_BYTES);
    let id = notes.create_from_text(T0, &text).unwrap();
    let note = notes.get(id).unwrap();
    assert_eq!(note.text().len(), NOTE_MAX_BYTES);
    assert!(note.text().chars().all(|c| c == '\u{e9}'));
}

#[test]
fn the_title_is_the_first_line_that_says_something() {
    let cases = [
        ("Boodschappen\nmelk", "Boodschappen"),
        ("\n\n  Boodschappen  \nmelk", "Boodschappen"),
        (
            "   \t\r\n\r\nE\u{301}e\u{301}n ding\r\nnog iets",
            "E\u{301}e\u{301}n ding",
        ),
        ("enige regel", "enige regel"),
        // A checklist box is not part of the title.
        ("[ ] melk\n[x] brood", "melk"),
        ("  [x]  kaas  ", "kaas"),
        // An item without text is not a title.
        ("[ ] \n[ ]\nwel iets", "wel iets"),
    ];
    for (text, title) in cases {
        let (notes, id) = one(text);
        let note = notes.get(id).unwrap();
        assert_eq!(note.title(), title, "{text:?}");
        assert_eq!(&note.text()[note.title_range()], title);
        assert_eq!(note.title_in(Lang::Nl), title);
    }
}

#[test]
fn a_note_without_text_is_untitled_in_both_languages() {
    let mut notes = Notes::default();
    let id = notes.create(T0);
    let note = note(&mut notes, id);
    assert_eq!(note.title(), "");
    assert_eq!(note.title_range(), 0..0);
    assert_eq!(note.title_in(Lang::Nl), "Zonder titel");
    assert_eq!(note.title_in(Lang::En), "Untitled");
    note.type_text(T0, " \n\n ");
    assert_eq!(note.title_in(Lang::Nl), "Zonder titel");
    note.type_text(T0, "x");
    assert_eq!(note.title_in(Lang::Nl), "x");
}

#[test]
fn a_first_line_without_end_gives_a_title_cut_between_characters() {
    let flag = "\u{1f1e7}\u{1f1ea}";
    let (notes, id) = one(&format!("a{}", flag.repeat(100)));
    let title = notes.get(id).unwrap().title();
    assert!(title.len() <= TITLE_MAX_BYTES);
    // One letter and whole flags of eight bytes each.
    assert_eq!(title.len(), 1 + 8 * ((TITLE_MAX_BYTES - 1) / 8));
    assert!(title.ends_with(flag));
}

#[test]
fn typing_marks_a_note_as_edited_and_not_written() {
    let mut notes = Notes::default();
    let id = notes.create(T0);
    let note = note(&mut notes, id);
    assert!(note.type_text(T0 + 10, "h"));
    assert!(note.type_text(T0 + 20, "oi"));
    assert_eq!(note.text(), "hoi");
    assert_eq!(note.edited_ms(), T0 + 20);
    assert_eq!(note.created_ms(), T0);
    assert_eq!(
        note.unsaved(),
        Some(Unsaved {
            since_ms: T0 + 10,
            latest_ms: T0 + 20
        })
    );
}

#[test]
fn moving_the_caret_is_not_an_edit() {
    let (mut notes, id) = one("een twee");
    let note = note(&mut notes, id);
    let unsaved = note.unsaved();
    note.edit(T0 + 50, |editor| editor.move_caret(Motion::WordLeft, true));
    note.edit(T0 + 60, Editor::select_all);
    let copied = note.edit(T0 + 70, |editor| editor.copy().map(str::to_owned));
    assert_eq!(copied.as_deref(), Some("een twee"));
    assert!(!note.type_text(T0 + 80, ""));
    assert_eq!(note.edited_ms(), T0);
    assert_eq!(note.unsaved(), unsaved);
    // Any change of the text is one, whichever way it comes.
    assert!(note.edit(T0 + 90, Editor::backspace));
    assert_eq!(note.edited_ms(), T0 + 90);
    assert!(note.edit(T0 + 95, Editor::undo));
    assert_eq!((note.text(), note.edited_ms()), ("een twee", T0 + 95));
    assert_eq!(
        note.unsaved(),
        Some(Unsaved {
            since_ms: T0,
            latest_ms: T0 + 95
        })
    );
}

#[test]
fn pinning_is_written_but_is_not_an_edit() {
    let (mut notes, id) = one("lijstje");
    let note = note(&mut notes, id);
    assert!(note.set_pinned(true, T0 + 5));
    assert!(note.is_pinned());
    assert_eq!(note.edited_ms(), T0);
    let unsaved = Some(Unsaved {
        since_ms: T0,
        latest_ms: T0 + 5,
    });
    assert_eq!(note.unsaved(), unsaved);
    // Pinning what is pinned changes nothing, so nothing is to be written.
    assert!(!note.set_pinned(true, T0 + 6));
    assert_eq!(note.unsaved(), unsaved);
    assert!(note.set_pinned(false, T0 + 7));
    assert!(!note.is_pinned());
    assert_eq!(note.edited_ms(), T0);
}

#[test]
fn the_list_has_pinned_notes_first_and_then_the_newest_edit() {
    let mut notes = Notes::default();
    let old = notes.create_from_text(T0, "oud").unwrap();
    let pinned = notes.create_from_text(T0 + 1, "vast").unwrap();
    notes.create_from_text(T0 + 2, "nieuw").unwrap();
    assert_eq!(titles(&notes), ["nieuw", "vast", "oud"]);

    note(&mut notes, pinned).set_pinned(true, T0 + 3);
    assert_eq!(titles(&notes), ["vast", "nieuw", "oud"]);
    // Working on an old note brings it up, but not past a pinned one.
    note(&mut notes, old).type_text(T0 + 4, "!");
    assert_eq!(titles(&notes), ["vast", "oud!", "nieuw"]);
    note(&mut notes, old).set_pinned(true, T0 + 5);
    assert_eq!(titles(&notes), ["oud!", "vast", "nieuw"]);
    // Made at the same moment: the one made last comes first.
    let mut twins = Notes::default();
    twins.create_from_text(T0, "een").unwrap();
    twins.create_from_text(T0, "twee").unwrap();
    assert_eq!(titles(&twins), ["twee", "een"]);
}

#[test]
fn a_deleted_note_waits_in_the_trash_and_comes_back_whole() {
    let mut notes = Notes::default();
    let keep = notes.create_from_text(T0, "blijft").unwrap();
    let id = notes
        .create_from_text(T0 + 1, "weg ermee\n[x] gedaan")
        .unwrap();
    note(&mut notes, id).set_pinned(true, T0 + 2);

    assert!(notes.delete(id));
    assert_eq!(titles(&notes), ["blijft"]);
    assert!(notes.get(id).is_none() && notes.get_mut(id).is_none());
    let deleted = notes.get_deleted(id).unwrap();
    assert_eq!(deleted.text(), "weg ermee\n[x] gedaan");
    assert_eq!(notes.deleted().len(), 1);
    // Deleting twice, or something else, does nothing.
    assert!(!notes.delete(id));
    assert!(!notes.restore(keep));

    assert!(notes.restore(id));
    assert!(notes.deleted().is_empty());
    let back = notes.get(id).unwrap();
    assert_eq!(back.text(), "weg ermee\n[x] gedaan");
    assert!(back.is_pinned());
    assert_eq!((back.created_ms(), back.edited_ms()), (T0 + 1, T0 + 1));
    assert_eq!(titles(&notes), ["weg ermee", "blijft"]);
    assert!(!notes.restore(id));
}

#[test]
fn the_trash_lists_what_was_deleted_last_first() {
    let mut notes = Notes::default();
    let ids: Vec<NoteId> = ["een", "twee", "drie"]
        .iter()
        .map(|text| notes.create_from_text(T0, text).unwrap())
        .collect();
    for id in [ids[1], ids[0], ids[2]] {
        notes.delete(id);
    }
    let trash: Vec<&str> = notes.deleted().iter().map(Note::title).collect();
    assert_eq!(trash, ["drie", "een", "twee"]);
}

#[test]
fn only_purge_removes_a_note_for_good_and_only_from_the_trash() {
    let (mut notes, id) = one("belangrijk");
    // Not deleted: purge leaves it alone.
    assert!(!notes.purge(id));
    assert_eq!(notes.len(), 1);
    notes.delete(id);
    assert!(notes.purge(id));
    assert!(notes.deleted().is_empty() && notes.is_empty());
    assert!(!notes.purge(id));
    assert!(!notes.restore(id));
}

#[test]
fn an_empty_note_that_was_never_written_just_goes() {
    let mut notes = Notes::default();
    let id = notes.create(T0);
    assert!(notes.delete(id));
    assert!(notes.is_empty() && notes.deleted().is_empty());
    assert!(!notes.restore(id));

    // White space is nothing too.
    let id = notes.create(T0);
    note(&mut notes, id).type_text(T0, " \n\t ");
    assert!(notes.delete(id));
    assert!(notes.deleted().is_empty());
}

#[test]
fn debug_output_never_shows_what_a_note_says() {
    let (mut notes, id) = one("geheim wachtwoord\n[ ] hunter2");
    notes.create_from_text(T0, "nog een geheim").unwrap();
    notes.delete(id);
    let shown = format!("{notes:?}");
    for secret in ["geheim", "wachtwoord", "hunter2"] {
        assert!(!shown.contains(secret), "{shown}");
    }
    assert!(shown.contains("bytes: 29"), "{shown}");
}
