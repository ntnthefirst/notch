//! What a crash, another program or a full disk can leave behind, and
//! that no note is lost or damaged by it.

use super::*;

const HEADER: &str = "notch-note 1\ncreated: 2027-01-15T08:00:00.000Z\n\n";
const GOOD: &str = "notch-note 1\ncreated: 2027-01-15T08:00:00.000Z\n\ngoede notitie";

fn skipped(file: &str, reason: Reason) -> Skipped {
    Skipped {
        file: file.to_owned(),
        reason,
    }
}

#[test]
fn a_write_that_was_cut_short_leaves_the_note_as_it_was() {
    let (dir, store) = setup("notes-crash-write");
    let mut notes = Notes::default();
    let id = notes.create_from_text(T0, "eerste versie").unwrap();
    store.save(&mut notes, id, T0).unwrap();
    // The app died while it wrote a newer version: half of it stands
    // beside the note, under the name a write in progress uses.
    let leftover = format!("{}.tmp-1a2b-0", live_name(T0));
    put(
        &dir,
        &leftover,
        format!("{HEADER}eerste versie en een hal").as_bytes(),
    );
    let before = snapshot(&dir);

    let mut loaded = store.load();
    assert_eq!(texts(&loaded.notes), ["eerste versie"]);
    assert_eq!(loaded.skipped, [skipped(&leftover, Reason::Unfinished)]);
    assert_eq!(loaded.unread(), 0);
    assert_eq!(loaded.warning(Lang::Nl), None);
    assert_eq!(snapshot(&dir), before);

    // The note can be worked on, and the leftover is never touched.
    let id = loaded.notes.ordered()[0].id();
    loaded.notes.get_mut(id).unwrap().type_text(T0 + 9, "!");
    assert_eq!(store.save_all(&mut loaded.notes, T0 + 9), Ok(1));
    assert!(content(&dir, &live_name(T0)).ends_with("\n\neerste versie!"));
    assert_eq!(bytes(&dir, &leftover), before[1].1);
    assert_eq!(store.delete(&mut loaded.notes, id, T0 + 10), Ok(true));
    assert_eq!(files(&dir, NOTES), [format!("{FIRST}.tmp-1a2b-0")]);
    assert_eq!(files(&dir, TRASH), [FIRST]);
}

#[test]
fn a_first_write_that_was_cut_short_takes_no_other_note_with_it() {
    let (dir, store) = setup("notes-crash-first");
    // The name was taken with an empty file, and the note never came.
    put(&dir, &live_name(T0), b"");
    let leftover = format!("{}.tmp-1a2b-0", live_name(T0));
    put(&dir, &leftover, b"notch-note 1\ncrea");
    let before = snapshot(&dir);

    let mut loaded = store.load();
    assert!(loaded.notes.is_empty());
    assert_eq!(
        loaded.skipped,
        [
            skipped(&live_name(T0), Reason::Damaged(Damage::Empty)),
            skipped(&leftover, Reason::Unfinished),
        ]
    );
    // Nothing that was ever a note is missing.
    assert_eq!(loaded.unread(), 0);

    // A new note made at that very moment gets the next name.
    let id = loaded.notes.create_from_text(T0, "nieuw").unwrap();
    assert_eq!(store.save(&mut loaded.notes, id, T0), Ok(()));
    assert_eq!(files(&dir, NOTES).len(), 3);
    assert!(content(&dir, &live_name(T0 + 1)).ends_with("\n\nnieuw"));
    assert_eq!(&snapshot(&dir)[..1], &before[..1]);
    assert_eq!(bytes(&dir, &leftover), before[1].1);
}

