//! Files as tiles: a picture with a name under it, in rows. The kept
//! files stand like this, and the files a conversion made.

use std::path::Path;

use super::model::Pictures;
use crate::geometry::{Point, Rect, Size};
use crate::icons::Icon;
use crate::pages::context::Context;
use crate::pages::text;
use crate::platform::thumbnails::{Found, Purpose};
use crate::render::Result;
use crate::render::text::Fit;
use crate::shelf::kind::Kind;
use crate::strings::Text;
use crate::theme::tray_page::{
    NAME_GAP, NAME_PAD, PICTURE, PICTURE_LEAST, PICTURE_RADIUS, TILE, TILE_GAP, TILE_PAD,
    TILE_PAD_LARGE, TILE_RADIUS,
};
use crate::theme::typography::CAPTION;
use crate::theme::{Color, TextStyle};
use crate::ui::{Id, Image, Picture, Role, Ui};

/// The icon that stands for a file without a picture.
pub(super) const fn icon_of(kind: Kind) -> Icon {
    match kind {
        Kind::Folder => Icon::Folder,
        Kind::Image => Icon::Image,
        Kind::Video => Icon::Video,
        Kind::Audio => Icon::Audio,
        Kind::Pdf => Icon::Pdf,
        Kind::Archive => Icon::Zip,
        Kind::Document | Kind::Text => Icon::Text,
        Kind::Spreadsheet | Kind::Presentation | Kind::Other => Icon::File,
    }
}

/// One file as its tile shows it.
#[derive(Clone, Copy)]
pub(in crate::pages) struct File<'a> {
    pub(in crate::pages) id: Id,
    pub(in crate::pages) path: &'a Path,
    pub(in crate::pages) name: &'a str,
    pub(in crate::pages) kind: Kind,
    /// Small print under the name, where there is room: its size.
    pub(in crate::pages) detail: &'a str,
    pub(in crate::pages) selected: bool,
    pub(in crate::pages) missing: bool,
}

/// How the tiles stand in their zone. Files that fit in one row get the
/// whole height of it; more of them stand in rows that scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Grid {
    columns: usize,
    tile: Size,
    /// The height of the picture of a tile.
    picture: f32,
    pad: f32,
    /// Whether there is a second line under the name.
    has_detail: bool,
}

impl Grid {
    pub(super) fn new(ui: &Ui<'_>, zone: Rect, count: usize) -> Self {
        let line = text::line(ui, name_style(ui));
        let across = (zone.width() + TILE_GAP) / (TILE + TILE_GAP);
        let columns = (across.floor() as usize).max(1);
        let words = |lines: f32| NAME_GAP + lines * line;
        // With large text the second line goes before the picture does.
        let has_detail =
            zone.height() - 2.0 * TILE_PAD_LARGE - words(2.0) >= PICTURE_LEAST + TILE_PAD_LARGE;
        let large =
            zone.height() - 2.0 * TILE_PAD_LARGE - words(if has_detail { 2.0 } else { 1.0 });
        if count <= columns && large >= PICTURE_LEAST {
            return Self {
                columns,
                tile: Size::new(TILE, zone.height()),
                picture: large.floor(),
                pad: TILE_PAD_LARGE,
                has_detail,
            };
        }
        Self {
            columns,
            tile: Size::new(TILE, TILE_PAD + PICTURE + words(1.0) + NAME_PAD),
            picture: PICTURE,
            pad: TILE_PAD,
            has_detail: false,
        }
    }

    /// How high `count` files are together.
    pub(super) fn length(&self, count: usize) -> f32 {
        let rows = count.div_ceil(self.columns) as f32;
        (rows * (self.tile.height + TILE_GAP) - TILE_GAP).max(0.0)
    }

    /// Where the file at `index` stands in `content`.
    pub(super) fn place(&self, content: Rect, index: usize) -> Rect {
        let (column, row) = (index % self.columns, index / self.columns);
        Rect::new(
            content.left() + column as f32 * (self.tile.width + TILE_GAP),
            content.top() + row as f32 * (self.tile.height + TILE_GAP),
            self.tile.width,
            self.tile.height,
        )
    }

    /// Whether the tile at `rect` is in `view` or one row away from it.
    /// Rows further off are not drawn: a tray holds up to 500 files. The
    /// one beside is there for the arrow keys to go to.
    pub(super) fn is_near(&self, view: Rect, rect: Rect) -> bool {
        let reach = self.tile.height + TILE_GAP;
        rect.bottom() >= view.top() - reach && rect.top() <= view.bottom() + reach
    }
}

