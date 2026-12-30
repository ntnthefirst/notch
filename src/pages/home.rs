//! The home page: three quiet zones side by side. What plays on the
//! left, this week in the middle, and on the right one tile about what
//! matters most right now.

pub(super) mod glow;
mod media;
mod next;
mod tile;
mod week;

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

use super::context::Context;
use super::effect::Reply;
use super::layout::{hairline_between, three_zones};
use super::page::{Page, PageId, Want, Wants};
use super::shared::Place;
use super::smart::Ranking;
use crate::render::Result;
use crate::theme::home::{MEDIA_WIDTH, TILE_WIDTH};
use crate::ui::{Action, Id, Ui};
use tile::Tile;

/// Every element of the page is named under this.
const HOME: Id = Id::new("home");

/// The home page. It keeps only what moves: which thing the tile is
/// about, and the figure on it that rolls.
#[derive(Debug, Default)]
pub struct Home {
    ranking: Ranking,
    tile: Tile,
}

impl Page for Home {
    fn id(&self) -> PageId {
        PageId::Home
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        self.ranking.update(cx);
        if let Some(at) = self.ranking.wake_at(cx) {
            ui.wake_at(at);
        }
        let [left, middle, right] = three_zones(place.area(), MEDIA_WIDTH, TILE_WIDTH);
        hairline_between(ui, left, middle);
        hairline_between(ui, middle, right);
        media::draw(ui, &mut place.within(left), cx)?;
        let matter = self.ranking.tile(cx);
        week::draw(ui, middle, cx, &matter)?;
        self.tile.draw(ui, right, cx, matter)
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let Action::Activate(id) = action else {
            return;
        };
        if !media::act(id, cx, reply) {
            Tile::act(id, cx, self.ranking.tile(cx), reply);
        }
    }

    fn shown(&mut self, _cx: &Context<'_>) {
        // What the tile was about when the page was last seen is no
        // reason to hold on to it now.
        self.ranking.reset();
    }

    fn hidden(&mut self) {
        self.tile = Tile::default();
    }

    fn wants(&self, cx: &Context<'_>) -> Wants {
        let wants = Wants::NONE.with(Want::Agenda);
        if media::playing(cx).is_some() {
            wants.with(Want::Artwork)
        } else {
            wants
        }
    }
}
