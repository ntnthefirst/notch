//! Elements that travel: the artwork on the small notch is the artwork
//! on the page, and moves from the one place to the other while the notch
//! grows.
//!
//! A view names such an element and says where it stands. At rest that
//! simply draws it. While the notch grows or shrinks both views are drawn
//! over each other, and the host draws each shared element once, at the
//! place between the two that fits how far the notch has grown.

use std::sync::Arc;

use super::badge;
use super::context::{AppMark, Context};
use super::effect::Effect;
use crate::appicons::{self, Tile};
use crate::geometry::Rect;
use crate::goto::{self, AppTarget};
use crate::media::Media;
use crate::platform::bitmap::Pixels;
use crate::render::{Painter, Result};
use crate::strings::Text;
use crate::theme::appicons::CORNER_SHARE;
use crate::theme::pages::{APP_MARK, APP_MARK_OUT, APP_MARK_RIM};
use crate::ui::{Id, Image, Picture, Role, Ui};

/// Names an element that more than one view shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedId(Id);

impl SharedId {
    pub const fn new(name: &str) -> Self {
        Self(Id::new(name))
    }

    /// The element of the kit the shared one is drawn as, wherever it
    /// stands: one picture on the render target for every view.
    pub const fn element(self) -> Id {
        self.0
    }
}

/// The picture of what plays: on the small notch and on every page that
/// shows it.
pub const ARTWORK: SharedId = SharedId::new("shared-artwork");

/// A shared picture as one view placed it.
#[derive(Clone, Debug)]
pub(super) struct Placed {
    pub(super) id: SharedId,
    pub(super) rect: Rect,
    pub(super) radius: f32,
    pub(super) name: String,
    pub(super) pixels: Arc<Pixels>,
    /// The app on its corner, where the view shows one.
    pub(super) mark: Option<(String, Tile)>,
}

/// The shared elements of one view, as it placed them in its last frame.
#[derive(Debug, Default)]
pub(super) struct Placements {
    placed: Vec<Placed>,
}

impl Placements {
    pub(super) fn clear(&mut self) {
        self.placed.clear();
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Placed> {
        self.placed.iter()
    }

    pub(super) fn get(&self, id: SharedId) -> Option<&Placed> {
        self.placed.iter().find(|placed| placed.id == id)
    }
}

/// Where a view draws, and what it shares with the other views.
pub struct Place<'a> {
    /// The whole body of the notch.
    body: Rect,
    area: Rect,
    placements: &'a mut Placements,
    /// The notch is growing or shrinking: shared elements are only
    /// placed, and the host draws them.
    travelling: bool,
}

impl<'a> Place<'a> {
    /// The place of a view that has the whole `body` of the notch.
    pub(super) fn new(body: Rect, placements: &'a mut Placements, travelling: bool) -> Self {
        Self {
            body,
            area: body,
            placements,
            travelling,
        }
    }

    /// The same place with another area, for a view inside this one.
    pub(super) fn within(&mut self, area: Rect) -> Place<'_> {
        Place {
            body: self.body,
            area,
            placements: self.placements,
            travelling: self.travelling,
        }
    }

    /// The rectangle the view has. Everything it draws stays inside.
    pub const fn area(&self) -> Rect {
        self.area
    }

    /// Whether the notch is growing or shrinking. Shared elements are on
    /// their way then, and are not where the view places them.
    pub const fn is_travelling(&self) -> bool {
        self.travelling
    }

    /// The body of the notch around that rectangle, with the margins and
    /// the page switcher. Only light may fall outside the area of a page,
    /// and even that not outside this.
    pub const fn body(&self) -> Rect {
        self.body
    }

    /// Draws a picture that another view shows as well, such as
    /// [`ARTWORK`], with the tile of the app it comes from on its corner
    /// when `mark` names one. Use it wherever that picture stands; while
    /// the notch grows it travels from where the one view has it to where
    /// the other does. A picture that is not there yet does not travel.
    pub fn picture(
        &mut self,
        ui: &mut Ui<'_>,
        id: SharedId,
        rect: Rect,
        image: Image<'_>,
        mark: Option<AppMark<'_>>,
    ) -> Result<()> {
        if let Picture::Ready(pixels) = image.picture {
            self.placements.placed.retain(|placed| placed.id != id);
            self.placements.placed.push(Placed {
                id,
                rect: ui.snap_rect(rect),
                radius: image.radius,
                name: image.name.to_owned(),
                pixels: Arc::clone(pixels),
                mark: mark.map(|mark| (mark.name.to_owned(), mark.tile.clone())),
            });
            if self.travelling {
                return Ok(());
            }
        }
        ui.image(id.element(), rect, image)?;
        match mark {
            Some(mark) => app_mark(ui, id, rect, mark),
            None => Ok(()),
        }
    }
}