#[test]
fn a_move_that_was_cut_short_keeps_the_note_and_the_next_one_works() {
    let (dir, store) = setup("notes-crash-move");
    let mut notes = Notes::default();
    let id = notes.create_from_text(T0, "half verplaatst").unwrap();
    store.save(&mut notes, id, T0).unwrap();
    // The name in the trash was taken, and then the app died.
    put(&dir, &trash_name(T0), b"");

    let mut loaded = store.load();
    assert_eq!(texts(&loaded.notes), ["half verplaatst"]);
    assert!(loaded.notes.deleted().is_empty());
    assert_eq!(
        loaded.skipped,
        [skipped(&trash_name(T0), Reason::Damaged(Damage::Empty))]
    );

    let id = loaded.notes.ordered()[0].id();
    assert_eq!(store.delete(&mut loaded.notes, id, T0 + 1), Ok(true));
    assert!(files(&dir, NOTES).is_empty());
    assert_eq!(files(&dir, TRASH), [FIRST, SECOND]);
    assert!(bytes(&dir, &trash_name(T0)).is_empty());
    assert!(content(&dir, &trash_name(T0 + 1)).ends_with("\n\nhalf verplaatst"));
    assert_eq!(store.restore(&mut loaded.notes, id), Ok(true));
    assert_eq!(files(&dir, NOTES), [SECOND]);
    assert_eq!(texts(&store.load().notes), ["half verplaatst"]);
}

/// Puts these files in the data folder beside one good note, loads, and
/// checks that each was skipped for its reason and that none was touched.
fn load_among(label: &str, cases: &[(&str, &[u8], Reason)]) -> Loaded {
    let (dir, store) = setup(label);
    for (file, content, _) in cases {
        put(&dir, file, content);
    }
    put(&dir, "notes/8.txt", GOOD.as_bytes());
    // A folder is not looked into.
    put(&dir, "notes/map/10.txt", GOOD.as_bytes());
    let before = snapshot(&dir);

    let loaded = store.load();
    assert_eq!(texts(&loaded.notes), ["goede notitie"]);
    assert!(loaded.notes.deleted().is_empty());
    assert_eq!(loaded.skipped.len(), cases.len());
    for (file, _, reason) in cases {
        let expected = skipped(file, reason.clone());
        assert!(loaded.skipped.contains(&expected), "{file}");
    }
    assert_eq!(snapshot(&dir), before);
    assert_eq!(content(&dir, "notes/map/10.txt"), GOOD);
    loaded
}

#[test]
fn files_that_cannot_be_read_are_kept_and_skipped_with_the_reason() {
    let damaged = Reason::Damaged;
    let loaded = load_among(
        "notes-damaged",
        &[
            (
                "notes/1.txt",
                b"Gewoon een tekst",
                damaged(Damage::NoHeader),
            ),
            ("notes/2.txt", b"\xff\xfe\x00\x01", damaged(Damage::NotText)),
            (
                "notes/3.txt",
                b"notch-note 9\nwie weet",
                damaged(Damage::Newer(9)),
            ),
            (
                "notes/4.txt",
                b"notch-note 1\ncreated: gisteren\n\nx",
                damaged(Damage::BadLine(2)),
            ),
            (
                "notes/trash/6.txt",
                b"notch-note 1\n\nx",
                damaged(Damage::NoDate),
            ),
        ],
    );
    assert_eq!(loaded.unread(), 5);
    assert_eq!(
        loaded.warning(Lang::Nl).as_deref(),
        Some(
            "Notities die niet gelezen konden worden: 5. De bestanden staan nog in je notitiemap."
        )
    );
    assert_eq!(
        loaded.warning(Lang::En).as_deref(),
        Some("Notes that could not be read: 5. Their files are still in your notes folder.")
    );
}

#[test]
fn files_the_app_would_never_name_so_are_somebody_elses() {
    let good = GOOD.as_bytes();
    let loaded = load_among(
        "notes-other-files",
        &[
            ("notes/007.txt", good, Reason::NotANote),
            ("notes/+5.txt", good, Reason::NotANote),
            ("notes/-1.txt", good, Reason::NotANote),
            ("notes/18446744073709551616.txt", good, Reason::NotANote),
            ("notes/boodschappen.txt", good, Reason::NotANote),
            ("notes/9.md", good, Reason::NotANote),
            ("notes/trash/lees mij.txt", b"", Reason::NotANote),
            ("notes/9.txt.bak", good, Reason::Unfinished),
        ],
    );
    // None of them is a note that went missing.
    assert_eq!(loaded.unread(), 0);
    assert_eq!(loaded.warning(Lang::Nl), None);
}

