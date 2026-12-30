//! The whole way through the notes, with a test folder for the disk: what
//! the user does, what the page asks, what the app does with it, and what
//! is in the files afterwards.

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::worker::Always;
use super::*;
use crate::dev::offscreen::Offscreen;
use crate::notes::store::{Loaded, NoteStore};
use crate::pages::notes::FIELD;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::PANEL;
use crate::pages::{Input, PageId, TextEdit, Typing};
use crate::render::Canvas;
use crate::storage::testing::TestDir;
use crate::ui::{Key, Stroke};

mod lost;

/// How long a test waits for another thread before it gives up.
const PATIENCE: Duration = Duration::from_secs(20);
/// A moment, and one long enough after it for anything to be due.
const NOW: u64 = 1_800_000_000_000;
const LATER: u64 = NOW + 600_000;

struct Rig {
    host: Host,
    app: NotesApp,
    woken: mpsc::Receiver<()>,
}

impl Rig {
    /// The app on what is in `dir`, with the notes read and the page shown.
    fn on(dir: &TestDir) -> Self {
        let mut rig = Self::starting(dir);
        rig.app.set_wants(Wants::NONE.with(Want::Notes), NOW);
        rig.until(|app| app.model().is_some());
        rig
    }

    fn starting(dir: &TestDir) -> Self {
        Self::living(dir, Arc::new(Always))
    }

    fn living(dir: &TestDir, life: Arc<dyn Life>) -> Self {
        let (wake, woken) = mpsc::channel();
        let wake: Wake = Arc::new(move || {
            let _ = wake.send(());
        });
        Self {
            host: Host::new().unwrap(),
            app: NotesApp::start_with(dir.data_dir(), Lang::Nl, wake, life),
            woken,
        }
    }

    fn until(&mut self, done: impl Fn(&NotesApp) -> bool) {
        let end = Instant::now() + PATIENCE;
        loop {
            self.app.take_in(LATER);
            if done(&self.app) {
                return;
            }
            let left = end.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "it never happened");
            let _ = self.woken.recv_timeout(left.min(Duration::from_millis(50)));
        }
    }

    fn ask(&mut self, effect: NotesEffect) -> Vec<Effect> {
        self.app.carry_out(effect, &mut self.host, NOW)
    }

    fn open(&self) -> NoteId {
        self.app.model().unwrap().open.unwrap()
    }

    fn text(&self) -> String {
        let model = self.app.model().unwrap();
        model.notes.get(self.open()).unwrap().text().to_owned()
    }

    fn problem(&self) -> Option<String> {
        self.app.model().unwrap().problem.map(str::to_owned)
    }

    fn type_in(&mut self, words: &str) {
        for typed in words.chars() {
            let id = self.open();
            self.ask(NotesEffect::Edit(id, TextEdit::Text(Typing::Char(typed))));
        }
    }

    fn press(&mut self, key: Key) {
        let id = self.open();
        let edit = TextEdit::Key(Stroke::new(key));
        self.ask(NotesEffect::Edit(id, edit));
    }

    /// Writes what is due and waits for it.
    fn write(&mut self) {
        self.app.tick(LATER);
        self.until(|app| app.writing.is_empty());
    }
}

/// What a start of the app would find in `dir`.
fn on_disk(dir: &TestDir) -> Loaded {
    NoteStore::new(dir.data_dir()).load()
}

fn texts(dir: &TestDir) -> Vec<String> {
    let loaded = on_disk(dir);
    let notes = loaded.notes.ordered();
    notes.iter().map(|note| note.text().to_owned()).collect()
}

#[test]
fn a_new_note_is_ready_and_stays_no_file_while_empty() {
    let dir = TestDir::new("notes-app");
    let rig = Rig::on(&dir);
    assert_eq!(rig.text(), "");
    assert_eq!(rig.app.timer_ms(NOW), None);
    drop(rig);
    assert!(on_disk(&dir).notes.is_empty());
}

#[test]
fn typing_is_written_after_a_pause() {
    let dir = TestDir::new("notes-app");
    let mut rig = Rig::on(&dir);
    rig.type_in("melk");
    assert!(rig.app.timer_ms(NOW).is_some_and(|wait| wait > 0));
    rig.app.tick(NOW);
    assert!(rig.app.writing.is_empty(), "too early");
    rig.write();
    assert_eq!(texts(&dir), ["melk"]);
    assert_eq!(rig.app.timer_ms(LATER), None);
}

#[test]
fn leaving_the_page_writes_and_the_next_start_opens_the_same_note() {
    let dir = TestDir::new("notes-app");
    let mut rig = Rig::on(&dir);
    rig.type_in("eerste");
    let first = rig.open();
    rig.ask(NotesEffect::New);
    rig.type_in("tweede");
    rig.ask(NotesEffect::Open(first));
    rig.app.set_wants(Wants::NONE, NOW);
    drop(rig);
    let rig = Rig::on(&dir);
    assert_eq!(rig.text(), "eerste");
}

#[test]
fn closing_writes_what_was_typed_just_before() {
    let dir = TestDir::new("notes-app");
    let mut rig = Rig::on(&dir);
    rig.type_in("nog net");
    drop(rig);
    assert_eq!(texts(&dir), ["nog net"]);
}

