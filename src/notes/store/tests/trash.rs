//! Deleted notes stay recoverable: the trash, restoring, and the one way
//! out of it.

use super::*;

#[test]
fn a_deleted_note_moves_to_the_trash_and_restoring_moves_it_back() {
    let (dir, store) = setup("notes-trash");
    let mut notes = Notes::default();
    let id = notes.create_from_text(T0, "bewaar mij").unwrap();
    notes.get_mut(id).unwrap().set_pinned(true, T0);
    store.save(&mut notes, id, T0).unwrap();
    let written = bytes(&dir, &live_name(T0));

    assert_eq!(store.delete(&mut notes, id, T0 + 1), Ok(true));
    assert!(files(&dir, NOTES).is_empty());
    assert_eq!(files(&dir, TRASH), [FIRST]);
    assert_eq!(bytes(&dir, &trash_name(T0)), written);
    assert!(notes.get(id).is_none());
    assert_eq!(notes.deleted().len(), 1);

    // After a restart it is still there to bring back.
    let loaded = store.load();
    assert!(loaded.notes.is_empty() && loaded.skipped.is_empty());
    assert_eq!(loaded.notes.deleted().len(), 1);
    assert_eq!(loaded.notes.deleted()[0].text(), "bewaar mij");
    assert!(loaded.notes.deleted()[0].is_pinned());

    assert_eq!(store.restore(&mut notes, id), Ok(true));
    assert_eq!(files(&dir, NOTES), [FIRST]);
    assert!(files(&dir, TRASH).is_empty());
    assert_eq!(bytes(&dir, &live_name(T0)), written);
    assert_eq!(
        facts(notes.get(id).unwrap()),
        facts(store.load().notes.ordered()[0])
    );
    assert!(notes.deleted().is_empty());
}

#[test]
fn a_restored_note_from_an_earlier_session_comes_back_whole() {
    let (dir, store) = setup("notes-restore-later");
    let mut notes = Notes::default();
    let id = notes
        .create_from_text(T0, "Lijst\n[x] gedaan\n[ ] te doen")
        .unwrap();
    let before = facts(notes.get(id).unwrap());
    store.delete(&mut notes, id, T0 + 5).unwrap();

    let mut later = store.load().notes;
    let deleted = later.deleted()[0].id();
    assert_eq!(store.restore(&mut later, deleted), Ok(true));
    assert_eq!(facts(later.get(deleted).unwrap()), before);
    assert_eq!(files(&dir, NOTES), [FIRST]);
    assert!(files(&dir, TRASH).is_empty());
}

#[test]
fn changes_that_were_not_written_yet_go_to_the_trash_with_the_note() {
    let (dir, store) = setup("notes-trash-unsaved");
    let mut notes = Notes::default();
    // Never written at all.
    let fresh = notes.create_from_text(T0, "net getypt").unwrap();
    assert_eq!(store.delete(&mut notes, fresh, T0 + 10), Ok(true));
    assert!(content(&dir, &trash_name(T0)).ends_with("\n\nnet getypt"));

    // Written, and then typed in.
    let older = notes.create_from_text(T0 + 1_000, "oud").unwrap();
    store.save(&mut notes, older, T0 + 1_000).unwrap();
    notes
        .get_mut(older)
        .unwrap()
        .type_text(T0 + 2_000, " en nieuw");
    assert_eq!(store.delete(&mut notes, older, T0 + 2_001), Ok(true));
    assert!(content(&dir, &trash_name(T0 + 1_000)).ends_with("\n\noud en nieuw"));
    assert!(files(&dir, NOTES).is_empty());
    assert_eq!(files(&dir, TRASH).len(), 2);
}

#[test]
fn a_move_never_replaces_a_note_that_is_already_there() {
    let (dir, store) = setup("notes-trash-full");
    let mut notes = Notes::default();
    // Two notes made in the same millisecond, deleted one after the
    // other: the second finds its number taken in the trash.
    let first = notes.create_from_text(T0, "eerste").unwrap();
    assert_eq!(store.delete(&mut notes, first, T0), Ok(true));
    let second = notes.create_from_text(T0, "tweede").unwrap();
    assert_eq!(store.delete(&mut notes, second, T0), Ok(true));
    assert_eq!(files(&dir, TRASH), [FIRST, SECOND]);
    assert!(content(&dir, &trash_name(T0)).ends_with("\n\neerste"));
    assert!(content(&dir, &trash_name(T0 + 1)).ends_with("\n\ntweede"));

    // And the same on the way back, with a third note in the way.
    let third = notes.create_from_text(T0, "derde").unwrap();
    store.save(&mut notes, third, T0).unwrap();
    assert_eq!(store.restore(&mut notes, first), Ok(true));
    assert_eq!(store.restore(&mut notes, second), Ok(true));
    assert!(files(&dir, TRASH).is_empty());
    assert_eq!(files(&dir, NOTES), [FIRST, SECOND, "1800000000002.txt"]);
    assert!(content(&dir, &live_name(T0)).ends_with("\n\nderde"));
    assert!(content(&dir, &live_name(T0 + 1)).ends_with("\n\neerste"));
    assert!(content(&dir, &live_name(T0 + 2)).ends_with("\n\ntweede"));

    let later = store.load().notes;
    let mut read = texts(&later);
    read.sort_unstable();
    assert_eq!(read, ["derde", "eerste", "tweede"]);
}