fn name_style(ui: &Ui<'_>) -> TextStyle {
    text::name(ui, CAPTION)
}

/// The picture of the file at `path`, or what stands in for it.
pub(in crate::pages) fn picture_of(
    ui: &mut Ui<'_>,
    id: Id,
    place: Rect,
    file: &File<'_>,
    purpose: Purpose,
    pictures: &dyn Pictures,
) -> Result<()> {
    let found = if file.missing {
        Found::Failed
    } else {
        pictures.find(file.path, purpose, ui.env().scale)
    };
    let picture = match &found {
        Found::Ready(pixels) => Picture::Ready(pixels),
        Found::Waiting => Picture::Loading,
        Found::Failed => Picture::Missing,
    };
    // Without a picture the place is a square, as an icon would be.
    let rect = if matches!(found, Found::Ready(_)) {
        place
    } else {
        let side = place.width().min(place.height()).min(PICTURE);
        place.centered(Size::new(side, side))
    };
    let icon = if file.missing {
        Icon::Warning
    } else {
        icon_of(file.kind)
    };
    let image = Image::new(file.name, picture)
        .contain()
        .radius(PICTURE_RADIUS)
        .fallback(icon);
    ui.image(id, rect, image)
}

/// Draws the tile of `file` in `rect`.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    rect: Rect,
    grid: &Grid,
    file: &File<'_>,
    pictures: &dyn Pictures,
    cx: &Context<'_>,
) -> Result<()> {
    let rect = ui.snap_rect(rect);
    let hint = if file.missing {
        Text::ShelfMissingHint.get(cx.lang)
    } else {
        // A name that is cut off is whole in its tooltip.
        file.name
    };
    ui.record(file.id, Role::ListItem, rect)
        .name(file.name)
        .detail(hint)
        .selected(file.selected);
    let palette = ui.palette();
    let levels = ui.levels(file.id, file.selected);
    let on = levels.on.clamp(0.0, 1.0);
    let fill = palette
        .fill_hover
        .alpha(0.0)
        .mix(palette.fill_hover, levels.hover)
        .mix(palette.fill_pressed, levels.press)
        .mix(palette.tint, on);
    ui.painter().fill_rounded(rect, TILE_RADIUS, fill);
    ui.focus_ring(rect, TILE_RADIUS, levels.focus, true);

    let inner = Rect::new(
        rect.left() + grid.pad,
        rect.top() + grid.pad,
        rect.width() - 2.0 * grid.pad,
        rect.height() - grid.pad,
    );
    let (picture, words) = inner.split_top(grid.picture, NAME_GAP);
    picture_of(
        ui,
        file.id.child("picture"),
        picture,
        file,
        Purpose::Tile,
        pictures,
    )?;
    captions(ui, words, grid, file, on, cx)
}

/// The name under the picture and, where there is room, what is known
/// about the file. `on` is how far the tile is chosen.
fn captions(
    ui: &Ui<'_>,
    words: Rect,
    grid: &Grid,
    file: &File<'_>,
    on: f32,
    cx: &Context<'_>,
) -> Result<()> {
    let palette = ui.palette();
    let quiet = palette.text_secondary.mix(palette.on_tint_secondary, on);
    let loud = palette.text.mix(palette.on_tint, on);
    let line = text::line(ui, name_style(ui));
    let (name, below) = words.split_top(line, 0.0);
    write(ui, name, file.name, if file.missing { quiet } else { loud })?;
    if grid.has_detail {
        let under = Rect::new(below.left(), below.top(), below.width(), line);
        let (detail, ink) = if file.missing {
            let warning = palette.warning.mix(palette.on_tint_secondary, on);
            (Text::ShelfMissing.get(cx.lang), warning)
        } else {
            (file.detail, quiet)
        };
        write(ui, under, detail, ink)?;
    }
    Ok(())
}

/// One centred line of small print, in a colour that follows the surface
/// of the tile. The element of the tile has the name already.
fn write(ui: &Ui<'_>, rect: Rect, words: &str, ink: Color) -> Result<()> {
    let fit = Fit::line(rect.width()).centered();
    let layout = ui.typesetter().layout(words, name_style(ui), fit)?;
    let origin = Point::new(ui.snap(rect.left()), ui.snap(rect.top()));
    ui.painter().text(&layout, origin, ink);
    Ok(())
}