#[test]
fn a_save_that_fails_says_so_keeps_the_text_and_is_tried_again() {
    let dir = TestDir::new("notes-app");
    let mut rig = Rig::on(&dir);
    // A file where the folder of the notes has to come.
    let data = dir.path().join("data");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("notes"), "in de weg").unwrap();
    rig.type_in("blijft");
    rig.write();
    assert_eq!(rig.text(), "blijft");
    assert_eq!(
        rig.problem().as_deref(),
        Some(Text::NotesNotSaved.get(Lang::Nl))
    );
    assert!(rig.app.timer_ms(LATER).is_some());
    fs::remove_file(data.join("notes")).unwrap();
    rig.app.tick(LATER + 600_000);
    rig.until(|app| app.writing.is_empty());
    assert_eq!(rig.problem(), None);
    assert_eq!(texts(&dir), ["blijft"]);
}

#[test]
fn a_deleted_note_stays_recoverable_until_it_is_purged() {
    let dir = TestDir::new("notes-app");
    let mut rig = Rig::on(&dir);
    rig.type_in("weg");
    rig.write();
    let id = rig.open();
    rig.ask(NotesEffect::Delete(id));
    assert_ne!(rig.open(), id);
    drop(rig);
    let loaded = on_disk(&dir);
    assert_eq!((loaded.notes.len(), loaded.notes.deleted().len()), (0, 1));

    let mut rig = Rig::on(&dir);
    let gone = rig.app.model().unwrap().notes.deleted()[0].id();
    rig.ask(NotesEffect::Restore(gone));
    assert_eq!(rig.text(), "weg");
    drop(rig);
    assert_eq!(texts(&dir), ["weg"]);

    let mut rig = Rig::on(&dir);
    let id = rig.open();
    rig.ask(NotesEffect::Delete(id));
    rig.ask(NotesEffect::Purge(id));
    rig.until(|app| {
        app.model()
            .is_some_and(|model| model.notes.deleted().is_empty())
    });
    drop(rig);
    let loaded = on_disk(&dir);
    assert_eq!((loaded.notes.len(), loaded.notes.deleted().len()), (0, 0));
}

#[test]
fn dropped_text_becomes_a_note_also_before_the_notes_are_read() {
    let dir = TestDir::new("notes-app");
    let mut rig = Rig::starting(&dir);
    assert!(rig.app.take(Action::Note("vroeg".to_owned()), NOW));
    rig.until(|app| app.model().is_some());
    assert_eq!(rig.text(), "vroeg");
    assert!(rig.app.take(Action::Note("later".to_owned()), NOW + 1));
    assert_eq!(rig.text(), "later");
    drop(rig);
    let mut written = texts(&dir);
    written.sort();
    assert_eq!(written, ["later", "vroeg"]);
}

#[test]
fn a_checklist_goes_on_with_enter_and_ends_on_an_empty_item() {
    let dir = TestDir::new("notes-app");
    let mut rig = Rig::on(&dir);
    rig.type_in("- melk");
    rig.press(Key::Enter);
    rig.type_in("brood");
    rig.press(Key::Enter);
    assert_eq!(rig.text(), "[ ] melk\n[ ] brood\n[ ] ");
    rig.press(Key::Enter);
    assert_eq!(rig.text(), "[ ] melk\n[ ] brood\n");
    let id = rig.open();
    rig.ask(NotesEffect::Tick(id, 0));
    assert_eq!(rig.text(), "[x] melk\n[ ] brood\n");
}

#[test]
fn copy_and_paste_go_through_the_clipboard_of_the_run_loop() {
    let dir = TestDir::new("notes-app");
    let mut rig = Rig::on(&dir);
    rig.type_in("melk");
    let id = rig.open();
    let ctrl = |letter| TextEdit::Key(Stroke::new(letter).ctrl());
    rig.ask(NotesEffect::Edit(id, ctrl(Key::A)));
    let copied = rig.ask(NotesEffect::Edit(id, ctrl(Key::C)));
    assert!(matches!(copied[..], [Effect::CopyText(_)]));
    let pasted = rig.ask(NotesEffect::Edit(id, ctrl(Key::V)));
    assert!(matches!(pasted[..], [Effect::PasteText]));
}

#[test]
fn what_is_typed_on_the_page_is_in_the_next_frame() {
    let dir = TestDir::new("notes-app");
    let mut rig = Rig::on(&dir);
    let offscreen = Offscreen::new().unwrap();
    let mut world = World::quiet(Lang::Nl);
    rig.host.open(Some(PageId::Notes));
    frame(&offscreen, &mut world, &mut rig);
    frame(&offscreen, &mut world, &mut rig);
    let before = rig.host.kit().caret_rect(FIELD).unwrap();
    let effects = lent(&mut world, &mut rig, |host, cx| {
        host.input(Input::Text(Typing::Char('q')), cx)
    });
    for effect in effects {
        match effect {
            Effect::Notes(effect) => {
                rig.ask(effect);
            }
            other => panic!("{other:?}"),
        }
    }
    frame(&offscreen, &mut world, &mut rig);
    assert_eq!(rig.text(), "q");
    let after = rig.host.kit().caret_rect(FIELD).unwrap();
    assert!(after.left() > before.left());
}

fn lent<T>(
    world: &mut World,
    rig: &mut Rig,
    act: impl FnOnce(&mut Host, &crate::pages::Context<'_>) -> T,
) -> T {
    let (host, app) = (&mut rig.host, &rig.app);
    world.lend(1.0, |cx| {
        let mut cx = *cx;
        cx.models.notes = app.model();
        act(host, &cx)
    })
}

fn frame(offscreen: &Offscreen, world: &mut World, rig: &mut Rig) {
    let size = crate::geometry::Size::new(PANEL.width(), PANEL.height());
    let target = offscreen.target(size, 1.0).unwrap();
    let drawn = target.draw(|canvas: &Canvas<'_>| {
        lent(world, rig, |host, cx| host.draw_open(canvas, cx, PANEL)).map(|_| ())
    });
    drawn.unwrap();
    world.wait(1.0);
}
