//! The focus and system page. Two views in one page, chosen by a switch at
//! the top left: a focus session with a timer beside it, or the volume,
//! screens and battery with the app launcher and quick actions.

mod launcher;
mod levels;
mod model;
mod nudge;
mod parts;
mod quick;
mod session;
mod timer;

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

pub(super) use levels::{battery_icon, battery_tone};
pub use model::{AppId, Apps, FocusBoard, FocusEffect, Named, SystemBoard, Typed};
pub(super) use parts::{duration, wake_next_second};
pub(super) use session::chosen_ms;

use super::context::Context;
use super::effect::Reply;
use super::input::Loose;
use super::layout::hairline_between;
use super::page::{Page, PageId, Want, Wants};
use super::shared::Place;
use crate::edit::{Editor, Mode};
use crate::geometry::Rect;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::focus::{LEAD_WIDTH, SIDE_WIDTH, VIEWS_GAP, VIEWS_WIDTH};
use crate::theme::kit::CONTROL;
use crate::theme::pages::ZONE_GAP;
use crate::ui::{Action, Id, Scroll, Ui};

/// Every element of the page is named under this.
const FOCUS: Id = Id::new("focus");
const VIEWS: Id = FOCUS.child("views");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum View {
    #[default]
    Session,
    System,
}

/// The elements a scene points at.
#[cfg(feature = "dev")]
pub mod ids {
    use crate::ui::Id;

    pub const SYSTEM_TAB: Id = super::VIEWS.item(1);
    pub const SEARCH: Id = super::launcher::SEARCH;
    pub const START: Id = super::session::START;
}

/// The three zones of either view. The left one has lost the room of the
/// switch at its top.
struct Zones {
    lead: Rect,
    middle: Rect,
    side: Rect,
}

pub struct Focus {
    view: View,
    /// Which of the session lengths the user picked, when one was.
    length: Option<usize>,
    search: Editor,
    /// Which of the apps found Enter opens.
    picked: usize,
    apps: Scroll,
    screens: Scroll,
}

impl Default for Focus {
    fn default() -> Self {
        Self {
            view: View::default(),
            length: None,
            search: Editor::new(Mode::SingleLine),
            picked: 0,
            apps: Scroll::default(),
            screens: Scroll::default(),
        }
    }
}

impl Focus {
    /// The session length the next start takes.
    fn length(&self, cx: &Context<'_>) -> usize {
        let chosen = cx.models.focus_board.map_or(0, |board| board.length);
        self.length.unwrap_or(chosen)
    }

    /// The switch at the top left and the zones around it.
    fn zones(&self, ui: &mut Ui<'_>, area: Rect, cx: &Context<'_>) -> Result<Zones> {
        let gap = 2.0 * ZONE_GAP;
        let (left, rest) = area.split_left(LEAD_WIDTH, gap);
        let (middle, side) = rest.split_right(SIDE_WIDTH, gap);
        hairline_between(ui, left, middle);
        hairline_between(ui, middle, side);
        let (switch, _) = left.split_top(CONTROL, 0.0);
        let switch = Rect::new(switch.left(), switch.top(), VIEWS_WIDTH, switch.height());
        let labels = [Text::PageFocus, Text::FocusViewSystem].map(|text| text.get(cx.lang));
        let chosen = usize::from(self.view == View::System);
        let name = Text::FocusViews.get(cx.lang);
        ui.segmented(VIEWS, switch, name, &labels, chosen, false)?;
        let (_, lead) = left.split_top(CONTROL, VIEWS_GAP);
        Ok(Zones { lead, middle, side })
    }
}

impl Page for Focus {
    fn id(&self) -> PageId {
        PageId::Focus
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        let zones = self.zones(ui, place.area(), cx)?;
        match self.view {
            View::Session => {
                session::draw(ui, zones.lead, zones.middle, cx, self.length(cx))?;
                timer::draw(ui, zones.side, cx)
            }
            View::System => {
                levels::draw(ui, zones.lead, cx, &mut self.screens)?;
                launcher::draw(ui, zones.middle, cx, self)?;
                quick::draw(ui, zones.side, cx)
            }
        }
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        if let Action::Activate(id) = action {
            if id == VIEWS.item(0) {
                self.view = View::Session;
                return;
            }
            if id == VIEWS.item(1) {
                self.view = View::System;
                return;
            }
        }
        match self.view {
            View::Session => {
                let mut length = self.length(cx);
                let used = session::act(action, cx, reply, &mut length);
                if length != self.length(cx) {
                    self.length = Some(length);
                }
                if !used {
                    timer::act(action, cx, reply);
                }
            }
            View::System => {
                if !levels::act(action, cx, reply) && !quick::act(action, cx, reply) {
                    launcher::act(action, cx, reply, self);
                }
            }
        }
    }

    fn loose(&mut self, input: Loose, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        match self.view {
            View::Session => false,
            View::System => launcher::loose(input, cx, reply, self),
        }
    }

    fn text_of<'a>(&'a self, id: Id, _: &Context<'a>) -> Option<&'a str> {
        (id == launcher::SEARCH).then(|| self.search.text())
    }

    fn wants(&self, _cx: &Context<'_>) -> Wants {
        match self.view {
            View::Session => Wants::NONE,
            View::System => Wants::NONE.with(Want::System),
        }
    }
}
