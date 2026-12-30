//! The page in every state, and every control by what it asks for.

use super::rail::{DELETE, DELETED, NEW, PIN};
use super::trash::{KEEP, PURGE, RESTORE};
use super::{FIELD, NotesEffect, SEARCH, list};
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State;
use crate::geometry::Point;
use crate::notes::model::NoteId;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::{Bench, PANEL};
use crate::pages::scenes::review::{self, review};
use crate::pages::{Effect, Input, PageId, TextEdit, Typing, Want, Wheel};
use crate::shelf::payload::{Feedback, Offer, Payload};
use crate::shelf::targets::Action as Take;
use crate::strings::{Lang, Text};
use crate::ui::{Key, Stroke};

fn usual(lang: Lang) -> World {
    World::quiet(lang).with_notes(State::Full)
}

fn empty(lang: Lang) -> World {
    World::quiet(lang).with_notes(State::Empty)
}

fn busy(lang: Lang) -> World {
    World::quiet(lang).with_notes(State::Busy)
}

fn unread(lang: Lang) -> World {
    World::quiet(lang).with_notes(State::Failing)
}

fn loading(lang: Lang) -> World {
    World::quiet(lang).with_notes(State::Waiting)
}

fn unsaved(lang: Lang) -> World {
    let mut world = usual(lang);
    if let Some(notes) = world.notes.as_mut() {
        notes.problem = Some(Text::NotesNotSaved.get(lang).to_owned());
    }
    world
}

const STATES: &[review::State] = &[
    ("usual", usual),
    ("empty", empty),
    ("long", busy),
    ("unread", unread),
    ("unsaved", unsaved),
    ("loading", loading),
];

#[test]
fn nothing_overlaps_or_sticks_out_in_any_state() {
    review(PageId::Notes, STATES);
}

#[test]
fn the_deleted_notes_and_the_question_fit_at_every_size() {
    let offscreen = Offscreen::new().unwrap();
    for lang in Lang::ALL {
        for text in review::TEXTS {
            let mut bench = open(&offscreen, unsaved(lang));
            bench.host.set_text_scale(text);
            bench.settle();
            bench.click(DELETED);
            bench.settle();
            review::check(&bench, PageId::Notes, lang, "deleted");
            bench.click(PURGE);
            bench.settle();
            review::check(&bench, PageId::Notes, lang, "asked");
        }
    }
}

fn open<'a>(offscreen: &'a Offscreen, world: World) -> Bench<'a> {
    Bench::open(offscreen, world, PageId::Notes)
}

fn opened(bench: &Bench<'_>) -> NoteId {
    bench.world.notes.as_ref().unwrap().open.unwrap()
}

/// The notes of the list, from top to bottom.
fn ids(bench: &Bench<'_>) -> Vec<NoteId> {
    let notes = &bench.world.notes.as_ref().unwrap().notes;
    notes.ordered().iter().map(|note| note.id()).collect()
}

fn page(effects: Vec<Effect>) -> Vec<NotesEffect> {
    let own = effects.into_iter().filter_map(|effect| match effect {
        Effect::Notes(effect) => Some(effect),
        _ => None,
    });
    own.collect()
}

#[test]
fn the_keyboard_starts_in_the_note() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    assert_eq!(bench.focused(), Some(FIELD));
    assert!(bench.wants().has(Want::Keyboard));
    assert!(bench.wants().has(Want::Notes));
    let id = opened(&bench);
    let typed = page(bench.enter("m"));
    let edit = TextEdit::Text(Typing::Char('m'));
    assert_eq!(typed, [NotesEffect::Edit(id, edit)]);
    let pressed = page(bench.key(Key::Enter));
    let edit = TextEdit::Key(Stroke::new(Key::Enter));
    assert_eq!(pressed, [NotesEffect::Edit(id, edit)]);
}

#[test]
fn ctrl_enter_ticks_the_line_the_caret_is_on() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    let id = opened(&bench);
    let caret = bench.world.notes.as_ref().unwrap().notes.get(id);
    let caret = caret.unwrap().editor().caret();
    let pressed = page(bench.press(Stroke::new(Key::Enter).ctrl()));
    assert_eq!(pressed, [NotesEffect::Tick(id, caret)]);
}

#[test]
fn a_click_on_a_box_ticks_and_selects_nothing() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    let id = opened(&bench);
    let field = bench.element(FIELD).rect;
    // Somewhere down the left edge of the note stands a box.
    let box_at = (0..field.height() as u32)
        .map(|y| Point::new(field.left() + 16.0, field.top() + y as f32))
        .find(|at| bench.host.kit().box_at(FIELD, *at).is_some())
        .unwrap();
    let clicked = page(bench.click_at(box_at));
    assert!(matches!(clicked[..], [NotesEffect::Tick(of, _)] if of == id));
    // Beside the boxes a click is for the text.
    let beside = Point::new(field.right() - 20.0, box_at.y);
    let clicked = page(bench.click_at(beside));
    assert!(
        clicked
            .iter()
            .all(|effect| matches!(effect, NotesEffect::Edit(_, TextEdit::Point { .. })))
    );
}

#[test]
fn a_row_opens_its_note_and_the_keyboard_goes_back_to_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    let second = ids(&bench)[1];
    let clicked = page(bench.click(list::row_id(second)));
    assert_eq!(clicked, [NotesEffect::Open(second)]);
    assert_eq!(bench.focused(), Some(FIELD));
}

