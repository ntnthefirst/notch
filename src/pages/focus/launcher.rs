//! The middle of the system view: type a few letters, press Enter.

use std::hash::{DefaultHasher, Hash, Hasher};

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::input::Loose;
use super::super::text;
use super::parts::{self, caption};
use super::{AppId, Apps, FOCUS, Focus, FocusEffect, Typed};
use crate::geometry::{Rect, Size};
use crate::render::Result;
use crate::strings::Text;
use crate::system::launcher::{self, Hit};
use crate::theme::focus::{APP_TILE, GROUP_GAP, MARK_GAP};
use crate::theme::kit::{CONTROL, FIELD_PAD_VERTICAL, RING_SMALL, ROW, SPACE_TIGHT};
use crate::theme::typography::BODY;
use crate::ui::{Action, Field, Id, Key, Label, Row, Tone, Ui};

const LAUNCHER: Id = FOCUS.child("launcher");
pub(super) const SEARCH: Id = LAUNCHER.child("search");
const LIST: Id = LAUNCHER.child("list");
const EMPTY: Id = LAUNCHER.child("empty");
const NOTE: Id = LAUNCHER.child("note");
const SPINNER: Id = LAUNCHER.child("spinner");

/// The row of the app with this id: it stays its row whatever is typed.
pub(super) fn row_id(app: &str) -> Id {
    let mut hasher = DefaultHasher::new();
    app.hash(&mut hasher);
    LIST.item(hasher.finish())
}

/// The apps that fit what is typed.
fn hits<'a>(cx: &Context<'a>, typed: &str) -> Vec<Hit<'a>> {
    let Some(board) = cx.models.system else {
        return Vec::new();
    };
    match &board.apps {
        Apps::Ready(catalog) => {
            catalog.search(typed, |id| board.launches.get(id).copied().unwrap_or(0))
        }
        Apps::Loading | Apps::Failed(_) => Vec::new(),
    }
}

pub(super) fn draw(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>, page: &mut Focus) -> Result<()> {
    // Large text gets a field that holds it.
    let line = text::line(ui, BODY) + 2.0 * FIELD_PAD_VERTICAL;
    let (field, mut rest) = zone.split_top(CONTROL.max(line.min(ROW)), GROUP_GAP);
    let hint = launcher::HINT.get(cx.lang);
    let search = Field::new(hint, &page.search).placeholder(hint);
    ui.text_field(SEARCH, field, &search)?;
    let board = cx.models.system;
    if let Some(note) = board.and_then(|board| board.launch_note.as_deref()) {
        let line = text::line(ui, parts::style(ui));
        let (above, under) = rest.split_bottom(line, SPACE_TIGHT);
        caption(ui, under, note, Tone::Warning, NOTE)?;
        rest = above;
    }
    match board.map(|board| &board.apps) {
        None | Some(Apps::Loading) => loading(ui, rest, cx),
        Some(Apps::Failed(sentence)) => said(ui, rest, sentence, Tone::Warning),
        Some(Apps::Ready(_)) => list(ui, rest, cx, page),
    }
}

fn list(ui: &mut Ui<'_>, area: Rect, cx: &Context<'_>, page: &mut Focus) -> Result<()> {
    let hits = hits(cx, page.search.text());
    if hits.is_empty() {
        let nothing = launcher::NOTHING_FOUND.get(cx.lang);
        return said(ui, area, nothing, Tone::Tertiary);
    }
    page.picked = page.picked.min(hits.len() - 1);
    let height = ROW.max(text::line(ui, BODY) + SPACE_TIGHT);
    let length = hits.len() as f32 * height;
    let name = Text::SystemApps.get(cx.lang);
    let picked = page.picked;
    let tiles = cx.models.system.map(|board| board.tiles.as_slice());
    let tiles = tiles.unwrap_or_default();
    ui.scroll_area(LIST, area, name, &mut page.apps, length, |ui, content| {
        for (index, hit) in hits.iter().enumerate() {
            let top = content.top() + index as f32 * height;
            let rect = Rect::new(content.left(), top, content.width(), height);
            let row = Row::new(&hit.app.name)
                .leading(APP_TILE)
                .selected(index == picked)
                .position(index, hits.len());
            let slots = ui.row(row_id(&hit.app.id), rect, row)?;
            let tile = tiles.iter().find(|(id, _)| *id == hit.app.id);
            parts::tile(ui, slots.leading, tile.map(|(_, tile)| tile))?;
        }
        Ok(())
    })
}