/// Where the tile of an app stands on a picture in `rect`: on its lower
/// right corner, a little outside it.
fn mark_place(rect: Rect) -> Rect {
    let inside = APP_MARK - APP_MARK_OUT;
    Rect::new(
        rect.right() - inside,
        rect.bottom() - inside,
        APP_MARK,
        APP_MARK,
    )
}

/// Draws the tile of the app the picture `id` in `rect` comes from. A rim
/// in the colour of the panel sets it off from the picture.
fn app_mark(ui: &mut Ui<'_>, id: SharedId, rect: Rect, mark: AppMark<'_>) -> Result<()> {
    let tile = ui.snap_rect(mark_place(rect));
    let radius = APP_MARK * CORNER_SHARE + APP_MARK_RIM;
    let (shell, light) = (ui.palette().shell, ui.palette().is_light());
    let paint = |painter: &Painter<'_>| {
        painter.fill_rounded(tile.grown(APP_MARK_RIM), radius, shell);
        appicons::paint(painter, mark.tile, tile.origin, APP_MARK, light)
    };
    let button = badge::id(id.element());
    if mark.go {
        return badge::draw(ui, button, tile, mark.name, paint);
    }
    ui.record(button, Role::Image, tile).name(mark.name);
    paint(ui.painter())
}

/// The app of the session that plays, as its mark shows it: its name, and
/// whether the mark leads to it.
pub(super) fn player_mark<'a>(cx: &Context<'a>) -> Option<(String, &'a Tile, bool)> {
    let app = cx.models.media_app?;
    let id = cx.models.media.and_then(Media::current);
    let go = id.is_some_and(|session| goto::reachable(session.app_id(), cx.models.windows));
    let name = if go {
        badge::label(cx.lang, app.name)
    } else {
        format!("{} {}", Text::MediaSource.get(cx.lang), app.name)
    };
    Some((name, app.tile, go))
}

/// What a press on `id` asks for, when it is the mark on the picture of
/// what plays: the window that shows the song, if one does.
pub(super) fn goes(id: Id, cx: &Context<'_>) -> Option<Effect> {
    if id != badge::id(ARTWORK.element()) {
        return None;
    }
    let session = cx.models.media.and_then(Media::current)?;
    let target = AppTarget::titled(session.app_id(), &session.track().title);
    Some(Effect::GoToApp(target))
}

/// The value `progress` of the way from `from` to `to`.
fn between(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}

/// Where a shared element stands when the notch has grown `progress` of
/// the way from the small one to the open one.
fn travelled(small: &Placed, open: &Placed, progress: f32) -> (Rect, f32) {
    let rect = Rect::new(
        between(small.rect.left(), open.rect.left(), progress),
        between(small.rect.top(), open.rect.top(), progress),
        between(small.rect.width(), open.rect.width(), progress),
        between(small.rect.height(), open.rect.height(), progress),
    );
    (rect, between(small.radius, open.radius, progress))
}

/// One shared picture as the host draws it while the notch grows.
#[derive(Clone, Debug)]
pub(super) struct Travelling {
    placed: Placed,
    rect: Rect,
    radius: f32,
    opacity: f32,
    /// The app on its corner fades with the view that shows it.
    mark: Option<(String, Tile)>,
    mark_opacity: f32,
}

impl Travelling {
    pub(super) fn draw(&self, ui: &mut Ui<'_>) -> Result<()> {
        let picture = Picture::Ready(&self.placed.pixels);
        let image = Image::new(&self.placed.name, picture).radius(self.radius);
        let id = self.placed.id;
        let painter = ui.painter();
        painter.translucent(self.rect, self.opacity, || {
            ui.image(id.element(), self.rect, image)
        })?;
        let Some((name, tile)) = &self.mark else {
            return Ok(());
        };
        let mark = AppMark {
            name,
            tile,
            go: false,
        };
        let around = mark_place(self.rect).grown(APP_MARK_RIM);
        painter.translucent(around, self.mark_opacity, || {
            app_mark(ui, id, self.rect, mark)
        })
    }
}

/// How far the notch has grown, and how much of each view shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Blend {
    /// From the small notch (0) to the open panel (1).
    pub(super) progress: f32,
    /// How opaque the small notch and the open panel are drawn.
    pub(super) small: f32,
    pub(super) open: f32,
}

