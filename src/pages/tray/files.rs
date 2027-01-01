//! The kept files: as tiles on the left, and on the right what can be
//! done with the ones that are chosen, or with all of them.

use super::TRAY;
use super::model::{TrayEffect, TrayModel, View};
use super::tiles::{self, File, Grid};
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::pages::context::Context;
use crate::pages::effect::{Effect, How, Reply};
use crate::pages::layout::{Row, stack};
use crate::pages::{format, text};
use crate::render::Result;
use crate::shelf::model::{DragSet, Item, ItemId, Shelf};
use crate::shelf::select::Mods;
use crate::shelf::targets::Action as Take;
use crate::strings::Text;
use crate::theme::kit::{CONTROL, ICON_BUTTON};
use crate::theme::tray_page::{CONTROL_GAP, PROBLEM_LINES};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Button, Id, Key, Label, Role, Scroll, Status, Tone, Ui, icon_inset};

const FILES: Id = TRAY.child("files");
const FILE: Id = FILES.child("file");
const VIEW: Id = FILES.child("view");
const EMPTY: Id = FILES.child("empty");
pub(super) const CONVERT: Id = TRAY.child("to-convert");
pub(super) const PHONE: Id = TRAY.child("to-phone");
pub(super) const DRAG_ALL: Id = TRAY.child("drag-all");
pub const PREVIEW: Id = TRAY.child("to-preview");
pub const REMOVE: Id = TRAY.child("remove");
pub const RECEIVE: Id = TRAY.child("receive");

/// The tile of the file `id`.
pub const fn tile_id(id: ItemId) -> Id {
    FILE.item(id.number())
}

/// The file behind the tile `id`.
pub(super) fn file_at(shelf: &Shelf, id: Id) -> Option<&Item> {
    shelf.items().iter().find(|item| tile_id(item.id) == id)
}

/// The files a button works on: the chosen ones, or all of them while
/// none are. Files that are gone stay out.
fn at_hand(shelf: &Shelf) -> Option<DragSet> {
    let first = shelf.selected().find(|item| !item.missing);
    match first {
        Some(item) => shelf.along(item.id),
        None if shelf.selected_count() == 0 => shelf.all_along(),
        None => None,
    }
}

/// The one file that is chosen, or the only one there is.
fn alone(shelf: &Shelf) -> Option<&Item> {
    let mut chosen = shelf.selected();
    match (chosen.next(), chosen.next()) {
        (Some(item), None) => Some(item),
        (None, _) if shelf.items().len() == 1 => shelf.items().first(),
        _ => None,
    }
}

/// The scroll position, and the file the keyboard was on last.
#[derive(Debug, Default)]
pub(super) struct Files {
    scroll: Scroll,
    walked_to: Option<Id>,
}

impl Files {
    pub(super) fn scroll(&mut self) -> &mut Scroll {
        &mut self.scroll
    }

    pub(super) fn draw(
        &mut self,
        ui: &mut Ui<'_>,
        zone: Rect,
        tray: &TrayModel<'_>,
        cx: &Context<'_>,
    ) -> Result<()> {
        let items = tray.shelf.items();
        if items.is_empty() {
            return nothing(ui, zone, tray, cx);
        }
        let grid = Grid::new(ui, zone, items.len());
        let walked = items
            .iter()
            .position(|item| ui.pointing(tile_id(item.id)).ring);
        let at = walked.map(|index| tile_id(items[index].id));
        if at != self.walked_to {
            self.walked_to = at;
            if let Some(index) = walked {
                let row = grid.place(Rect::new(0.0, 0.0, 0.0, 0.0), index);
                let (now, pace) = (cx.env.now, cx.env.pace);
                self.scroll.reveal(row.top(), row.bottom(), now, pace);
            }
        }
        let name = Text::PageTray.get(cx.lang);
        let length = grid.length(items.len());
        ui.scroll_area(VIEW, zone, name, &mut self.scroll, length, |ui, content| {
            ui.group(FILES, Role::Grid, content, name, |ui| {
                for (index, item) in items.iter().enumerate() {
                    let rect = grid.place(content, index);
                    if grid.is_near(zone, rect) || walked == Some(index) {
                        draw_file(ui, rect, &grid, item, tray, cx)?;
                    }
                }
                Ok(())
            })
        })
    }

