//! Sets drawings side by side on one sheet, to compare them by eye.
//!
//! Every drawing gets a row: large, then at each small size with its pixels
//! enlarged, then those small sizes as they really are. A sheet is drawn
//! once on a light and once on a dark surface.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use windows::core::Result;

use super::raster::{draw_pixels, raster};
use crate::dev::offscreen::{Offscreen, Pixels};
use crate::dev::svg::{self, Drawing, Frame};
use crate::geometry::{Point, Size};
use crate::render::Canvas;
use crate::theme::Color;
use crate::theme::brand::{DARK_SURFACE, INK_ON_DARK, INK_ON_LIGHT, LIGHT_SURFACE};
use crate::theme::sheet::{GAP, LARGE, SMALL};

/// What a sheet is drawn on, and the colour the one-colour artwork takes
/// there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// The file a sheet on this surface is saved as.
    pub file: &'static str,
    pub background: Color,
    pub ink: Color,
}

pub const SURFACES: [Surface; 2] = [
    Surface {
        file: "light.png",
        background: LIGHT_SURFACE,
        ink: INK_ON_LIGHT,
    },
    Surface {
        file: "dark.png",
        background: DARK_SURFACE,
        ink: INK_ON_DARK,
    },
];

/// Reads every `.svg` file in `from`, in the order of their names, and
/// saves one sheet per surface in `to`, which is created when needed.
/// Returns the number of drawings on each sheet.
pub fn save(from: &Path, to: &Path) -> io::Result<usize> {
    let drawings = read_drawings(from)?;
    fs::create_dir_all(to)?;
    let offscreen = Offscreen::new()?;
    for surface in &SURFACES {
        let png = sheet(&offscreen, &drawings, surface)?;
        fs::write(to.join(surface.file), png)?;
    }
    Ok(drawings.len())
}

fn read_drawings(from: &Path) -> io::Result<Vec<Drawing>> {
    let mut files: Vec<PathBuf> = fs::read_dir(from)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<_>>()?;
    files.retain(|file| {
        file.extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
    });
    files.sort();
    if files.is_empty() {
        let reason = format!("no .svg files in {}", from.display());
        return Err(io::Error::new(io::ErrorKind::NotFound, reason));
    }
    files
        .iter()
        .map(|file| {
            svg::parse(&fs::read_to_string(file)?).map_err(|error| {
                let reason = format!("{}: {error}", file.display());
                io::Error::new(io::ErrorKind::InvalidData, reason)
            })
        })
        .collect()
}

/// One sheet with a row per drawing, as a PNG file in memory.
pub fn sheet(offscreen: &Offscreen, drawings: &[Drawing], surface: &Surface) -> Result<Vec<u8>> {
    // The small pictures are drawn first, each on an image of its own
    // size, so the sheet shows the very pixels an icon would hold.
    let rows = drawings
        .iter()
        .map(|drawing| {
            SMALL
                .iter()
                .map(|&(side, _)| raster(offscreen, drawing, side, surface.ink))
                .collect()
        })
        .collect::<Result<Vec<Vec<Pixels>>>>()?;
    let target = offscreen.target(sheet_size(drawings.len()), 1.0)?;
    target.draw(|canvas| {
        canvas.clear(surface.background);
        for (index, (drawing, small)) in drawings.iter().zip(&rows).enumerate() {
            let top = GAP + index as f32 * (LARGE + GAP);
            draw_row(canvas, drawing, small, top, surface.ink)?;
        }
        Ok(())
    })?;
    target.png()
}

/// The size of a sheet with `rows` drawings, in pixels.
pub fn sheet_size(rows: usize) -> Size {
    let enlarged: f32 = SMALL
        .iter()
        .map(|&(side, zoom)| (side * zoom) as f32 + GAP)
        .sum();
    let widest = SMALL.iter().map(|&(side, _)| side).max().unwrap_or(0);
    Size::new(
        GAP + LARGE + GAP + enlarged + widest as f32 + GAP,
        GAP + rows as f32 * (LARGE + GAP),
    )
}

fn draw_row(
    canvas: &Canvas<'_>,
    drawing: &Drawing,
    small: &[Pixels],
    top: f32,
    ink: Color,
) -> Result<()> {
    drawing.draw(canvas, Frame::square(Point::new(GAP, top), LARGE), ink)?;
    let mut left = GAP + LARGE + GAP;
    for (pixels, &(side, zoom)) in small.iter().zip(&SMALL) {
        let enlarged = (side * zoom) as f32;
        // Centred against the large picture beside it.
        let origin = Point::new(left, top + (LARGE - enlarged) / 2.0);
        draw_pixels(canvas, pixels, origin, zoom as f32)?;
        left += enlarged + GAP;
    }
    let mut below = top;
    for pixels in small {
        draw_pixels(canvas, pixels, Point::new(left, below), 1.0)?;
        below += pixels.height() as f32 + GAP;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

    fn square() -> Drawing {
        svg::parse(r#"<svg viewBox="0 0 2 2"><path d="M0 0H2V2H0Z" fill="currentColor"/></svg>"#)
            .unwrap()
    }

    #[test]
    fn a_sheet_grows_by_one_row_per_drawing() {
        let one = sheet_size(1);
        let three = sheet_size(3);
        assert_eq!(one.width, three.width);
        assert_eq!(one.height, GAP + LARGE + GAP);
        assert_eq!(three.height - one.height, 2.0 * (LARGE + GAP));
    }

    #[test]
    fn the_sheet_is_a_png_of_the_sheet_size() {
        let offscreen = Offscreen::new().unwrap();
        let png = sheet(&offscreen, &[square(), square()], &SURFACES[1]).unwrap();
        assert_eq!(&png[..8], &PNG_SIGNATURE[..]);
        let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        let size = sheet_size(2);
        assert_eq!(
            (number(16), number(20)),
            (size.width as u32, size.height as u32)
        );
    }

    #[test]
    fn the_one_colour_artwork_takes_the_ink_of_each_surface() {
        assert_ne!(SURFACES[0].ink, SURFACES[1].ink);
        for surface in &SURFACES {
            assert_ne!(surface.ink, surface.background);
        }
    }

    #[test]
    fn a_folder_without_drawings_is_an_error_that_names_it() {
        let empty = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("theme");
        let error = save(&empty, &empty).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(error.to_string().contains("no .svg files"));
    }
}
