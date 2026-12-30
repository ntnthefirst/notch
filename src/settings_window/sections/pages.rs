//! Which pages show, in which order, and which one opens.

use super::super::block::{Block, Control, Lead, Line, Press, Widget};
use super::{Act, Cx};
use crate::icons::Icon;
use crate::pages::page;
use crate::settings::pages::{Opens, Page, PageOrder, Pages};
use crate::strings::Text;
use crate::ui::{Emphasis, Id, Tone};

const ROW: Id = Id::new("settings.page");
const HANDLE: Id = Id::new("settings.page.handle");
const UP: Id = Id::new("settings.page.up");
const DOWN: Id = Id::new("settings.page.down");
const START: Id = Id::new("settings.page.start");
const SHOW: Id = Id::new("settings.page.show");

/// Ids go by the page, not by its place: the keyboard stays with a page
/// that moves.
fn of(id: Id, page: Page) -> Id {
    id.child(page.code())
}

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let pages = &cx.model.settings.pages;
    let order = pages.order.pages();
    let mut blocks = vec![Block::Text {
        key: ROW.child("note"),
        text: cx.say(Text::PrefsPagesNote),
        tone: Tone::Secondary,
    }];
    for (at, &page) in order.iter().enumerate() {
        blocks.push(row(cx, pages, page, at, order.len()).into());
    }
    blocks
}

fn row(cx: &Cx<'_>, pages: &Pages, page: Page, at: usize, count: usize) -> Line {
    let title = cx.say(page::title(page));
    let on = pages.is_enabled(page);
    let named = |text: Text| format!("{title}: {}", cx.say(text));
    let start = pages.opening() == page;
    Line::new(of(ROW, page), title.clone())
        .lead(Lead::Handle {
            id: of(HANDLE, page),
            name: named(Text::PrefsDrag),
        })
        .control(Control::Widgets(vec![
            Widget::Press(
                Press::new(of(START, page), cx.say(Text::PrefsStart))
                    .emphasis(if start {
                        Emphasis::Primary
                    } else {
                        Emphasis::Quiet
                    })
                    .toggled(start)
                    .disabled(!on),
            ),
            Widget::Press(
                Press::new(of(UP, page), named(Text::PrefsMoveUp))
                    .icon(Icon::ChevronUp)
                    .disabled(at == 0),
            ),
            Widget::Press(
                Press::new(of(DOWN, page), named(Text::PrefsMoveDown))
                    .icon(Icon::ChevronDown)
                    .disabled(at + 1 == count),
            ),
            Widget::Switch {
                id: of(SHOW, page),
                name: named(Text::PrefsShowPage),
                on,
                disabled: false,
            },
        ]))
}

/// Puts `page` at place `to`, the others keeping their order.
fn moved(pages: &Pages, page: Page, to: usize) -> PageOrder {
    let mut order: Vec<Page> = pages.order.pages().to_vec();
    order.retain(|&other| other != page);
    order.insert(to.min(order.len()), page);
    PageOrder::new(order)
}

pub(super) fn activate(id: Id, act: &mut Act<'_>) {
    let pages = &act.model.settings.pages;
    let order = pages.order.pages();
    for (at, &page) in order.iter().enumerate() {
        if id == of(UP, page) {
            let next = moved(pages, page, at.saturating_sub(1));
            act.change(|s| s.pages.order = next);
        } else if id == of(DOWN, page) {
            let next = moved(pages, page, at + 1);
            act.change(|s| s.pages.order = next);
        } else if id == of(SHOW, page) {
            let on = !pages.is_enabled(page);
            act.change(|s| s.pages.set_enabled(page, on));
        } else if id == of(START, page) {
            act.change(|s| s.pages.opens = Opens(Some(page)));
        }
    }
}

/// The handle `id` was dragged to the height `y`. `middles` holds the
/// middle of every handle as drawn, top to bottom.
pub(in crate::settings_window) fn dragged(
    id: Id,
    y: f32,
    middles: &[(Id, f32)],
    act: &mut Act<'_>,
) {
    let pages = &act.model.settings.pages;
    let Some(&page) = pages.order.pages().iter().find(|&&p| of(HANDLE, p) == id) else {
        return;
    };
    let to = middles
        .iter()
        .filter(|(other, middle)| *other != id && *middle < y)
        .count();
    let next = moved(pages, page, to);
    act.change(|s| s.pages.order = next);
}

/// The handles of the pages, for the screen to find where they are.
pub(in crate::settings_window) fn handles(pages: &Pages) -> Vec<Id> {
    pages.order.pages().iter().map(|&p| of(HANDLE, p)).collect()
}
