//! One tile about the thing that matters most right now, after the music,
//! which has a widget of its own.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::notice::SmartEffect;
use super::super::page::PageId;
use super::super::small;
use super::super::smart::Showing;
use super::card::{self, widget_id};
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::render::Result;
use crate::settings::home::Widget;
use crate::strings::Text;
use crate::theme::kit::{CONTROL, SPACE};
use crate::ui::{Button, Id, Role, Rolling, Status, Tone, Ui};
use content::{Act, Content, content};
use words::{button_place, draw_words};

mod content;
mod words;

pub(super) const TILE: Id = widget_id(Widget::Now);
pub(super) const FIGURE: Id = TILE.child("figure");
pub(super) const ACTION: Id = TILE.child("action");
pub(super) const SECOND: Id = TILE.child("second");

/// The page that has more about what the tile shows.
pub(super) const fn page_of(showing: &Showing<'_>) -> Option<PageId> {
    match showing {
        Showing::Question(_) => Some(PageId::Ai),
        Showing::Call(_) => Some(PageId::Calls),
        Showing::Focus(_) | Showing::Timer(_) => Some(PageId::Focus),
        Showing::Job(_) => Some(PageId::Tray),
        Showing::Offers(_) => None,
        Showing::Meeting(_) | Showing::Clock | Showing::Music(_) => Some(PageId::Calendar),
    }
}

/// Nothing asks for attention, beside a clock that has the time already.
fn nothing(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    let name = Text::HomeNow.get(cx.lang);
    ui.group(TILE, Role::Group, zone, name, |ui| {
        let status = Status::empty(Text::HomeNothingNow.get(cx.lang), "");
        let status = status.icon(Icon::Check, Tone::Tertiary);
        ui.status(TILE.child("nothing"), zone, status)
    })
}

/// The tile, and the figure that rolls when it changes.
#[derive(Debug, Default)]
pub(super) struct Tile {
    figure: Option<(u8, Rolling)>,
}

impl Tile {
    /// The figure, rolling from what it showed when that was a figure
    /// about the same kind of thing.
    fn roll(&mut self, content: &Content, cx: &Context<'_>) -> &Rolling {
        match &mut self.figure {
            Some((kind, rolling)) if *kind == content.kind => {
                rolling.set(&content.figure, cx.env.now, cx.env.pace);
            }
            other => *other = Some((content.kind, Rolling::new(&content.figure))),
        }
        let (_, rolling) = self
            .figure
            .get_or_insert_with(|| (content.kind, Rolling::new("")));
        rolling
    }

    /// Draws the tile in `zone`. `has_clock` is whether the time stands on
    /// the page already, which the tile falls back to otherwise.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui<'_>,
        zone: Rect,
        cx: &Context<'_>,
        showing: Showing<'_>,
        has_clock: bool,
    ) -> Result<()> {
        let content = content(cx, showing);
        if matches!(showing, Showing::Clock | Showing::Music(_)) && has_clock {
            return nothing(ui, zone, cx);
        }
        let rolling = self.roll(&content, cx);
        if content.tick_ms > 0 {
            ui.wake_at(cx.next_tick(content.tick_ms));
        }
        ui.group(TILE, Role::Group, zone, content.label, |ui| {
            card::link(ui, Widget::Now, zone, page_of(&showing), cx);
            let top = match &content.action {
                Some((label, detail, primary, _)) => {
                    let beside = content.second.map_or(0.0, |_| CONTROL + SPACE);
                    let (top, button) = button_place(ui, zone, label, beside)?;
                    let mut look = Button::new(label).detail(detail);
                    if *primary {
                        look = look.primary();
                    }
                    ui.button(ACTION, button, look)?;
                    if let Some(offer) = content.second {
                        let (icon, label) = small::look(offer, cx);
                        let left = button.right() + SPACE;
                        let place = Rect::new(left, button.top(), CONTROL, button.height());
                        ui.icon_button(SECOND, place, Button::new(label.get(cx.lang)), icon)?;
                    }
                    top
                }
                None => zone,
            };
            draw_words(ui, top, &content, rolling)
        })
    }

    /// The button of the tile was used. Returns whether `id` is it.
    pub(super) fn act(
        id: Id,
        cx: &Context<'_>,
        showing: Showing<'_>,
        reply: &mut Reply<'_>,
    ) -> bool {
        if id != ACTION && id != SECOND {
            return false;
        }
        let content = content(cx, showing);
        if id == SECOND {
            let offer = content.second.map(SmartEffect::Offer);
            reply.asks(offer.map(Effect::Smart));
            return true;
        }
        match content.action {
            Some((.., Act::Ai)) => reply.ask(Effect::GoTo(PageId::Ai)),
            Some((.., Act::Join(link))) => reply.ask(Effect::OpenLink(link)),
            Some((.., Act::Return(window))) => reply.ask(Effect::ShowApp(window)),
            Some((.., Act::Offer(offer))) => reply.ask(Effect::Smart(SmartEffect::Offer(offer))),
            Some((.., Act::Show(page))) => reply.ask(Effect::GoTo(page)),
            None => {}
        }
        true
    }
}
