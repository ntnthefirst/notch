//! The notes page in every state: a checklist that is partly done, typing
//! in it, no notes, too many, searching, the deleted ones, and text from
//! another program on its way in.

use super::{Stage, World};
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::geometry::Point;
use crate::pages::notes::{DELETED, FIELD, PURGE, SEARCH};
use crate::pages::{Host, Input, PageId, TextEdit, Typing};
use crate::render::{Canvas, Result};
use crate::shelf::payload::Offer;
use crate::strings::{Lang, Text};
use crate::theme::Palette;
use crate::theme::gallery::{DESERT, NIGHT_SKY};
use crate::theme::scene::MARGIN;
use crate::theme::shell::{OPEN_HEIGHT, OPEN_WIDTH};
use crate::ui::{Id, Key, Stroke};

fn world(lang: Lang, state: State) -> World {
    World::quiet(lang).with_notes(state)
}

fn show(canvas: &Canvas<'_>, variant: &Variant, state: State, text: f32) -> Result<()> {
    let world = world(variant.lang, state);
    Stage::show(canvas, variant, PageId::Notes, &world, text)
}

pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Full, 1.0)
}

pub(super) fn empty(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Empty, 1.0)
}

pub(super) fn loading(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Waiting, 1.0)
}

pub(super) fn busy(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Busy, 1.0)
}

/// Two files in the folder of the notes could not be read.
pub(super) fn unread(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Failing, 1.0)
}

/// The disk refused: the sentence shows and the text stays.
pub(super) fn unsaved(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = world(variant.lang, State::Full);
    if let Some(notes) = world.notes.as_mut() {
        notes.problem = Some(Text::NotesNotSaved.get(variant.lang).to_owned());
    }
    Stage::show(canvas, variant, PageId::Notes, &world, 1.0)
}

/// Clicks the element `id` of the last frame.
fn click(stage: &mut Stage<'_>, world: &World, id: Id) {
    stage.act(world, |host, cx| {
        let element = host.kit().frame().get(id);
        if let Some(at) = element.map(|element| element.rect.center()) {
            let (shift, ctrl) = (false, false);
            host.input(Input::Down { at, shift, ctrl }, cx);
            host.input(Input::Up(at), cx);
            host.input(Input::Leave, cx);
        }
    });
}

/// Draws until what the clicks started has come to rest.
fn rest(stage: &mut Stage<'_>, world: &mut World) -> Result<()> {
    stage.draw(world)?;
    world.wait(1.0);
    stage.draw(world)
}

/// The panel as it is after `id` was clicked, and then `then`.
fn clicked(canvas: &Canvas<'_>, variant: &Variant, ids: &[Id]) -> Result<()> {
    let mut world = world(variant.lang, State::Full);
    let mut stage = Stage::new(canvas, variant, PageId::Notes)?;
    stage.draw(&world)?;
    for id in ids {
        click(&mut stage, &world, *id);
        stage.draw(&world)?;
    }
    rest(&mut stage, &mut world)
}

pub(super) fn deleted(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    clicked(canvas, variant, &[DELETED])
}

/// Asked whether a note really has to go for good.
pub(super) fn purge(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    clicked(canvas, variant, &[DELETED, PURGE])
}

/// Carries out on the open note what the app would.
fn edit(stage: &mut Stage<'_>, world: &mut World, edits: Vec<TextEdit>) {
    let Some(mut notes) = world.notes.take() else {
        return;
    };
    let now = world.now_ms();
    let note = notes.open.and_then(|id| notes.notes.get_mut(id));
    if let Some(note) = note {
        stage.act(world, |host: &mut Host, _| {
            for edit in edits {
                note.edit(now, |editor| host.edit_text(FIELD, editor, edit));
            }
        });
    }
    world.notes = Some(notes);
}

/// The keyboard in the note, with a line selected and the caret showing.
pub(super) fn typing(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = world(variant.lang, State::Full);
    let mut stage = Stage::new(canvas, variant, PageId::Notes)?;
    rest(&mut stage, &mut world)?;
    let key = |key| TextEdit::Key(Stroke::new(key));
    let select = TextEdit::Key(Stroke::new(Key::Home).shift());
    let edits = vec![key(Key::Up), key(Key::End), select];
    edit(&mut stage, &mut world, edits);
    stage.draw(&world)
}

/// A long list in a note, scrolled to where it is typed in.
pub(super) fn long_note(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = world(variant.lang, State::Busy);
    if let Some(notes) = world.notes.as_mut() {
        let longest = notes
            .notes
            .iter()
            .max_by_key(|note| note.text().lines().count());
        notes.open = longest.map(|note| note.id());
    }
    let mut stage = Stage::new(canvas, variant, PageId::Notes)?;
    rest(&mut stage, &mut world)?;
    let typed = TextEdit::Text(Typing::Pasted(" XL".to_owned()));
    edit(&mut stage, &mut world, vec![typed]);
    stage.draw(&world)
}

/// Searching for `query`.
fn searching(canvas: &Canvas<'_>, variant: &Variant, query: &str) -> Result<()> {
    let mut world = world(variant.lang, State::Full);
    let mut stage = Stage::new(canvas, variant, PageId::Notes)?;
    stage.draw(&world)?;
    click(&mut stage, &world, SEARCH);
    stage.draw(&world)?;
    stage.act(&world, |host, cx| {
        for typed in query.chars() {
            host.input(Input::Text(Typing::Char(typed)), cx);
        }
    });
    rest(&mut stage, &mut world)
}

pub(super) fn search(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    searching(canvas, variant, "e")
}

pub(super) fn search_nothing(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    searching(canvas, variant, "qqqq")
}

/// Text from another program over the page.
pub(super) fn drop_text(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = world(variant.lang, State::Full);
    let mut stage = Stage::new(canvas, variant, PageId::Notes)?;
    stage.draw(&world)?;
    let at = Point::new(MARGIN + OPEN_WIDTH / 2.0, OPEN_HEIGHT / 2.0);
    stage.act(&world, |host, cx| {
        host.drag_over(&Offer::Text, at, cx);
    });
    rest(&mut stage, &mut world)
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Full, 1.5)
}

pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Full, 2.25)
}

fn themed(canvas: &Canvas<'_>, variant: &Variant, palette: Palette) -> Result<()> {
    let mut world = world(variant.lang, State::Full);
    world.palette = palette;
    Stage::show(canvas, variant, PageId::Notes, &world, 1.0)
}

pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    themed(canvas, variant, Palette::high_contrast(&NIGHT_SKY))
}

pub(super) fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    themed(canvas, variant, Palette::high_contrast(&DESERT))
}
