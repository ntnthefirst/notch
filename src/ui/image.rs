//! A picture: the thumbnail of a file, the artwork of what is playing.
//!
//! The page holds the pixels; the kit hands them to the render target
//! once and keeps what came of it for as long as the picture is drawn.
//! While the pixels are not there yet the place is a quiet surface, and
//! the picture fades in on it when it arrives.

mod shrink;

use std::sync::Arc;

use self::shrink::{halvings, shrunk};
use super::context::Shown;
use super::{Id, Role, Ui};
use crate::geometry::{Rect, Size};
use crate::icons::{self, Icon, Style};
use crate::platform::bitmap::Pixels;
use crate::render::{Bitmap, Result};
use crate::theme::icons::SIZES;
use crate::theme::kit::RADIUS_SMALL;

/// What there is to show in the place of a picture.
#[derive(Clone, Copy, Debug)]
pub enum Picture<'p> {
    /// It is being made or fetched.
    Loading,
    /// There is none and none is coming.
    Missing,
    Ready(&'p Arc<Pixels>),
}

/// How a picture that is not shaped like its place is fitted in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scaling {
    /// It fills the place; what sticks out is cut off, as much on one side
    /// as on the other. For artwork and photos.
    Cover,
    /// All of it shows, as large as fits, in the middle of the place. For
    /// the icon of a file, which has a shape of its own.
    Contain,
}

/// A picture and how it is shown.
#[derive(Clone, Copy, Debug)]
pub struct Image<'p> {
    /// What it is a picture of, for a screen reader.
    pub name: &'p str,
    pub picture: Picture<'p>,
    pub scaling: Scaling,
    pub radius: f32,
    /// Shown in the middle of the place when there is no picture.
    pub fallback: Option<Icon>,
}

impl<'p> Image<'p> {
    /// A picture that fills its place, with the corners of a small
    /// control.
    pub const fn new(name: &'p str, picture: Picture<'p>) -> Self {
        Self {
            name,
            picture,
            scaling: Scaling::Cover,
            radius: RADIUS_SMALL,
            fallback: None,
        }
    }

    pub const fn contain(self) -> Self {
        Self {
            scaling: Scaling::Contain,
            ..self
        }
    }

    pub const fn radius(self, radius: f32) -> Self {
        Self { radius, ..self }
    }

    pub const fn fallback(self, icon: Icon) -> Self {
        Self {
            fallback: Some(icon),
            ..self
        }
    }
}

/// A picture as the render target has it, and what it was made from.
pub(super) struct Held {
    /// Kept, so that another picture is told from this one by what it is
    /// and never by a place in memory that happens to be used again.
    of: Arc<Pixels>,
    /// How many times it was halved before it was handed over.
    halved: u32,
    bitmap: Bitmap,
}

/// The part of a picture of `picture` pixels that is drawn, in its own
/// pixels, and where in `rect` it goes.
fn placement(picture: Size, rect: Rect, scaling: Scaling) -> (Rect, Rect) {
    let across = rect.width() / picture.width;
    let down = rect.height() / picture.height;
    match scaling {
        Scaling::Cover => {
            let scale = across.max(down);
            let seen = Size::new(rect.width() / scale, rect.height() / scale);
            let part = Rect::new(0.0, 0.0, picture.width, picture.height).centered(seen);
            (part, rect)
        }
        Scaling::Contain => {
            let scale = across.min(down);
            let size = Size::new(picture.width * scale, picture.height * scale);
            let whole = Rect::new(0.0, 0.0, picture.width, picture.height);
            (whole, rect.centered(size))
        }
    }
}

/// The side of the icon that stands in for a picture in a place whose
/// shorter side is `short`: the largest of the family that takes no more
/// than half of it.
fn fallback_side(short: f32) -> f32 {
    SIZES
        .into_iter()
        .filter(|side| *side <= short / 2.0)
        .fold(SIZES[0], f32::max)
}

impl Ui<'_> {
    /// A picture in `rect`, or what stands in for it while there is none.
    pub fn image(&mut self, id: Id, rect: Rect, image: Image<'_>) -> Result<()> {
        let rect = self.snap_rect(rect);
        self.frame.add(id, Role::Image, rect).name(image.name);
        if rect.is_empty() {
            // Nothing shows, so the render target is not handed a picture.
            return Ok(());
        }
        let ready = matches!(image.picture, Picture::Ready(_));
        let levels = self.look(
            id,
            Shown {
                on: ready,
                ..Shown::default()
            },
        );
        let there = levels.on.clamp(0.0, 1.0);
        if there < 1.0 {
            self.image_place(rect, &image, 1.0 - there)?;
        }
        match image.picture {
            Picture::Ready(pixels) if there > 0.0 => self.picture(id, rect, pixels, &image, there),
            _ => Ok(()),
        }
    }

    /// The quiet surface where a picture will be, and on it the icon that
    /// stands in for a picture that is not coming.
    fn image_place(&mut self, rect: Rect, image: &Image<'_>, opacity: f32) -> Result<()> {
        let palette = self.env.palette;
        let (fill, rim) = (palette.fill.faded(opacity), palette.rim.faded(opacity));
        self.surface(rect, image.radius, fill, rim);
        let (Picture::Missing, Some(icon)) = (image.picture, image.fallback) else {
            return Ok(());
        };
        let side = fallback_side(rect.width().min(rect.height()));
        let square = rect.centered(Size::new(side, side));
        let ink = palette.text_tertiary.faded(opacity);
        icons::paint(self.painter.canvas(), icon, square, ink, Style::Outline)
    }

    /// Draws the picture, handing it to the render target first when that
    /// has not seen it yet at this size.
    fn picture(
        &mut self,
        id: Id,
        rect: Rect,
        pixels: &Arc<Pixels>,
        image: &Image<'_>,
        opacity: f32,
    ) -> Result<()> {
        let size = Size::new(pixels.width() as f32, pixels.height() as f32);
        let (part, place) = placement(size, rect, image.scaling);
        let place = self.snap_rect(place);
        let times = halvings(part.width(), place.width() * self.env.scale);
        let painter = self.painter;
        let (kept, _) = self.pictures.get(id, || None);
        let current = kept
            .as_ref()
            .is_some_and(|held: &Held| Arc::ptr_eq(&held.of, pixels) && held.halved == times);
        if !current {
            let bitmap = match shrunk(pixels, times) {
                Some(small) => painter.upload(&small)?,
                None => painter.upload(pixels)?,
            };
            *kept = Some(Held {
                of: Arc::clone(pixels),
                halved: times,
                bitmap,
            });
        }
        let Some(held) = kept else {
            return Ok(());
        };
        // The same part, in the pixels of the smaller picture.
        let across = held.bitmap.size().width / size.width;
        let down = held.bitmap.size().height / size.height;
        let part = Rect::new(
            part.left() * across,
            part.top() * down,
            part.width() * across,
            part.height() * down,
        );
        painter.picture(&held.bitmap, part, place, image.radius, opacity);
        if image.scaling == Scaling::Cover || self.env.palette.is_light() {
            // A line around it, as around every surface: a dark cover
            // keeps its edge on the dark panel, and a white page on the
            // light one.
            let clear = self.env.palette.fill.alpha(0.0);
            let rim = self.env.palette.rim.faded(opacity);
            self.surface(place, image.radius, clear, rim);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

// Whole frames need an image in memory, which only the dev tooling has.
#[cfg(test)]
#[cfg(feature = "dev")]
mod frame_tests;