#[test]
fn a_skipped_file_is_never_written_over_by_a_note() {
    let (dir, store) = setup("notes-damaged-kept");
    put(&dir, &live_name(T0), b"Dit was ooit iets anders");
    put(&dir, &trash_name(T0), b"en dit ook");
    let before = snapshot(&dir);

    let mut notes = store.load().notes;
    let id = notes.create_from_text(T0, "nieuw").unwrap();
    assert_eq!(store.save(&mut notes, id, T0), Ok(()));
    assert_eq!(files(&dir, NOTES), [FIRST, SECOND]);
    // Its number in the notes folder is free in the trash, so there it
    // does not even come near the other file.
    assert_eq!(store.delete(&mut notes, id, T0 + 1), Ok(true));
    assert_eq!(files(&dir, TRASH), [FIRST, SECOND]);
    assert_eq!(store.purge(&mut notes, id), Ok(true));
    assert_eq!(snapshot(&dir), before);
}

#[test]
fn a_reason_reads_as_a_short_sentence_without_what_the_file_holds() {
    let (dir, store) = setup("notes-reasons");
    put(&dir, "notes/1.txt", b"notch-note 1\ngeheim wachtwoord\n\nx");
    put(&dir, "notes/2.txt.tmp-1-1", b"geheim");
    put(&dir, "notes/geheim.txt", b"geheim");
    let loaded = store.load();
    let said: Vec<String> = loaded.skipped.iter().map(Skipped::to_string).collect();
    assert_eq!(
        said,
        [
            "notes/1.txt: line 2 of the file is not understood",
            "notes/2.txt.tmp-1-1: left behind by a write that was cut short",
            "notes/geheim.txt: not a note of this app",
        ]
    );
    assert!(!format!("{loaded:?}").contains("wachtwoord"));
}

#[test]
fn a_disk_that_refuses_gives_an_error_and_the_note_is_tried_again_later() {
    let (dir, store) = setup("notes-refused");
    // A file stands where the notes folder should be.
    put(&dir, NOTES, b"in de weg");
    let mut notes = Notes::default();
    let id = notes.create_from_text(T0, "geheim wachtwoord").unwrap();

    let error = store.save(&mut notes, id, T0 + 100).unwrap_err();
    for shown in [
        error.to_string(),
        format!("{error:?}"),
        format!("{notes:?}"),
    ] {
        assert!(!shown.contains("geheim"), "{shown}");
    }
    // The note is still to be written, a pause from now.
    let waiting = Unsaved {
        since_ms: T0 + 100,
        latest_ms: T0 + 100,
    };
    assert_eq!(notes.get(id).unwrap().unsaved(), Some(waiting));
    assert_eq!(RULE.next_ms(&notes, T0 + 100), Some(800));
    assert_eq!(store.save_due(&mut notes, RULE, T0 + 500), Ok(0));
    assert!(store.save_due(&mut notes, RULE, T0 + 900).is_err());
    assert_eq!(RULE.next_ms(&notes, T0 + 900), Some(800));

    // Deleting fails too, and then the note stays in the list.
    assert!(store.delete(&mut notes, id, T0 + 1_000).is_err());
    assert_eq!(texts(&notes), ["geheim wachtwoord"]);
    assert!(notes.deleted().is_empty());
    assert!(store.load().notes.is_empty());
    assert_eq!(bytes(&dir, NOTES), b"in de weg");

    // Once the way is free the next try gets through.
    fs::remove_file(place_of(&dir, NOTES)).unwrap();
    assert_eq!(store.save_due(&mut notes, RULE, T0 + 5_000), Ok(1));
    assert!(content(&dir, &live_name(T0)).ends_with("\n\ngeheim wachtwoord"));
    assert_eq!(notes.get(id).unwrap().unsaved(), None);
}
