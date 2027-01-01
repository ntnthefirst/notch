//! The home page: up to three widgets side by side. Which ones, it
//! chooses by what there is right now, or the user has chosen once and
//! for all.

mod arrange;
mod battery;
mod board;
mod card;
mod choose;
mod clipboard;
mod clock;
mod dial;
mod facts;
mod focus;
pub(super) mod glow;
mod media;
mod model;
mod next;
mod notes;
mod tile;
mod tray;
mod week;

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

pub use card::{icon as widget_icon, name as widget_name};
pub use model::HomeModel;

use super::context::Context;
use super::effect::{Effect, Reply};
use super::page::{Page, PageId, Want, Wants};
use super::shared::Place;
use super::smart::{Ranking, Showing};
use crate::geometry::Rect;
use crate::render::Result;
use crate::settings::home::Widget;
use crate::theme::clock::SECOND_MS;
use crate::theme::pages::{PAGE_WIDTH, ZONE_GAP};
use crate::ui::{Action, Id, Role, Ui};
use arrange::{Spot, arrange};
use board::Board;
use card::{link_id, widget_id};
use choose::Choice;
use notes::Tasks;
use tile::Tile;

/// Every element of the page is named under this.
const HOME: Id = Id::new("home");

/// The home page. It keeps only what moves: which widgets stand where,
/// which thing the tile is about, and the figure on it that rolls.
#[derive(Debug, Default)]
pub struct Home {
    ranking: Ranking,
    choice: Choice,
    board: Board,
    tile: Tile,
    tasks: Tasks,
}

/// The page that has more of what `widget` shows.
const fn page_of(widget: Widget, showing: &Showing<'_>) -> Option<PageId> {
    match widget {
        Widget::Music => Some(PageId::Media),
        Widget::Calendar | Widget::Clock => Some(PageId::Calendar),
        Widget::Now => tile::page_of(showing),
        Widget::Focus | Widget::Battery => Some(PageId::Focus),
        Widget::Notes => Some(PageId::Notes),
        Widget::Clipboard => Some(PageId::Clipboard),
        Widget::Tray => Some(PageId::Tray),
    }
}

/// Draws the line between two widgets, `middle` from the left.
fn hairline(ui: &Ui<'_>, area: Rect, middle: f32, share: f32) {
    let width = ui.hairline();
    let left = ui.snap(area.left() + middle - width / 2.0);
    let line = Rect::new(left, area.top(), width, area.height());
    let ink = ui.palette().hairline.faded(share);
    ui.painter().fill_rect(line, ink);
}

/// Where each of `places` begins and how wide it is, as shares of the
/// page: for a drawing of it.
pub fn shares(places: &[Widget]) -> Vec<(f32, f32)> {
    let spots = arrange(PAGE_WIDTH, places);
    let share = |spot: &Spot| {
        let half = ZONE_GAP;
        let from = (spot.left - half).max(0.0);
        let to = (spot.right() + half).min(PAGE_WIDTH);
        (from / PAGE_WIDTH, (to - from) / PAGE_WIDTH)
    };
    spots.iter().map(share).collect()
}

impl Home {
    /// The widgets for this moment, from left to right.
    fn widgets(&mut self, ui: &mut Ui<'_>, cx: &Context<'_>, showing: &Showing<'_>) -> Vec<Widget> {
        if let Some(fixed) = cx.models.home.fixed {
            return fixed.to_vec();
        }
        let now_ms = cx.now_ms();
        let widgets = self.choice.of(&facts::read(cx, showing), now_ms);
        if let Some(at_ms) = self.choice.recheck_ms() {
            let wait = at_ms.saturating_sub(now_ms) as f64 / SECOND_MS as f64;
            ui.wake_at(cx.env.now + wait);
        }
        widgets
    }

    /// Whether `widget` has a place on the page.
    fn has(&self, widget: Widget) -> bool {
        let mut spots = self.board.spots().iter();
        spots.any(|spot| spot.widget == widget)
    }

