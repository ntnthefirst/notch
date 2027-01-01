//! The tray page: the files the user keeps at hand, converting them, and
//! sending them to a phone. While files are dragged over it, it shows the
//! three targets they can be dropped on.

mod code;
mod conversion;
mod files;
pub mod model;
mod phone;
mod preview;
mod targets;
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;
mod tiles;

use super::context::Context;
use super::drops::{Carried, Hover};
use super::effect::{Effect, Reply};
use super::input::Loose;
use super::layout::hairline_between;
use super::page::{Page, PageId, Want, Wants};
use super::shared::Place;
use crate::geometry::{Point, Rect};
use crate::motion::{Animated, Pace};
use crate::platform::thumbnails::{Found, Purpose};
use crate::render::Result;
use crate::shelf::model::{DragSet, ItemId};
use crate::shelf::payload::{Feedback, Offer, Payload};
use crate::shelf::targets::DropZone;
use crate::strings::Text;
use crate::theme::motion::QUICK;
use crate::theme::pages::ZONE_GAP;
use crate::theme::tray_page::ACTIONS_WIDTH;
use crate::ui::{Action, Id, Key, Scroll, Status, Stroke, Ui};
#[cfg(feature = "dev")]
pub use files::PREVIEW;
use files::{Files, Next};
use model::{Pictures, View};
pub use model::{TrayEffect, TrayModel};
pub(super) use tiles::{File, picture_of};

/// The elements that the tests of the app use.
#[cfg(test)]
pub mod ids {
    pub use super::conversion::{BACK, KEEP, choice_id};
    pub use super::files::{RECEIVE, REMOVE, tile_id};
    pub use super::phone::{AGAIN, QR, STOP};
}

/// Every element of the page is named under this.
const TRAY: Id = Id::new("tray");

/// What the page shows, to tell when that turns into something else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scenery {
    Targets,
    Preview,
    View(View),
}

/// The tray page. The files, the conversion and the phone are the app's;
/// this keeps where the lists are scrolled to, the file that is shown
/// large, and the drag that is over the page.
#[derive(Debug, Default)]
pub struct Tray {
    files: Files,
    /// The scroll position of the files a conversion made, and of what
    /// went to and from a phone.
    beside: Scroll,
    preview: Option<ItemId>,
    zone: DropZone,
    /// Where the page was last drawn: the targets lie there.
    area: Option<Rect>,
    /// What was drawn last, and how far it has come up.
    scenery: Option<(Scenery, Animated)>,
}

impl Tray {
    /// How opaque the page is drawn: what is new on it comes up softly.
    fn appear(&mut self, scenery: Scenery, now: f64, pace: Pace) -> f32 {
        match &mut self.scenery {
            Some((shown, level)) if *shown == scenery => level.sample(now).value,
            other => {
                let first = other.is_none();
                let mut level = Animated::new(if first { 1.0 } else { 0.0 });
                level.retarget(now, 1.0, QUICK, pace);
                let value = level.sample(now).value;
                *other = Some((scenery, level));
                value
            }
        }
    }

    /// The file that is shown large, while it is on the list.
    fn previewed<'a>(&self, tray: &TrayModel<'a>) -> Option<&'a crate::shelf::model::Item> {
        let shown = self.preview.filter(|_| tray.view == View::Shelf);
        shown.and_then(|id| tray.shelf.get(id))
    }

    fn draw_view(
        &mut self,
        ui: &mut Ui<'_>,
        area: Rect,
        tray: &TrayModel<'_>,
        cx: &Context<'_>,
    ) -> Result<()> {
        if self.zone.shows_targets() {
            return targets::draw(ui, area, &self.zone, cx);
        }
        let gap = 2.0 * ZONE_GAP;
        match tray.view {
            View::Shelf if tray.shelf.is_empty() => self.files.draw(ui, area, tray, cx),
            View::Shelf => {
                let (left, right) = area.split_right(ACTIONS_WIDTH, gap);
                hairline_between(ui, left, right);
                if let Some(item) = self.previewed(tray) {
                    return preview::draw(ui, [left, right], item, tray, cx);
                }
                self.files.draw(ui, left, tray, cx)?;
                files::draw_actions(ui, right, tray, cx)
            }
            View::Convert => {
                let (left, right) = area.split_left(ACTIONS_WIDTH, gap);
                hairline_between(ui, left, right);
                conversion::draw_inputs(ui, left, tray, cx)?;
                conversion::draw(ui, right, tray, &mut self.beside, cx)
            }
            View::Phone => phone::draw(ui, area, tray, &mut self.beside, cx),
        }
    }

    /// Shows a file large, or puts it away. The keyboard goes along.
    fn set_preview(&mut self, id: Option<ItemId>, reply: &mut Reply<'_>) {
        let from = std::mem::replace(&mut self.preview, id);
        let to = match (id, from) {
            (Some(_), _) => preview::CLOSE,
            (None, Some(from)) => files::tile_id(from),
            (None, None) => return,
        };
        let interaction = reply.kit.interaction_mut();
        let ring = interaction
            .focused()
            .is_some_and(|id| interaction.pointing(id).ring);
        interaction.set_focus(Some(to), ring);
    }

    fn key(&mut self, stroke: Stroke, tray: &TrayModel<'_>, reply: &mut Reply<'_>) -> bool {
        if tray.view != View::Shelf {
            return false;
        }
        if self.preview.is_some() {
            if stroke.key == Key::Escape {
                self.set_preview(None, reply);
                return true;
            }
            return false;
        }
        match stroke.key {
            Key::A if stroke.ctrl => {
                reply.ask(Effect::Tray(TrayEffect::PickAll));
                true
            }
            Key::Delete => {
                let focused = reply.kit.interaction().focused();
                files::remove(tray.shelf, focused, reply)
            }
            key => self.files.walk(key, tray.shelf, reply),
        }
    }
}

