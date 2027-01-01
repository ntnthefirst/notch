//! The clipboard page: what was copied, newest first, with a search that
//! has the keyboard as soon as the page opens. Enter or a click pastes, a
//! number key pastes one of the first nine while nothing is searched for,
//! and Shift with either pastes plain text. Beside the list stands the
//! chosen item with what it offers to do.

mod keys;
mod list;
pub mod model;
mod offer;
mod side;
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;
mod words;

use super::context::Context;
use super::drops::Carried;
use super::effect::{Effect, Reply};
use super::input::Loose;
use super::layout::hairline_between;
use super::page::{Page, PageId, Want, Wants};
use super::shared::Place;
use super::typing::Typing;
use crate::clipboard::item::{Content, Item, ItemId};
use crate::clipboard::search::{Query, Results};
use crate::edit::{Editor, Mode};
use crate::geometry::Rect;
use crate::goto::AppTarget;
use crate::icons::Icon;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::clipboard_page::{CONTROL_GAP, HOVER_DWELL, LIST_WIDTH, SIDE_WIDTH, TOP_GAP};
use crate::theme::kit::{CONTROL, ICON_BUTTON, SCROLL_FADE};
use crate::theme::pages::ZONE_GAP;
use crate::ui::{Action, Button, Field, Id, Scroll, Status, Symbol, Tone, Ui};
pub use list::row_id;
pub(super) use list::{Lead, draw_lead, lead_of};
pub use model::Pictures;
pub use model::{ClipEffect, ClipModel};
pub(super) use offer::wish;
pub(super) use words::title;

const CLIPBOARD: Id = Id::new("clipboard");
pub const SEARCH: Id = CLIPBOARD.child("search");
pub const PAUSE: Id = CLIPBOARD.child("pause");
pub const CLEAR: Id = CLIPBOARD.child("clear");
const VIEW: Id = CLIPBOARD.child("view");
const LIST: Id = CLIPBOARD.child("list");
pub const OFFER: Id = CLIPBOARD.child("offer");
pub const PIN: Id = CLIPBOARD.child("pin");
pub const DELETE: Id = CLIPBOARD.child("delete");
/// The line that says an entry was put in the calendar.
pub const ADDED: Id = CLIPBOARD.child("added");
/// The line that names the app the chosen item came from, as a button.
pub const SOURCE: Id = CLIPBOARD.child("source");
const STATE: Id = CLIPBOARD.child("state");

/// Which row the pointer is on, and since when.
#[derive(Clone, Copy)]
struct Hovered {
    id: ItemId,
    since: f64,
    /// It has had its say: resting there longer changes nothing.
    done: bool,
}

/// The clipboard page. The history is the app's; this keeps what is
/// searched for, where the list is scrolled to and which item is chosen.
pub struct Clipboard {
    search: Editor,
    scroll: Scroll,
    /// `None` means the first of what is listed.
    chosen: Option<ItemId>,
    hovered: Option<Hovered>,
    /// The chosen row has to be scrolled into view.
    reveal: bool,
    /// The keyboard moved the list: a row that comes under a resting
    /// pointer by that is not one the user went to.
    moved_by_keys: bool,
    /// A number key pasted: the character it types as well is not for the
    /// search.
    swallow: bool,
    /// The item that was put in the calendar.
    added: Option<ItemId>,
}

impl Default for Clipboard {
    fn default() -> Self {
        Self {
            search: Editor::new(Mode::SingleLine),
            scroll: Scroll::default(),
            chosen: None,
            hovered: None,
            reveal: false,
            moved_by_keys: false,
            swallow: false,
            added: None,
        }
    }
}

