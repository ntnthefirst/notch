//! Nothing is lost without a word: a thread that never started or ended
//! halfway, and notes that cannot be written.

use super::*;

/// A thread that starts and works only while the test says so.
#[derive(Default)]
struct Switch {
    broken: AtomicBool,
}

impl Life for Switch {
    fn may_start(&self) -> bool {
        !self.broken.load(Ordering::SeqCst)
    }

    fn goes_on(&self) -> bool {
        !self.broken.load(Ordering::SeqCst)
    }
}

impl Switch {
    fn set(&self, broken: bool) {
        self.broken.store(broken, Ordering::SeqCst);
    }
}

fn not_saved() -> Option<String> {
    Some(Text::NotesNotSaved.get(Lang::Nl).to_owned())
}

/// The page shown on a thread that `switch` rules.
fn rig(dir: &TestDir, switch: &Arc<Switch>) -> Rig {
    let mut rig = Rig::living(dir, Arc::clone(switch) as Arc<dyn Life>);
    rig.app.set_wants(Wants::NONE.with(Want::Notes), NOW);
    rig.until(|app| app.model().is_some());
    rig
}

/// Tries again long after the last failure.
fn retry(rig: &mut Rig, times: u64) {
    rig.app.tick(LATER + times * 600_000);
    rig.until(|app| app.writing.is_empty());
}

/// How many notes there are, and how many deleted ones.
fn count(rig: &Rig) -> (usize, usize) {
    let notes = rig.app.model().unwrap().notes;
    (notes.len(), notes.deleted().len())
}

#[test]
fn a_thread_that_never_started_is_told_and_started_at_the_next_try() {
    let dir = TestDir::new("notes-lost");
    let switch = Arc::new(Switch::default());
    switch.set(true);
    let mut rig = rig(&dir, &switch);
    assert_eq!(rig.problem(), not_saved());
    rig.type_in("blijft");
    assert_eq!(rig.problem(), not_saved());
    retry(&mut rig, 1);
    assert_eq!(rig.problem(), not_saved());
    assert!(rig.app.timer_ms(LATER).is_some(), "it is tried again");
    rig.type_in(" staan");
    assert_eq!(rig.problem(), not_saved());
    switch.set(false);
    retry(&mut rig, 2);
    assert_eq!(rig.problem(), None);
    assert_eq!(texts(&dir), ["blijft staan"]);
}

#[test]
fn a_thread_that_ends_halfway_loses_nothing() {
    let dir = TestDir::new("notes-lost");
    let switch = Arc::new(Switch::default());
    let mut rig = rig(&dir, &switch);
    rig.type_in("een");
    rig.write();
    switch.set(true);
    rig.type_in(" twee");
    rig.write();
    assert_eq!(rig.problem(), not_saved());
    assert_eq!(texts(&dir), ["een"]);
    switch.set(false);
    retry(&mut rig, 1);
    assert_eq!(rig.problem(), None);
    assert_eq!(texts(&dir), ["een twee"]);
}

#[test]
fn closing_after_the_thread_ended_still_writes() {
    let dir = TestDir::new("notes-lost");
    let switch = Arc::new(Switch::default());
    let mut rig = rig(&dir, &switch);
    switch.set(true);
    rig.type_in("toch");
    rig.write();
    switch.set(false);
    drop(rig);
    assert_eq!(texts(&dir), ["toch"]);
}

#[test]
fn deleting_restoring_and_purging_without_a_thread_change_nothing() {
    let dir = TestDir::new("notes-lost");
    let switch = Arc::new(Switch::default());
    let mut rig = rig(&dir, &switch);
    rig.type_in("een");
    rig.write();
    let first = rig.open();
    rig.ask(NotesEffect::New);
    rig.type_in("twee");
    rig.write();
    let second = rig.open();
    rig.ask(NotesEffect::Delete(second));
    rig.until(|app| app.moving.is_empty());
    switch.set(true);
    // Lost with the thread.
    rig.ask(NotesEffect::Delete(first));
    rig.until(|app| app.moving.is_empty() && app.worker.is_none());
    assert_eq!(count(&rig), (1, 1));
    assert_eq!(rig.open(), first);
    // Not taken at all: there is no thread and none starts.
    for effect in [
        NotesEffect::Delete(first),
        NotesEffect::Restore(second),
        NotesEffect::Purge(second),
    ] {
        rig.ask(effect);
        assert_eq!(count(&rig), (1, 1));
        assert_eq!(rig.open(), first);
        assert!(rig.problem().is_some());
    }
    switch.set(false);
    rig.ask(NotesEffect::Restore(second));
    rig.until(|app| app.moving.is_empty());
    assert_eq!(rig.problem(), None);
    drop(rig);
    assert_eq!(texts(&dir).len(), 2);
}

