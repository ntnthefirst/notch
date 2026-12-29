use std::fs;
use std::path::PathBuf;

use super::*;
use crate::edit::Editor;
use crate::storage::testing::TestDir;
use crate::strings::Lang;

mod crash;
mod trash;

/// A moment on a made-up clock: 2027-01-15, eight o'clock.
const T0: u64 = 1_800_000_000_000;
/// The file of a note made at that moment, and of the next one.
const FIRST: &str = "1800000000000.txt";
const SECOND: &str = "1800000000001.txt";

const RULE: Autosave = Autosave {
    quiet_ms: 800,
    max_wait_ms: 5_000,
};

fn setup(label: &str) -> (TestDir, NoteStore) {
    let dir = TestDir::new(label);
    let store = NoteStore::new(dir.data_dir());
    (dir, store)
}

/// The names of the files in a folder of the data folder.
fn files(dir: &TestDir, folder: &str) -> Vec<String> {
    dir.data_dir().list(folder).unwrap()
}

/// Where a file of the data folder is, also one with a name the app
/// itself would never use.
fn place_of(dir: &TestDir, name: &str) -> PathBuf {
    dir.data_dir().root().join(name)
}

fn bytes(dir: &TestDir, name: &str) -> Vec<u8> {
    fs::read(place_of(dir, name)).unwrap()
}

fn content(dir: &TestDir, name: &str) -> String {
    String::from_utf8(bytes(dir, name)).unwrap()
}