    fn draw_widget(
        &mut self,
        ui: &mut Ui<'_>,
        place: &mut Place<'_>,
        widget: Widget,
        cx: &Context<'_>,
        showing: Showing<'_>,
    ) -> Result<()> {
        let zone = place.area();
        if widget == Widget::Now {
            let has_clock = self.has(Widget::Clock);
            return self.tile.draw(ui, zone, cx, showing, has_clock);
        }
        let name = card::name(widget).get(cx.lang);
        ui.group(widget_id(widget), Role::Group, zone, name, |ui| {
            card::link(ui, widget, zone, page_of(widget, &showing), cx);
            match widget {
                Widget::Music => media::draw(ui, place, cx),
                Widget::Calendar => {
                    let beside = self.has(Widget::Now).then_some(&showing);
                    week::draw(ui, zone, cx, beside)
                }
                Widget::Clock => clock::draw(ui, zone, cx, !self.has(Widget::Calendar)),
                Widget::Focus => focus::draw(ui, zone, cx),
                Widget::Notes => self.tasks.draw(ui, zone, cx),
                Widget::Clipboard => clipboard::draw(ui, zone, cx),
                Widget::Tray => tray::draw(ui, zone, cx),
                Widget::Battery => battery::draw(ui, zone, cx),
                // Drawn above: it names its own group.
                Widget::Now => Ok(()),
            }
        })
    }
}

impl Page for Home {
    fn id(&self) -> PageId {
        PageId::Home
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        self.ranking.update(cx);
        let fixed = cx.models.home.fixed;
        // Widgets that have their places do not wait for what matters most,
        // but for the one that shows it.
        if fixed.is_none_or(|places| places.contains(&Widget::Now)) {
            self.ranking
                .wake_at(cx)
                .into_iter()
                .for_each(|at| ui.wake_at(at));
        }
        let showing = self.ranking.tile(cx);
        let (area, now) = (place.area(), cx.env.now);
        let widgets = self.widgets(ui, cx, &showing);
        let spots = arrange(area.width(), &widgets);
        self.board.arrange(spots, ui.is_holding(), now, cx.env.pace);
        if !self.board.is_settled(now) {
            ui.animate();
        }
        for (middle, share) in self.board.lines(now) {
            hairline(ui, area, middle, share);
        }
        for (
            Spot {
                widget,
                left,
                width,
            },
            share,
        ) in self.board.seen(now)
        {
            if fixed.is_none() && !facts::has_source(widget, cx, &showing) {
                continue;
            }
            let zone = Rect::new(area.left() + left, area.top(), width, area.height());
            let zone = ui.snap_rect(zone);
            let mut place = place.within(zone);
            let painter = ui.painter();
            painter.translucent(place.body(), share, || {
                self.draw_widget(ui, &mut place, widget, cx, showing)
            })?;
        }
        Ok(())
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let Action::Activate(id) = action else {
            return;
        };
        let showing = self.ranking.tile(cx);
        if let Some(widget) = Widget::ALL.iter().find(|widget| link_id(**widget) == id) {
            if *widget == Widget::Notes {
                notes::open(cx, reply);
            }
            reply.asks(page_of(*widget, &showing).map(Effect::GoTo));
            return;
        }
        let _ = media::act(id, cx, reply)
            || Tile::act(id, cx, showing, reply)
            || clock::act(id, cx, reply)
            || focus::act(id, cx, reply)
            || notes::act(id, cx, reply)
            || clipboard::act(id, cx, reply)
            || tray::act(id, cx, reply);
    }

    fn lifted(&mut self, id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        tray::lifted(id, cx, reply)
    }

    fn shown(&mut self, _cx: &Context<'_>) {
        // What the page was about when it was last seen is no reason to
        // hold on to it now.
        self.ranking.reset();
        self.choice = Choice::default();
        self.board = Board::default();
    }

    fn hidden(&mut self) {
        self.tile = Tile::default();
        self.tasks = Tasks::default();
    }

    fn wants(&self, cx: &Context<'_>) -> Wants {
        let shows = |widget| match &cx.models.home.fixed {
            Some(fixed) => fixed.contains(&widget),
            None => self.has(widget),
        };
        let chooses = cx.models.home.fixed.is_none();
        let needs = [
            // What matters now can be an event, and so can what comes up.
            (
                chooses || DATED.iter().any(|widget| shows(*widget)),
                Want::Agenda,
            ),
            (
                (chooses || shows(Widget::Music)) && media::playing(cx).is_some(),
                Want::Artwork,
            ),
            (shows(Widget::Tray), Want::Keepsakes),
            (shows(Widget::Clipboard), Want::Clippings),
        ];
        let needed = needs.into_iter().filter(|(needed, _)| *needed);
        needed.fold(Wants::NONE, |wants, (_, want)| wants.with(want))
    }
}

/// The widgets that show something of the calendar.
const DATED: [Widget; 3] = [Widget::Calendar, Widget::Now, Widget::Clock];
