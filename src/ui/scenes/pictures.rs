//! Pictures in every way an image shows them: filling its place, cut to
//! it, whole inside it, with holes, awaited, missing, round, and small in
//! a row.

use std::sync::Arc;

use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::platform::bitmap::Pixels;
use crate::render::Result;
use crate::theme::gallery::{
    COVER_DUSK, COVER_NIGHT, COVER_SUN, PICTURE_PX, SUN_DROP, SUN_SHARE, THUMB, TILE, TILE_PITCH,
};
use crate::theme::kit::{ROW_TALL, SPACE_TIGHT};
use crate::theme::typography::CAPTION;
use crate::ui::layout::{Align, place};
use crate::ui::{Id, Image, Label, Picture, Row, Tone, Ui};

const ID: Id = Id::new("pictures");

/// The pictures of the sheet, made once for both of its frames.
pub(super) struct Pictures {
    /// As high as wide.
    cover: Option<Arc<Pixels>>,
    /// Twice as wide as high.
    wide: Option<Arc<Pixels>>,
    /// Only the sun: everything around it lets the sheet through.
    sun: Option<Arc<Pixels>>,
}

impl Pictures {
    pub(super) fn new() -> Self {
        Self {
            cover: painted(PICTURE_PX, PICTURE_PX, true),
            wide: painted(2 * PICTURE_PX, PICTURE_PX, true),
            sun: painted(PICTURE_PX, PICTURE_PX, false),
        }
    }
}

/// A picture as a record sleeve could have it: a low sun in a sky that
/// goes from dusk to night. Without `sky` only the sun is there. Far
/// larger than it is shown, as artwork is.
fn painted(width: u32, height: u32, sky: bool) -> Option<Arc<Pixels>> {
    let (across, down) = (width as f32, height as f32);
    let radius = down * SUN_SHARE;
    let mut bgra = Vec::with_capacity(width as usize * height as usize * 4);
    for row in 0..height {
        let y = row as f32 + 0.5;
        let ground = COVER_DUSK.mix(COVER_NIGHT, y / down);
        for column in 0..width {
            let x = column as f32 + 0.5;
            let from_sun = (x - across / 2.0).hypot(y - down * SUN_DROP);
            // The edge of the sun runs over one pixel.
            let sun = (radius - from_sun + 0.5).clamp(0.0, 1.0);
            let color = if sky {
                ground.mix(COVER_SUN, sun)
            } else {
                COVER_SUN.alpha(sun)
            };
            // Blue, green, red, alpha, with the colours multiplied by
            // alpha. A share of one is at most 255.
            let byte = |share: f32| (share * color.a * 255.0).round() as u8;
            bgra.extend([byte(color.b), byte(color.g), byte(color.r), byte(1.0)]);
        }
    }
    Pixels::new(width, height, bgra).map(Arc::new)
}

fn shown(pixels: &Option<Arc<Pixels>>) -> Picture<'_> {
    match pixels {
        Some(pixels) => Picture::Ready(pixels),
        None => Picture::Missing,
    }
}

/// The ways a picture is shown, each with the name it has on the sheet.
fn tiles(pictures: &Pictures) -> [(&'static str, Image<'_>); 7] {
    let cover = shown(&pictures.cover);
    let wide = shown(&pictures.wide);
    [
        ("Vullend", Image::new("Hoes", cover)),
        ("Uitsnede", Image::new("Hoes", wide)),
        ("Passend", Image::new("Hoes", wide).contain()),
        (
            "Doorzichtig",
            Image::new("Zon", shown(&pictures.sun)).contain(),
        ),
        ("Laden", Image::new("Hoes", Picture::Loading)),
        (
            "Ontbreekt",
            Image::new("Hoes", Picture::Missing).fallback(Icon::Music),
        ),
        ("Rond", Image::new("Hoes", cover).radius(TILE / 2.0)),
    ]
}

/// The row of pictures, each with its name under it, and a list row with
/// a small one.
pub(super) fn draw(ui: &mut Ui<'_>, area: Rect, pictures: &Pictures) -> Result<()> {
    let tiles = tiles(pictures);
    let count = tiles.len();
    for (index, (name, image)) in tiles.into_iter().enumerate() {
        let cell = Rect::new(
            area.left() + index as f32 * TILE_PITCH,
            area.top(),
            TILE_PITCH,
            area.height(),
        );
        let tile = place(Size::new(TILE, TILE), cell, Align::Center, Align::Start);
        ui.image(ID.item(index as u64), tile, image)?;
        let caption = Rect::new(
            cell.left(),
            tile.bottom() + SPACE_TIGHT,
            cell.width(),
            CAPTION.line,
        );
        let label = Label::new(name).style(CAPTION).tone(Tone::Tertiary);
        ui.label(caption, label.centered())?;
    }
    let left = area.left() + count as f32 * TILE_PITCH;
    let rest = Rect::new(left, area.top(), area.right() - left, TILE);
    playing(ui, rest, pictures)
}

/// A list row with a small picture where its icon would be.
fn playing(ui: &mut Ui<'_>, area: Rect, pictures: &Pictures) -> Result<()> {
    let rect = place(
        Size::new(area.width(), ROW_TALL),
        area,
        Align::Start,
        Align::Center,
    );
    let row = Row::new("Avondlicht")
        .subtitle("Speelt nu op deze computer")
        .leading(THUMB);
    let slots = ui.row(ID.child("playing"), rect, row)?;
    let thumb = place(
        Size::new(THUMB, THUMB),
        slots.leading,
        Align::Center,
        Align::Center,
    );
    let small = Image::new("Hoes", shown(&pictures.cover));
    ui.image(ID.child("thumb"), thumb, small)
}