/// Every shared picture of the two views at `blend`. One that both views
/// have travels between its two places and stays whole; one that only a
/// single view has stays where it is and fades with that view.
pub(super) fn travelling(small: &Placements, open: &Placements, blend: Blend) -> Vec<Travelling> {
    let progress = blend.progress.clamp(0.0, 1.0);
    let mut all = Vec::new();
    for placed in small.iter() {
        all.push(match open.get(placed.id) {
            Some(other) => {
                let (rect, radius) = travelled(placed, other, progress);
                Travelling {
                    rect,
                    radius,
                    ..in_place(other, 1.0, blend.open)
                }
            }
            None => in_place(placed, blend.small, blend.small),
        });
    }
    let only_open = open.iter().filter(|placed| small.get(placed.id).is_none());
    all.extend(only_open.map(|placed| in_place(placed, blend.open, blend.open)));
    all
}

/// A shared picture where its view placed it, this opaque.
fn in_place(placed: &Placed, opacity: f32, mark_opacity: f32) -> Travelling {
    Travelling {
        placed: placed.clone(),
        rect: placed.rect,
        radius: placed.radius,
        opacity,
        mark: placed.mark.clone(),
        mark_opacity,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placements(places: &[(SharedId, Rect, f32)]) -> Placements {
        let pixels = Arc::new(Pixels::new(1, 1, vec![0, 0, 0, 255]).unwrap());
        Placements {
            placed: places
                .iter()
                .map(|(id, rect, radius)| Placed {
                    id: *id,
                    rect: *rect,
                    radius: *radius,
                    name: String::new(),
                    pixels: Arc::clone(&pixels),
                    mark: None,
                })
                .collect(),
        }
    }

    /// Both views fading evenly, the one out and the other in.
    fn blend(progress: f32) -> Blend {
        Blend {
            progress,
            small: 1.0 - progress,
            open: progress,
        }
    }

    const SMALL: Rect = Rect::new(12.0, 6.0, 20.0, 20.0);
    const OPEN: Rect = Rect::new(16.0, 40.0, 104.0, 104.0);
    const OTHER: SharedId = SharedId::new("other");

    #[test]
    fn a_picture_both_views_have_travels_and_stays_whole() {
        let small = placements(&[(ARTWORK, SMALL, 6.0)]);
        let open = placements(&[(ARTWORK, OPEN, 12.0)]);
        let at = |progress| travelling(&small, &open, blend(progress));
        assert_eq!((at(0.0)[0].rect, at(0.0)[0].radius), (SMALL, 6.0));
        assert_eq!((at(1.0)[0].rect, at(1.0)[0].radius), (OPEN, 12.0));
        let half = &at(0.5)[0];
        assert_eq!(half.rect, Rect::new(14.0, 23.0, 62.0, 62.0));
        assert_eq!((half.radius, half.opacity), (9.0, 1.0));
        assert_eq!(at(0.5).len(), 1);
    }

    #[test]
    fn a_picture_one_view_has_stays_and_fades_with_that_view() {
        let small = placements(&[(ARTWORK, SMALL, 6.0)]);
        let open = placements(&[(OTHER, OPEN, 12.0)]);
        let all = travelling(&small, &open, blend(0.25));
        assert_eq!((all[0].rect, all[0].opacity), (SMALL, 0.75));
        assert_eq!((all[1].rect, all[1].opacity), (OPEN, 0.25));
    }

    #[test]
    fn the_app_on_its_corner_comes_with_the_view_that_shows_it() {
        let small = placements(&[(ARTWORK, SMALL, 6.0)]);
        let mut open = placements(&[(ARTWORK, OPEN, 12.0)]);
        open.placed[0].mark = Some(("Speler".to_owned(), Tile::Generic));
        let half = &travelling(&small, &open, blend(0.25))[0];
        assert!(half.mark.is_some());
        assert_eq!((half.opacity, half.mark_opacity), (1.0, 0.25));
    }

    #[test]
    fn the_app_stands_on_the_lower_right_corner() {
        let place = mark_place(OPEN);
        assert_eq!(place.right(), OPEN.right() + APP_MARK_OUT);
        assert_eq!(place.bottom(), OPEN.bottom() + APP_MARK_OUT);
        assert!(OPEN.contains(place.center()));
    }

    #[test]
    fn progress_outside_its_range_is_brought_inside() {
        let small = placements(&[(ARTWORK, SMALL, 6.0)]);
        let open = placements(&[(ARTWORK, OPEN, 12.0)]);
        assert_eq!(travelling(&small, &open, blend(1.7))[0].rect, OPEN);
        assert_eq!(travelling(&small, &open, blend(-3.0))[0].rect, SMALL);
    }
}