#[test]
fn the_buttons_beside_the_note_ask_for_the_open_note() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    let id = opened(&bench);
    assert_eq!(page(bench.click(NEW)), [NotesEffect::New]);
    // The open note is pinned.
    assert_eq!(bench.name(PIN), "Losmaken");
    assert_eq!(page(bench.click(PIN)), [NotesEffect::Pin(id, false)]);
    assert_eq!(page(bench.click(DELETE)), [NotesEffect::Delete(id)]);
}

#[test]
fn an_empty_note_has_nothing_to_pin_or_delete() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, empty(Lang::Nl));
    for button in [NEW, PIN, DELETE] {
        assert!(page(bench.click(button)).is_empty());
    }
    assert!(!bench.has(DELETED));
}

#[test]
fn delete_on_a_row_deletes_that_note() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    let ids = ids(&bench);
    bench.press(Stroke::new(Key::BackTab));
    assert_eq!(bench.focused(), Some(list::row_id(ids[0])));
    bench.key(Key::Down);
    let pressed = page(bench.key(Key::Delete));
    assert_eq!(pressed, [NotesEffect::Delete(ids[1])]);
}

#[test]
fn searching_shows_what_matches_and_enter_opens_the_first() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    let ids = ids(&bench);
    bench.click(SEARCH);
    assert!(page(bench.enter("boodschappen")).is_empty());
    assert!(!bench.has(list::row_id(ids[0])));
    let found = page(bench.key(Key::Enter));
    assert!(matches!(found[..], [NotesEffect::Open(_)]));
    assert_eq!(bench.focused(), Some(FIELD));
    bench.click(SEARCH);
    // Escape empties the search first and closes the panel only after.
    assert!(bench.key(Key::Escape).is_empty());
    assert!(bench.has(list::row_id(ids[0])));
    assert_eq!(bench.key(Key::Escape), [Effect::Close]);
}

#[test]
fn a_deleted_note_comes_back_and_goes_for_good_only_when_asked_twice() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    let notes = &bench.world.notes.as_ref().unwrap().notes;
    let gone = notes.deleted()[0].id();
    assert!(bench.click(DELETED).is_empty());
    assert!(!bench.has(FIELD) && !bench.has(SEARCH));
    assert!(bench.click(PURGE).is_empty());
    assert!(bench.click(KEEP).is_empty());
    assert!(bench.click(PURGE).is_empty());
    assert_eq!(page(bench.click(PURGE)), [NotesEffect::Purge(gone)]);
    assert_eq!(page(bench.click(RESTORE)), [NotesEffect::Restore(gone)]);
    assert!(bench.has(FIELD));
    bench.click(DELETED);
    assert!(bench.key(Key::Escape).is_empty());
    assert!(bench.has(FIELD));
}

#[test]
fn selected_text_dropped_on_the_panel_makes_a_note_and_a_file_does_not() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    let at = Point::new(PANEL.width() / 2.0, PANEL.height() / 2.0);
    assert_eq!(bench.hover(&Offer::Text, at), Feedback::Copy);
    let (answer, effects) = bench.drop(Payload::Text("melk".to_owned()), at);
    assert_eq!(answer, Feedback::Copy);
    assert_eq!(effects, [Effect::Take(Take::Note("melk".to_owned()))]);
    // Files go to the page that takes them.
    let files = vec![r"C:\sample.png".into()];
    bench.hover(&Offer::Files(files.clone()), at);
    assert_eq!(bench.host.current(), Some(PageId::Tray));
}

#[test]
fn the_wheel_moves_a_long_note() {
    let offscreen = Offscreen::new().unwrap();
    let mut world = busy(Lang::Nl);
    let notes = world.notes.as_mut().unwrap();
    let longest = notes.notes.iter().max_by_key(|n| n.text().lines().count());
    notes.open = longest.map(|note| note.id());
    let mut bench = open(&offscreen, world);
    let field = bench.element(FIELD).rect;
    let before = bench.host.kit().caret_rect(FIELD).unwrap();
    bench.act(Input::Wheel(Wheel {
        at: field.center(),
        dx: 0,
        dy: 120,
    }));
    bench.draw();
    let after = bench.host.kit().caret_rect(FIELD).unwrap();
    assert!(after.top() > before.top());
}

#[test]
fn what_is_gone_is_not_asked_for_and_a_page_at_rest_asks_for_no_frames() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    let ids = ids(&bench);
    let row = bench.element(list::row_id(ids[1])).rect.center();
    let notes = bench.world.notes.as_mut().unwrap();
    notes.notes.delete(ids[1]);
    // The click lands on the frame that still shows it.
    let clicked = page(bench.click_at(row));
    assert!(
        clicked
            .iter()
            .all(|effect| *effect != NotesEffect::Open(ids[1]))
    );
    bench.settle();
    assert!(!bench.draw().animating);
}

#[test]
fn what_the_user_wrote_is_not_in_debug_output() {
    let effect = Effect::Notes(NotesEffect::Edit(
        opened_of(&usual(Lang::Nl)),
        TextEdit::Text(Typing::Pasted("geheim".to_owned())),
    ));
    assert!(!format!("{effect:?}").contains("geheim"));
    let world = usual(Lang::Nl);
    let notes = world.notes.as_ref().unwrap();
    assert!(!format!("{:?}", notes.notes).contains("Zeewind"));
}

fn opened_of(world: &World) -> NoteId {
    world.notes.as_ref().unwrap().open.unwrap()
}