impl Clipboard {
    fn results<'m>(&self, clip: &ClipModel<'m>) -> Results<'m> {
        clip.history.search(&Query {
            text: self.search.text(),
            ..Query::default()
        })
    }

    /// The item the buttons and Enter work on.
    fn current<'m>(&self, results: &Results<'m>) -> Option<&'m Item> {
        let chosen = self.chosen.and_then(|id| {
            let mut hits = results.hits().iter();
            hits.find(|hit| hit.item.id() == id)
        });
        chosen.map(|hit| hit.item).or_else(|| results.first())
    }

    /// The row the keyboard is on, or the one the pointer rested on,
    /// becomes the chosen one.
    fn follow(&mut self, ui: &mut Ui<'_>, results: &Results<'_>) {
        let ids = || results.hits().iter().map(|hit| hit.item.id());
        if let Some(id) = ids().find(|id| ui.pointing(row_id(*id)).ring) {
            self.chosen = Some(id);
        }
        let Some(id) = ids().find(|id| ui.pointing(row_id(*id)).hovered) else {
            self.hovered = None;
            return;
        };
        let now = ui.env().now;
        let settled = self.scroll.is_settled(now);
        match &mut self.hovered {
            Some(hovered) if hovered.id == id => {
                if settled {
                    self.moved_by_keys = false;
                }
                if hovered.done {
                } else if now - hovered.since >= HOVER_DWELL {
                    hovered.done = true;
                    self.chosen = Some(id);
                } else {
                    ui.wake_at(hovered.since + HOVER_DWELL);
                }
            }
            other => {
                let done = self.moved_by_keys;
                *other = Some(Hovered {
                    id,
                    since: now,
                    done,
                });
                if !done {
                    ui.wake_at(now + HOVER_DWELL);
                }
            }
        }
    }

    fn draw_top(
        &mut self,
        ui: &mut Ui<'_>,
        area: Rect,
        clip: &ClipModel<'_>,
        cx: &Context<'_>,
    ) -> Result<()> {
        let lang = cx.lang;
        let (rest, clear) = area.split_right(ICON_BUTTON, CONTROL_GAP);
        let (field, pause) = rest.split_right(ICON_BUTTON, CONTROL_GAP);
        let placeholder = if clip.paused {
            Text::ClipSearchPaused
        } else {
            Text::ClipSearch
        };
        let search = Field::new(Text::ClipSearch.get(lang), &self.search);
        ui.text_field(SEARCH, field, &search.placeholder(placeholder.get(lang)))?;
        let name = if clip.paused {
            Text::ClipResume
        } else {
            Text::ClipPause
        };
        let button = Button::new(name.get(lang)).second_form(!clip.paused);
        ui.icon_button(PAUSE, pause, button, Symbol::PlayPause)?;
        let nothing = !clip.history.items().iter().any(|item| !item.is_pinned());
        let button = Button::new(Text::ClipClearAll.get(lang));
        let button = button.detail(Text::ClipClearAllHint.get(lang));
        ui.icon_button(CLEAR, clear, button.disabled(nothing), Icon::Delete)
    }

    /// The list in `left` and the chosen item in `right`.
    fn draw_listed(
        &mut self,
        ui: &mut Ui<'_>,
        left: Rect,
        right: Rect,
        clip: &ClipModel<'_>,
        cx: &Context<'_>,
    ) -> Result<()> {
        let results = self.results(clip);
        self.follow(ui, &results);
        let current = self.current(&results);
        if std::mem::take(&mut self.reveal) {
            self.scroll_to(ui, &results, current, cx);
        }
        let listed = list::Listed {
            results: &results,
            current: current.map(Item::id),
            numbered: self.search.is_empty(),
        };
        list::draw(ui, left, &listed, &mut self.scroll, clip, cx)?;
        match current {
            Some(item) => {
                let added = self.added == Some(item.id());
                side::draw(ui, right, item, added, clip, cx)
            }
            None => Ok(()),
        }
    }

    fn scroll_to(
        &mut self,
        ui: &Ui<'_>,
        results: &Results<'_>,
        item: Option<&Item>,
        cx: &Context<'_>,
    ) {
        let mut hits = results.hits().iter();
        let at = hits.position(|hit| item.is_some_and(|item| item.id() == hit.item.id()));
        if let Some(at) = at {
            let height = list::row_height(ui);
            let top = at as f32 * height;
            let (now, pace) = (cx.env.now, cx.env.pace);
            // Clear of the edge that fades out.
            let edge = SCROLL_FADE;
            self.scroll
                .reveal(top - edge, top + height + edge, now, pace);
        }
    }
}

/// Why nothing is listed.
fn nothing(ui: &mut Ui<'_>, zone: Rect, clip: &ClipModel<'_>, cx: &Context<'_>) -> Result<()> {
    let lang = cx.lang;
    let status = if let Some(problem) = clip.problem {
        let title = Text::ClipFailedTitle.get(lang);
        Status::failed(title, problem).icon(Icon::Warning, Tone::Warning)
    } else if !clip.history.is_empty() {
        let title = Text::ClipNothingFound.get(lang);
        let status = Status::empty(title, Text::ClipNothingFoundHint.get(lang));
        status.icon(Icon::Search, Tone::Tertiary)
    } else {
        let (title, hint) = if clip.paused {
            (Text::ClipPausedEmpty, Text::ClipPausedHint)
        } else {
            (Text::ClipEmpty, Text::ClipEmptyHint)
        };
        let status = Status::empty(title.get(lang), hint.get(lang));
        status.icon(Icon::Clipboard, Tone::Tertiary)
    };
    ui.status(STATE, zone, status)
}