    /// Home and End: the kit leaves them, because the tile they lead to
    /// may not be drawn yet.
    pub(super) fn walk(&self, key: Key, shelf: &Shelf, reply: &mut Reply<'_>) -> bool {
        let focused = reply.kit.interaction().focused();
        let on_a_tile = focused.and_then(|id| file_at(shelf, id)).is_some();
        let target = match key {
            Key::Home => shelf.items().first(),
            Key::End => shelf.items().last(),
            _ => None,
        };
        let Some(target) = target.filter(|_| on_a_tile) else {
            return false;
        };
        let interaction = reply.kit.interaction_mut();
        interaction.set_focus(Some(tile_id(target.id)), true);
        true
    }
}

fn draw_file(
    ui: &mut Ui<'_>,
    rect: Rect,
    grid: &Grid,
    item: &Item,
    tray: &TrayModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let detail = detail_of(item, cx);
    let file = File {
        id: tile_id(item.id),
        path: &item.path,
        name: &item.name,
        kind: item.kind,
        detail: &detail,
        selected: tray.shelf.is_selected(item.id),
        missing: item.missing,
    };
    tiles::draw(ui, rect, grid, &file, tray.pictures, cx)
}

/// The small print about a file: how large it is.
pub(super) fn detail_of(item: &Item, cx: &Context<'_>) -> String {
    match item.size {
        Some(bytes) => format::file_size(cx.lang, bytes),
        None => Text::TrayFolder.get(cx.lang).to_owned(),
    }
}

/// No files: how to get some here, or why the list is empty.
fn nothing(ui: &mut Ui<'_>, zone: Rect, tray: &TrayModel<'_>, cx: &Context<'_>) -> Result<()> {
    let title = Text::TrayEmpty.get(cx.lang);
    let status = match tray.problem {
        Some(problem) => Status::failed(title, problem).icon(Icon::Warning, Tone::Warning),
        None => {
            Status::empty(title, Text::ShelfEmpty.get(cx.lang)).icon(Icon::Tray, Tone::Tertiary)
        }
    };
    let receive = Text::TrayReceive.get(cx.lang);
    ui.status(EMPTY, zone, status.action(RECEIVE, receive))
}

/// The right zone: how many files, and the buttons.
pub(super) fn draw_actions(
    ui: &mut Ui<'_>,
    zone: Rect,
    tray: &TrayModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let lang = cx.lang;
    let none = at_hand(tray.shelf).is_none();
    let (rest, icons) = zone.split_bottom(CONTROL, CONTROL_GAP);
    let (rest, phone) = rest.split_bottom(CONTROL, CONTROL_GAP);
    let (words, convert) = rest.split_bottom(CONTROL, CONTROL_GAP);
    draw_words(ui, words, tray, cx)?;
    let button = |text: Text| Button::new(text.get(lang)).disabled(none);
    ui.button(CONVERT, convert, button(Text::ShelfConvert))?;
    ui.button(PHONE, phone, button(Text::ShelfToPhone))?;

    let mut left = icons.left() - icon_inset(ICON_BUTTON);
    let mut next = || {
        let rect = Rect::new(left, icons.top(), ICON_BUTTON, ICON_BUTTON);
        left += ICON_BUTTON + CONTROL_GAP;
        rect
    };
    let drag = Button::new(Text::TrayDragAll.get(lang)).detail(Text::TrayDragAllHint.get(lang));
    ui.icon_button(DRAG_ALL, next(), drag.disabled(none), Icon::DragHandle)?;
    let preview = Button::new(Text::TrayPreview.get(lang));
    let preview = preview.disabled(alone(tray.shelf).is_none());
    ui.icon_button(PREVIEW, next(), preview, Icon::Eye)?;
    let remove = Button::new(Text::TrayRemove.get(lang)).detail(Text::TrayRemoveHint.get(lang));
    let remove = remove.disabled(tray.shelf.selected_count() == 0);
    ui.icon_button(REMOVE, next(), remove, Icon::Close)
}