#[test]
fn only_purge_removes_a_note_and_only_one_from_the_trash() {
    let (dir, store) = setup("notes-purge");
    let mut notes = Notes::default();
    let keep = notes.create_from_text(T0, "blijft").unwrap();
    let gone = notes.create_from_text(T0 + 1, "weg").unwrap();
    store.save_all(&mut notes, T0 + 1).unwrap();

    // A note that was not deleted first cannot be purged.
    assert_eq!(store.purge(&mut notes, gone), Ok(false));
    assert_eq!(files(&dir, NOTES), [FIRST, SECOND]);

    assert_eq!(store.delete(&mut notes, gone, T0 + 2), Ok(true));
    assert_eq!(store.purge(&mut notes, keep), Ok(false));
    assert_eq!(store.purge(&mut notes, gone), Ok(true));
    assert!(files(&dir, TRASH).is_empty());
    assert_eq!(files(&dir, NOTES), [FIRST]);
    assert!(notes.deleted().is_empty());
    assert_eq!(texts(&notes), ["blijft"]);

    // Gone is gone, and asking again does nothing.
    assert_eq!(store.purge(&mut notes, gone), Ok(false));
    assert_eq!(store.restore(&mut notes, gone), Ok(false));
    assert_eq!(store.delete(&mut notes, gone, T0 + 3), Ok(false));
    assert_eq!(files(&dir, NOTES), [FIRST]);
}

#[test]
fn the_trash_is_never_emptied_by_itself() {
    let (dir, store) = setup("notes-trash-keeps");
    let mut notes = Notes::default();
    for number in 0..40 {
        let id = notes
            .create_from_text(T0 + number, &format!("notitie {number}"))
            .unwrap();
        store.delete(&mut notes, id, T0 + number).unwrap();
    }
    // Saving, loading and a year going by change nothing about it.
    let year = 365 * 24 * 60 * 60 * 1_000;
    store.save_all(&mut notes, T0 + year).unwrap();
    store.save_due(&mut notes, RULE, T0 + year).unwrap();
    let mut later = store.load().notes;
    store.save_all(&mut later, T0 + 2 * year).unwrap();
    assert_eq!(files(&dir, TRASH).len(), 40);
    assert_eq!(later.deleted().len(), 40);
    assert_eq!(notes.deleted().len(), 40);
    assert_eq!(notes.deleted()[0].text(), "notitie 39");
}

#[test]
fn an_empty_note_leaves_nothing_behind_and_an_emptied_one_is_kept() {
    let (dir, store) = setup("notes-trash-empty");
    let mut notes = Notes::default();
    let empty = notes.create(T0);
    assert_eq!(store.delete(&mut notes, empty, T0), Ok(true));
    assert!(dir.file_names().is_empty());
    assert!(notes.is_empty() && notes.deleted().is_empty());

    // This one held something on disk, so it is not for us to drop.
    let emptied = notes.create_from_text(T0, "x").unwrap();
    store.save(&mut notes, emptied, T0).unwrap();
    notes
        .get_mut(emptied)
        .unwrap()
        .edit(T0 + 1, Editor::backspace);
    assert_eq!(store.delete(&mut notes, emptied, T0 + 2), Ok(true));
    assert_eq!(files(&dir, TRASH), [FIRST]);
    assert_eq!(notes.deleted().len(), 1);
    assert_eq!(store.restore(&mut notes, emptied), Ok(true));
    assert_eq!(files(&dir, NOTES), [FIRST]);
}

#[test]
fn a_note_whose_file_went_missing_is_written_where_it_was_going() {
    let (dir, store) = setup("notes-file-gone");
    let mut notes = Notes::default();
    let id = notes.create_from_text(T0, "nog in het geheugen").unwrap();
    store.save(&mut notes, id, T0).unwrap();

    fs::remove_file(place_of(&dir, &live_name(T0))).unwrap();
    assert_eq!(store.delete(&mut notes, id, T0 + 1), Ok(true));
    assert!(content(&dir, &trash_name(T0)).ends_with("\n\nnog in het geheugen"));

    fs::remove_file(place_of(&dir, &trash_name(T0))).unwrap();
    assert_eq!(store.restore(&mut notes, id), Ok(true));
    assert!(content(&dir, &live_name(T0)).ends_with("\n\nnog in het geheugen"));
    assert!(files(&dir, TRASH).is_empty());
    assert_eq!(texts(&notes), ["nog in het geheugen"]);
}