#[test]
fn the_sentence_stays_while_one_of_two_notes_is_not_written() {
    let dir = TestDir::new("notes-lost");
    let mut rig = Rig::on(&dir);
    rig.type_in("een");
    rig.write();
    let first = rig.open();
    rig.ask(NotesEffect::New);
    rig.type_in("twee");
    rig.write();
    let second = rig.open();
    // A folder where the file of a note was: it cannot be written over.
    let folder = dir.path().join("data").join("notes");
    let file = |words: &str| {
        let files = fs::read_dir(&folder).unwrap();
        let mut paths = files.map(|entry| entry.unwrap().path());
        paths
            .find(|path| fs::read_to_string(path).is_ok_and(|text| text.contains(words)))
            .unwrap()
    };
    let files = [file("een"), file("twee")];
    for path in &files {
        fs::remove_file(path).unwrap();
        fs::create_dir(path).unwrap();
    }
    rig.type_in(" b");
    rig.ask(NotesEffect::Open(first));
    rig.type_in(" a");
    rig.write();
    assert_eq!(rig.problem(), not_saved());
    fs::remove_dir(&files[0]).unwrap();
    retry(&mut rig, 1);
    assert_eq!(
        rig.problem(),
        not_saved(),
        "the second is still not written"
    );
    rig.ask(NotesEffect::Open(second));
    rig.type_in("c");
    assert_eq!(rig.problem(), not_saved());
    fs::remove_dir(&files[1]).unwrap();
    retry(&mut rig, 2);
    assert_eq!(rig.problem(), None);
    let mut written = texts(&dir);
    written.sort();
    assert_eq!(written, ["een a", "twee bc"]);
}

#[test]
fn purging_after_the_thread_was_lost_takes_no_other_file() {
    let dir = TestDir::new("notes-lost");
    let switch = Arc::new(Switch::default());
    let mut rig = rig(&dir, &switch);
    // Both are made in the same millisecond, so both want one number:
    // among the deleted ones the second has to take the next.
    for words in ["een", "twee"] {
        rig.type_in(words);
        rig.write();
        rig.ask(NotesEffect::Delete(rig.open()));
        rig.until(|app| app.moving.is_empty());
    }
    let notes = rig.app.model().unwrap().notes;
    let second = notes.deleted().iter().find(|note| note.text() == "twee");
    let second = second.unwrap().id();
    switch.set(true);
    rig.ask(NotesEffect::Open(rig.open()));
    rig.until(|app| app.worker.is_none());
    switch.set(false);
    rig.ask(NotesEffect::Purge(second));
    rig.until(|app| app.moving.is_empty());
    drop(rig);
    let loaded = on_disk(&dir);
    let left = loaded.notes.deleted().iter().map(|note| note.text());
    assert_eq!(left.collect::<Vec<_>>(), ["een"]);
}

/// A thread that starts, and ends before it has read a thing while
/// `broken` says so.
#[derive(Default)]
struct DiesUnread {
    broken: AtomicBool,
}

impl Life for DiesUnread {
    fn goes_on(&self) -> bool {
        !self.broken.load(Ordering::SeqCst)
    }
}

#[test]
fn notes_that_were_never_read_are_read_and_nothing_typed_is_lost() {
    let dir = TestDir::new("notes-lost");
    let mut before = Rig::on(&dir);
    before.type_in("oud");
    drop(before);

    let life = Arc::new(DiesUnread::default());
    life.broken.store(true, Ordering::SeqCst);
    let mut rig = Rig::living(&dir, Arc::clone(&life) as Arc<dyn Life>);
    rig.until(|app| app.model().is_some());
    rig.app.set_wants(Wants::NONE.with(Want::Notes), NOW);
    rig.type_in("nieuw");
    rig.until(|app| app.worker.is_none());
    life.broken.store(false, Ordering::SeqCst);
    rig.write();
    assert_eq!(rig.text(), "nieuw");
    assert_eq!(count(&rig), (2, 0));
    assert_eq!(rig.problem(), None);
    drop(rig);
    let mut written = texts(&dir);
    written.sort();
    assert_eq!(written, ["nieuw", "oud"]);
}