/// Puts a file in the data folder behind the store's back.
fn put(dir: &TestDir, name: &str, content: &[u8]) {
    let path = place_of(dir, name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// Everything in the notes folder and the trash, to see that nothing was
/// touched.
fn snapshot(dir: &TestDir) -> Vec<(String, Vec<u8>)> {
    let mut all = Vec::new();
    for folder in [NOTES, TRASH] {
        for name in files(dir, folder) {
            let file = format!("{folder}/{name}");
            let content = bytes(dir, &file);
            all.push((file, content));
        }
    }
    all
}

/// A note with exactly this text, made and last changed at `now_ms`.
fn exact(notes: &mut Notes, now_ms: u64, text: &str) -> NoteId {
    let id = notes.create(now_ms);
    notes
        .get_mut(id)
        .unwrap()
        .edit(now_ms, |editor| editor.set_text(text));
    id
}

fn facts(note: &Note) -> (String, bool, u64, u64) {
    (
        note.text().to_owned(),
        note.is_pinned(),
        note.created_ms(),
        note.edited_ms(),
    )
}

fn all_facts(notes: &Notes) -> Vec<(String, bool, u64, u64)> {
    notes.ordered().into_iter().map(facts).collect()
}

fn texts(notes: &Notes) -> Vec<&str> {
    notes.ordered().into_iter().map(Note::text).collect()
}

#[test]
fn loading_where_nothing_was_ever_written_gives_no_notes_and_makes_no_folder() {
    let (dir, store) = setup("notes-nothing");
    let loaded = store.load();
    assert!(loaded.notes.is_empty() && loaded.notes.deleted().is_empty());
    assert!(loaded.skipped.is_empty());
    assert_eq!(loaded.warning(Lang::Nl), None);
    assert!(dir.file_names().is_empty());
}

#[test]
fn a_note_becomes_one_plain_text_file() {
    let (dir, store) = setup("notes-plain");
    let mut notes = Notes::default();
    let id = notes
        .create_from_text(T0, "Boodschappen\n[ ] melk")
        .unwrap();
    assert_eq!(store.save(&mut notes, id, T0), Ok(()));

    assert_eq!(TestDir::names_in(dir.data_dir().root()), ["notes"]);
    assert_eq!(files(&dir, NOTES), [FIRST]);
    assert_eq!(
        content(&dir, &live_name(T0)),
        "notch-note 1\n\
         created: 2027-01-15T08:00:00.000Z\n\
         edited: 2027-01-15T08:00:00.000Z\n\
         pinned: no\n\
         \n\
         Boodschappen\n[ ] melk"
    );
    assert_eq!(notes.get(id).unwrap().unsaved(), None);
}

#[test]
fn an_empty_note_gets_no_file_until_it_holds_something() {
    let (dir, store) = setup("notes-empty");
    let mut notes = Notes::default();
    let id = notes.create(T0);
    assert_eq!(store.save_all(&mut notes, T0), Ok(0));
    // Typed and taken back: still nothing worth a file.
    notes.get_mut(id).unwrap().type_text(T0 + 1, "x");
    notes.get_mut(id).unwrap().edit(T0 + 2, Editor::backspace);
    assert_eq!(store.save_all(&mut notes, T0 + 3), Ok(0));
    assert_eq!(notes.get(id).unwrap().unsaved(), None);
    assert!(dir.file_names().is_empty());

    notes.get_mut(id).unwrap().type_text(T0 + 4, "hoi");
    assert_eq!(store.save_all(&mut notes, T0 + 5), Ok(1));
    assert_eq!(files(&dir, NOTES), [FIRST]);
    // Once it has a file, an emptied note is written like any other.
    notes.get_mut(id).unwrap().edit(T0 + 6, |editor| {
        editor.select_all();
        editor.backspace()
    });
    assert_eq!(store.save_all(&mut notes, T0 + 7), Ok(1));
    assert!(content(&dir, &live_name(T0)).ends_with("pinned: no\n\n"));
}

#[test]
fn notes_read_back_exactly_as_they_were() {
    let (dir, store) = setup("notes-round-trip");
    let mut notes = Notes::default();
    let texts = [
        "Boodschappen\n[ ] melk\n[x] brood",
        "Cre\u{300}me bru\u{302}le\u{301}e \u{1f1e7}\u{1f1ea} caf\u{e9}",
        "regels\r\nmet Windows-eindes\r\n\r\n",
        "  \n\nbegint leeg en eindigt leeg\n\n",
        "created: nee\npinned: yes\n\nnotch-note 1",
    ];
    for (text, second) in texts.into_iter().zip(1..) {
        let id = exact(&mut notes, T0 + second * 1_000, text);
        let note = notes.get_mut(id).unwrap();
        note.edit(T0 + second * 1_000 + 500, |editor| editor.insert("!"));
        note.set_pinned(second % 2 == 0, T0 + 9_000);
    }
    assert_eq!(store.save_all(&mut notes, T0 + 10_000), Ok(5));
    assert_eq!(files(&dir, NOTES).len(), 5);

    let mut loaded = store.load();
    assert!(loaded.skipped.is_empty());
    assert_eq!(all_facts(&loaded.notes), all_facts(&notes));
    assert_eq!(loaded.notes.len(), 5);
    assert!(loaded.notes.iter().all(|note| note.unsaved().is_none()));
    assert!(loaded.notes.deleted().is_empty());

    // A note that was read is written back to the file it came from.
    let id = loaded.notes.ordered()[0].id();
    loaded
        .notes
        .get_mut(id)
        .unwrap()
        .type_text(T0 + 20_000, "?");
    assert_eq!(store.save_all(&mut loaded.notes, T0 + 20_001), Ok(1));
    assert_eq!(files(&dir, NOTES).len(), 5);
    assert_eq!(all_facts(&store.load().notes), all_facts(&loaded.notes));
}

#[test]
fn saving_again_replaces_the_file_and_leaves_nothing_beside_it() {
    let (dir, store) = setup("notes-again");
    let mut notes = Notes::default();
    let id = notes.create_from_text(T0, "een").unwrap();
    store.save(&mut notes, id, T0).unwrap();
    for (now, word) in [(T0 + 1_000, " twee"), (T0 + 2_000, " drie")] {
        notes.get_mut(id).unwrap().type_text(now, word);
        store.save(&mut notes, id, now).unwrap();
    }
    assert_eq!(files(&dir, NOTES), [FIRST]);
    let file = content(&dir, &live_name(T0));
    assert!(file.ends_with("\n\neen twee drie"));
    assert!(file.contains("created: 2027-01-15T08:00:00.000Z\n"));
    assert!(file.contains("edited: 2027-01-15T08:00:02.000Z\n"));
    // Nothing to write: the file is not touched again.
    assert_eq!(store.save_all(&mut notes, T0 + 3_000), Ok(0));
}

#[test]
fn notes_made_in_the_same_millisecond_get_files_of_their_own() {
    let (dir, store) = setup("notes-same-moment");
    let mut notes = Notes::default();
    for text in ["een", "twee", "drie"] {
        notes.create_from_text(T0, text).unwrap();
    }
    assert_eq!(store.save_all(&mut notes, T0), Ok(3));
    assert_eq!(files(&dir, NOTES), [FIRST, SECOND, "1800000000002.txt"]);
    assert_eq!(texts(&store.load().notes), texts(&notes));
}

#[test]
fn autosave_writes_only_what_has_waited_long_enough() {
    let (dir, store) = setup("notes-autosave");
    let mut notes = Notes::default();
    notes.create_from_text(T0, "een").unwrap();
    assert_eq!(store.save_due(&mut notes, RULE, T0 + 799), Ok(0));
    assert!(files(&dir, NOTES).is_empty());

    notes.create_from_text(T0 + 500, "twee").unwrap();
    assert_eq!(store.save_due(&mut notes, RULE, T0 + 800), Ok(1));
    assert_eq!(files(&dir, NOTES), [FIRST]);
    assert_eq!(RULE.next_ms(&notes, T0 + 800), Some(500));
    assert_eq!(store.save_due(&mut notes, RULE, T0 + 1_300), Ok(1));
    assert_eq!(files(&dir, NOTES).len(), 2);
    // Everything is on disk: no timer, and nothing more to write.
    assert_eq!(RULE.next_ms(&notes, T0 + 1_300), None);
    assert_eq!(store.save_due(&mut notes, RULE, T0 + 99_000), Ok(0));
}

#[test]
fn typing_without_a_pause_reaches_the_disk_within_the_longest_wait() {
    let (dir, store) = setup("notes-typing");
    let mut notes = Notes::default();
    let id = notes.create(T0);
    let mut first_write = None;
    for now in (T0..T0 + 8_000).step_by(100) {
        notes.get_mut(id).unwrap().type_text(now, "a");
        if store.save_due(&mut notes, RULE, now) == Ok(1) && first_write.is_none() {
            first_write = Some(now - T0);
        }
    }
    assert_eq!(first_write, Some(5_000));
    // 51 letters had been typed by then.
    assert!(content(&dir, &live_name(T0)).len() > 51);
}
