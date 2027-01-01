//! Which pages show, in which order, and which one opens.

use super::super::block::{Block, Control, Lead, Line, Press, Widget};
use super::super::effect::SettingsEffect;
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
const FIRST: Id = Id::new("settings.page.first");
const SHOW: Id = Id::new("settings.page.show");
const NOW: Id = Id::new("settings.page.now");
const ONLY: Id = Id::new("settings.page.only");
const REMEMBER: Id = Id::new("settings.page.remember");

/// When a page stands in the row that only does while it has a use.
const fn waits(page: Page) -> Option<Text> {
    match page {
        Page::Media => Some(Text::PrefsWaitsMedia),
        Page::Tray => Some(Text::PrefsWaitsTray),
        Page::Clipboard => Some(Text::PrefsWaitsClipboard),
        Page::Calls => Some(Text::PrefsWaitsCalls),
        Page::Notifications => Some(Text::PrefsWaitsNotifications),
        Page::Ai => Some(Text::PrefsWaitsAi),
        Page::Widgets => Some(Text::PrefsWaitsWidgets),
        Page::Mail => Some(Text::PrefsWaitsMail),
        Page::Home | Page::Calendar | Page::Notes | Page::Focus => None,
    }
}

/// The pages that are got going by using them, so they can be opened from
/// here: the mirror, the button that asks for access, the gallery.
const fn starts_itself(page: Page) -> bool {
    matches!(page, Page::Calls | Page::Notifications | Page::Widgets)
}

/// Ids go by the page, not by its place: the keyboard stays with a page
/// that moves.
fn of(id: Id, page: Page) -> Id {
    id.child(page.code())
}

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let pages = &cx.model.settings.pages;
    let order = pages.order.pages();
    let mut blocks = vec![
        Line::new(ONLY, cx.say(Text::PrefsOnlyUseful))
            .note(cx.say(Text::PrefsOnlyUsefulNote))
            .switch(ONLY, pages.only_useful, false)
            .into(),
        Line::new(REMEMBER, cx.say(Text::PrefsRemember))
            .note(cx.say(Text::PrefsRememberNote))
            .switch(REMEMBER, pages.remember, false)
            .into(),
        Block::Text {
            key: ROW.child("note"),
            text: cx.say(Text::PrefsPagesNote),
            tone: Tone::Secondary,
        },
    ];
    for (at, &page) in order.iter().enumerate() {
        blocks.push(row(cx, pages, page, at, order.len()).into());
    }
    blocks
}

fn row(cx: &Cx<'_>, pages: &Pages, page: Page, at: usize, count: usize) -> Line {
    let title = cx.say(page::title(page));
    let on = pages.is_enabled(page);
    let named = |text: Text| format!("{title}: {}", cx.say(text));
    let first = !pages.remember && pages.opening() == page;
    let waits = waits(page).filter(|_| on && pages.only_useful);
    let mut widgets = Vec::new();
    // The page that opens says so in words; the others offer to be it.
    if on && !first && !pages.remember {
        let open_first = Press::new(of(FIRST, page), cx.say(Text::PrefsOpenFirst));
        widgets.push(Widget::Press(open_first.emphasis(Emphasis::Quiet)));
    }
    // An icon, so that the row stays one line and the switches in a column.
    if waits.is_some() && starts_itself(page) {
        let now = Press::new(of(NOW, page), named(Text::PrefsShowNow));
        widgets.push(Widget::Press(now.icon(Icon::ExternalLink)));
    }
    widgets.extend([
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
    ]);
    let line = Line::new(of(ROW, page), title.clone())
        .lead(Lead::Handle {
            id: of(HANDLE, page),
            name: named(Text::PrefsDrag),
        })
        .control(Control::Widgets(widgets));
    let first = first.then_some(Text::PrefsOpensFirst);
    let said: Vec<String> = first.into_iter().chain(waits).map(|t| cx.say(t)).collect();
    line.note(said.join(". "))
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
    if id == ONLY {
        let only = !pages.only_useful;
        act.change(|s| s.pages.only_useful = only);
        return;
    }
    if id == REMEMBER {
        let remember = !pages.remember;
        act.change(|s| s.pages.remember = remember);
        return;
    }
    if let Some(&page) = Page::ALL.iter().find(|&&page| of(NOW, page) == id) {
        act.out.push(SettingsEffect::ShowPage(page));
        return;
    }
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
        } else if id == of(FIRST, page) {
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