/// The files of `set`, with the picture of the one under the pointer.
fn carried(set: DragSet, tray: &TrayModel<'_>, scale: f32) -> Carried {
    let lead = tray.shelf.get(set.lead);
    let found = lead.map(|item| tray.pictures.find(&item.path, Purpose::Tile, scale));
    let picture = match found {
        Some(Found::Ready(pixels)) => Some(pixels),
        _ => None,
    };
    Carried {
        files: set.paths,
        picture,
    }
}

/// `carried` with the picture of its first file, when there is one.
pub(super) fn with_picture(mut carried: Carried, pictures: &dyn Pictures, scale: f32) -> Carried {
    let found = carried
        .files
        .first()
        .map(|file| pictures.find(file, Purpose::Tile, scale));
    if let Some(Found::Ready(pixels)) = found {
        carried.picture = Some(pixels);
    }
    carried
}

impl Page for Tray {
    fn id(&self) -> PageId {
        PageId::Tray
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        let area = place.area();
        self.area = Some(area);
        let Some(tray) = cx.models.tray else {
            let status = Status::loading(Text::TrayLoading.get(cx.lang));
            return ui.status(TRAY.child("loading"), area, status);
        };
        let scenery = if self.zone.shows_targets() {
            Scenery::Targets
        } else if self.previewed(&tray).is_some() {
            Scenery::Preview
        } else {
            self.preview = None;
            Scenery::View(tray.view)
        };
        let opacity = self.appear(scenery, cx.env.now, cx.env.pace);
        if opacity < 1.0 {
            ui.animate();
        }
        let painter = ui.painter();
        // The focus ring may stand just outside the room of the page.
        painter.translucent(place.body(), opacity.clamp(0.0, 1.0), || {
            self.draw_view(ui, area, &tray, cx)
        })
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let (Action::Activate(id), Some(tray)) = (action, cx.models.tray) else {
            return;
        };
        match tray.view {
            View::Shelf => match self.previewed(&tray) {
                Some(item) if id == preview::OPEN => {
                    reply.ask(Effect::Tray(TrayEffect::Open(item.path.clone())));
                }
                Some(_) => self.set_preview(None, reply),
                None => {
                    if let Next::Preview(item) = files::act(id, &tray, reply) {
                        self.set_preview(Some(item), reply);
                    }
                }
            },
            View::Convert => conversion::act(id, &tray.conversion, reply),
            View::Phone => phone::act(id, &tray.sharing, reply),
        }
    }

    fn loose(&mut self, input: Loose, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let Some(tray) = cx.models.tray else {
            return false;
        };
        match input {
            Loose::Key(stroke) => self.key(stroke, &tray, reply),
            Loose::Wheel(wheel) => match tray.view {
                View::Shelf if self.preview.is_some() => false,
                View::Shelf => wheel.scroll(self.files.scroll(), cx),
                View::Convert | View::Phone => wheel.scroll(&mut self.beside, cx),
            },
            Loose::Text(_) => false,
        }
    }

    fn hovered(&mut self, hover: Hover<'_>, _cx: &Context<'_>) -> Feedback {
        let Hover::Over {
            offer: offer @ Offer::Files(_),
            at,
        } = hover
        else {
            self.zone.leave();
            return Feedback::None;
        };
        if !self.zone.shows_targets() {
            self.zone.enter(offer);
        }
        let Some(area) = self.area else {
            // The page is on its way in: the targets are not there yet.
            return Feedback::None;
        };
        self.zone.hover(&targets::layout(area), at).feedback
    }

    fn dropped(
        &mut self,
        payload: Payload,
        at: Point,
        _cx: &Context<'_>,
        reply: &mut Reply<'_>,
    ) -> Feedback {
        let (Payload::Files(_), Some(area)) = (&payload, self.area) else {
            return Feedback::None;
        };
        let dropped = self.zone.drop(&targets::layout(area), payload, at);
        let answer = dropped
            .as_ref()
            .map_or(Feedback::None, |action| action.feedback());
        reply.asks(dropped.map(Effect::Take));
        answer
    }

    fn lifted(&mut self, id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let Some(tray) = cx.models.tray else {
            return false;
        };
        let scale = cx.env.scale;
        let taken = match tray.view {
            View::Shelf => {
                let shown = self.previewed(&tray).filter(|_| id == preview::CLOSE);
                let id = shown.map_or(id, |item| files::tile_id(item.id));
                files::dragged(id, tray.shelf).map(|set| carried(set, &tray, scale))
            }
            View::Convert => conversion::dragged(id, &tray.conversion)
                .map(|made| with_picture(made, tray.pictures, scale)),
            View::Phone => phone::received_at(id, &tray.sharing).map(|file| {
                let one = Carried {
                    files: vec![file.clone()],
                    picture: None,
                };
                with_picture(one, tray.pictures, scale)
            }),
        };
        let lifts = taken.is_some();
        reply.asks(taken.map(Effect::Carry));
        lifts
    }

    fn hidden(&mut self) {
        self.preview = None;
        self.zone.leave();
        self.scenery = None;
    }

    fn wants(&self, cx: &Context<'_>) -> Wants {
        let wants = Wants::NONE.with(Want::Thumbnails);
        match cx.models.tray {
            Some(tray) if tray.view == View::Phone => wants.with(Want::Sharing),
            _ => wants,
        }
    }
}