/// The item whose row is `id`.
fn item_at<'m>(clip: &ClipModel<'m>, id: Id) -> Option<&'m Item> {
    clip.history
        .items()
        .iter()
        .find(|item| row_id(item.id()) == id)
}

impl Page for Clipboard {
    fn id(&self) -> PageId {
        PageId::Clipboard
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        let area = place.area();
        let Some(clip) = cx.models.clipboard else {
            let status = Status::loading(Text::ClipLoading.get(cx.lang));
            return ui.status(STATE, area, status);
        };
        let (top, body) = area.split_top(CONTROL, TOP_GAP);
        // The search is as wide as the list, whatever stands below it.
        let (top, beside) = top.split_left(LIST_WIDTH, 2.0 * ZONE_GAP);
        self.draw_top(ui, top, &clip, cx)?;
        if !self.results(&clip).is_empty() {
            let left = Rect::new(area.left(), area.top(), LIST_WIDTH, area.height());
            let right = Rect::new(beside.left(), area.top(), SIDE_WIDTH, area.height());
            hairline_between(ui, left, right);
            // The chosen item has the whole height beside search and list.
            let (list_zone, _) = body.split_left(LIST_WIDTH, 0.0);
            return self.draw_listed(ui, list_zone, right, &clip, cx);
        }
        nothing(ui, body, &clip, cx)
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let Some(clip) = cx.models.clipboard else {
            return;
        };
        match action {
            Action::Point {
                id: SEARCH,
                pointed,
            } => {
                reply.point_text(SEARCH, &mut self.search, pointed);
            }
            Action::Activate(PAUSE) => {
                reply.ask(offer::wish(ClipEffect::Pause(!clip.paused)));
            }
            Action::Activate(CLEAR) => reply.ask(offer::wish(ClipEffect::ClearAll)),
            Action::Activate(SOURCE) => {
                let results = self.results(&clip);
                let app = self.current(&results).and_then(Item::source_app);
                reply.asks(app.map(|app| Effect::GoToApp(AppTarget::new(app))));
            }
            Action::Activate(id) => self.activate(id, &clip, cx, reply),
            _ => {}
        }
    }

    fn loose(&mut self, input: Loose, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let Some(clip) = cx.models.clipboard else {
            return false;
        };
        match input {
            Loose::Key(stroke) => {
                self.swallow = false;
                self.key(stroke, &clip, cx, reply)
            }
            Loose::Text(typing) => {
                if std::mem::take(&mut self.swallow) && matches!(typing, Typing::Char(_)) {
                    return true;
                }
                if typing.enter(&mut self.search) {
                    self.rewind(cx);
                    // Typed on a row: the keyboard goes back to the search.
                    let interaction = reply.kit.interaction_mut();
                    interaction.set_focus(Some(SEARCH), false);
                }
                true
            }
            Loose::Wheel(wheel) => wheel.scroll(&mut self.scroll, cx),
        }
    }

    fn lifted(&mut self, id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let Some(item) = cx.models.clipboard.and_then(|clip| item_at(&clip, id)) else {
            return false;
        };
        let effect = match item.content() {
            Content::Text(text) => Effect::CarryText(text.plain.clone().into()),
            Content::Files(files) => Effect::Carry(Carried {
                files: files.clone(),
                picture: None,
            }),
            // A picture lives in memory only, and only a file can be
            // dragged out.
            Content::Image(_) => return false,
        };
        reply.ask(effect);
        true
    }

    fn first_focus(&self) -> Option<Id> {
        Some(SEARCH)
    }

    fn hidden(&mut self) {
        self.hovered = None;
        self.swallow = false;
    }

    fn text_of<'a>(&'a self, id: Id, _: &Context<'a>) -> Option<&'a str> {
        (id == SEARCH).then(|| self.search.text())
    }

    fn wants(&self, _cx: &Context<'_>) -> Wants {
        Wants::NONE.with(Want::Clippings)
    }
}