/// The list is on its way: a ring that turns, and a word.
fn loading(ui: &mut Ui<'_>, area: Rect, cx: &Context<'_>) -> Result<()> {
    let words = Text::SystemAppsLoading.get(cx.lang);
    let line = text::line(ui, parts::style(ui)).max(RING_SMALL);
    let (row, _) = area.split_top(line, 0.0);
    let (ring, rest) = row.split_left(RING_SMALL, MARK_GAP);
    let ring = ring.centered(Size::new(RING_SMALL, RING_SMALL));
    ui.progress_ring(SPINNER, ring, words, None)?;
    caption(ui, rest, words, Tone::Secondary, EMPTY)
}

/// A sentence in the place of the list. It has to stay readable in full,
/// so it grows less than other text and wraps as often as it needs.
fn said(ui: &mut Ui<'_>, area: Rect, words: &str, tone: Tone) -> Result<()> {
    let style = text::name(ui, BODY);
    let most = (area.height() / text::line(ui, style)).floor().max(1.0);
    let lines = text::lines(ui, words, style, area.width(), most as u32)?;
    let height = lines as f32 * text::line(ui, style);
    let rect = Rect::new(area.left(), area.top(), area.width(), height);
    let label = Label::new(words)
        .style(style)
        .tone(tone)
        .lines(lines)
        .id(EMPTY);
    ui.label(rect, label)?;
    Ok(())
}

fn open(reply: &mut Reply<'_>, id: &str) {
    reply.ask(Effect::Focus(FocusEffect::Open(AppId(id.to_owned()))));
}

pub(super) fn act(action: Action, cx: &Context<'_>, reply: &mut Reply<'_>, page: &mut Focus) {
    match action {
        Action::Point {
            id: SEARCH,
            pointed,
        } => {
            reply.point_text(SEARCH, &mut page.search, pointed);
        }
        Action::Activate(id) => {
            let hits = hits(cx, page.search.text());
            if let Some(hit) = hits.iter().find(|hit| row_id(&hit.app.id) == id) {
                open(reply, &hit.app.id);
            }
        }
        _ => {}
    }
}

/// Typing, and the keys that walk the list while the field has the
/// keyboard. Text typed while nothing else takes it starts a search.
pub(super) fn loose(
    input: Loose,
    cx: &Context<'_>,
    reply: &mut Reply<'_>,
    page: &mut Focus,
) -> bool {
    match input {
        Loose::Text(typing) => {
            reply.kit.interaction_mut().set_focus(Some(SEARCH), false);
            typing.enter(&mut page.search);
            found_anew(reply, page);
            true
        }
        Loose::Key(stroke) => {
            if reply.kit.interaction().focused() != Some(SEARCH) {
                return false;
            }
            let before = page.search.text().to_owned();
            let typed = reply.type_key(SEARCH, &mut page.search, stroke);
            if before != page.search.text() {
                found_anew(reply, page);
            }
            typed || walk(stroke.key, cx, reply, page)
        }
        Loose::Wheel(wheel) => wheel.scroll(&mut page.apps, cx),
    }
}

/// What is found changed: Enter opens the first again.
fn found_anew(reply: &mut Reply<'_>, page: &mut Focus) {
    page.picked = 0;
    page.apps = Default::default();
    let typed = Typed(page.search.text().to_owned());
    reply.ask(Effect::Focus(FocusEffect::Search(typed)));
}

fn walk(key: Key, cx: &Context<'_>, reply: &mut Reply<'_>, page: &mut Focus) -> bool {
    let hits = hits(cx, page.search.text());
    let last = hits.len().saturating_sub(1);
    match key {
        Key::Enter => {
            if let Some(hit) = hits.get(page.picked.min(last)) {
                open(reply, &hit.app.id);
            }
        }
        Key::Up | Key::Down => {
            page.picked = if key == Key::Up {
                page.picked.saturating_sub(1)
            } else {
                (page.picked + 1).min(last)
            };
            let top = page.picked as f32 * ROW;
            page.apps.reveal(top, top + ROW, cx.env.now, cx.env.pace);
        }
        Key::Escape if !page.search.text().is_empty() => {
            page.search = Focus::default().search;
            found_anew(reply, page);
        }
        _ => return false,
    }
    true
}