/// How many files the buttons work on and how large they are, or what
/// went wrong with the last thing the user did.
fn draw_words(ui: &mut Ui<'_>, area: Rect, tray: &TrayModel<'_>, cx: &Context<'_>) -> Result<()> {
    let shelf = tray.shelf;
    let (style, small) = (text::name(ui, BODY).strong(), text::name(ui, CAPTION));
    let line = text::line(ui, small);
    if let Some(problem) = tray.problem {
        let room = (area.height() / line).floor().max(1.0) as u32;
        let most = room.min(PROBLEM_LINES);
        let lines = text::lines(ui, problem, small, area.width(), most)?;
        let rect = Rect::new(area.left(), area.top(), area.width(), lines as f32 * line);
        let label = Label::new(problem).style(small).tone(Tone::Warning);
        ui.label(rect, label.lines(lines).id(TRAY.child("problem")))?;
        return Ok(());
    }
    let count = match shelf.selected_count() {
        0 => format::file_count(cx.lang, shelf.items().len()),
        chosen => format!("{chosen} {}", Text::TrayChosen.get(cx.lang)),
    };
    let ids = at_hand(shelf).map(|set| set.ids).unwrap_or_default();
    let sizes = ids.iter().filter_map(|id| shelf.get(*id)?.size);
    let bytes: u64 = sizes.sum();
    let rows = [
        Row::new(text::line(ui, style), 0.0, 0),
        if bytes > 0 {
            Row::new(line, 0.0, 1)
        } else {
            Row::NONE
        },
    ];
    let [first, second] = stack(area, rows);
    if let Some(rect) = first {
        ui.label(
            rect,
            Label::new(&count).style(style).id(TRAY.child("count")),
        )?;
    }
    if let Some(rect) = second {
        let size = format::file_size(cx.lang, bytes);
        let label = Label::new(&size).style(small).tone(Tone::Secondary);
        ui.label(rect, label.id(TRAY.child("size")))?;
    }
    Ok(())
}

/// What the page has to do itself after a click or a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Next {
    Nothing,
    /// Show this file large.
    Preview(ItemId),
}

/// The user used the element `id` of this view.
pub(super) fn act(id: Id, tray: &TrayModel<'_>, reply: &mut Reply<'_>) -> Next {
    let shelf = tray.shelf;
    if let Some(item) = file_at(shelf, id) {
        return use_file(item, reply);
    }
    let files = || at_hand(shelf).map(|set| set.paths);
    if id == CONVERT {
        reply.asks(files().map(|files| Effect::Take(Take::Convert(files))));
    } else if id == PHONE {
        reply.asks(files().map(|files| Effect::Take(Take::SendToPhone(files))));
    } else if id == RECEIVE {
        reply.ask(Effect::Tray(TrayEffect::Show(View::Phone)));
    } else if id == DRAG_ALL {
        reply.ask(Effect::Tray(TrayEffect::PickAll));
    } else if id == REMOVE {
        remove(shelf, None, reply);
    } else if id == PREVIEW {
        return alone(shelf).map_or(Next::Nothing, |item| Next::Preview(item.id));
    }
    Next::Nothing
}

/// A click or a key on a file: a click chooses it, a second one or Enter
/// opens it, and Space shows it large, or chooses it with Ctrl.
fn use_file(item: &Item, reply: &mut Reply<'_>) -> Next {
    let How {
        key,
        clicks,
        shift,
        ctrl,
    } = reply.how();
    let opens = match key {
        Some(Key::Enter) => true,
        Some(_) if !ctrl => return Next::Preview(item.id),
        Some(_) => false,
        None => clicks == 2 && !shift && !ctrl,
    };
    let effect = if opens {
        TrayEffect::Open(item.path.clone())
    } else {
        TrayEffect::Pick(item.id, Mods { ctrl, shift })
    };
    reply.ask(Effect::Tray(effect));
    Next::Nothing
}

/// Takes the chosen files off the list, or without any the one at `id`.
pub(super) fn remove(shelf: &Shelf, id: Option<Id>, reply: &mut Reply<'_>) -> bool {
    let mut ids: Vec<ItemId> = shelf.selected().map(|item| item.id).collect();
    if ids.is_empty() {
        ids.extend(id.and_then(|id| file_at(shelf, id)).map(|item| item.id));
    }
    if ids.is_empty() {
        return false;
    }
    reply.ask(Effect::Tray(TrayEffect::Remove(ids)));
    true
}

/// The files that go along when the user drags the element `id`.
pub(super) fn dragged(id: Id, shelf: &Shelf) -> Option<DragSet> {
    if id == DRAG_ALL {
        return at_hand(shelf);
    }
    shelf.along(file_at(shelf, id)?.id)
}
