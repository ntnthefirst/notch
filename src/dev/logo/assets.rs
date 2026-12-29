//! Writes the icon files and the large picture of `assets/logo/` from the
//! artwork, so that they can be made again after the artwork changes.

use std::fs;
use std::io;
use std::path::Path;

use super::art::Style;
use super::ico::{self, Entry};
use super::raster;
use crate::dev::offscreen::Offscreen;
use crate::theme::Color;
use crate::theme::brand::{INK_ON_DARK, INK_ON_LIGHT};

/// The sizes of the app icon: what Explorer, the taskbar and dialogs ask
/// for at 100% up to 300%, and the large one for thumbnails.
pub const APP_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// The sizes of a tray icon: 16 pixels at 100%, up to 48 at 300%.
pub const TRAY_SIZES: [u32; 6] = [16, 20, 24, 32, 40, 48];

/// Side of the picture for store pages and the like.
const LARGE: u32 = 1024;

/// One generated file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub file: &'static str,
    pub bytes: Vec<u8>,
}

/// One icon file: what it shows and at which sizes.
struct Icon {
    file: &'static str,
    style: Style,
    /// Only the one-colour mark uses it. The colour logo brings its own.
    ink: Color,
    sizes: &'static [u32],
}

const ICONS: [Icon; 3] = [
    Icon {
        file: "notch.ico",
        style: Style::Colour,
        ink: INK_ON_DARK,
        sizes: &APP_SIZES,
    },
    // Named after the taskbar the icon sits on, so the ink is the opposite.
    Icon {
        file: "tray-light.ico",
        style: Style::Mono,
        ink: INK_ON_LIGHT,
        sizes: &TRAY_SIZES,
    },
    Icon {
        file: "tray-dark.ico",
        style: Style::Mono,
        ink: INK_ON_DARK,
        sizes: &TRAY_SIZES,
    },
];

/// Makes every generated file and writes it into `dir`, which is created
/// when needed. Returns the number of files written.
pub fn save(dir: &Path) -> io::Result<usize> {
    fs::create_dir_all(dir)?;
    let assets = build(&Offscreen::new()?)?;
    for asset in &assets {
        fs::write(dir.join(asset.file), &asset.bytes)?;
    }
    Ok(assets.len())
}

/// Every generated file, in memory.
pub fn build(offscreen: &Offscreen) -> io::Result<Vec<Asset>> {
    let mut assets = Vec::new();
    for icon in &ICONS {
        assets.push(Asset {
            file: icon.file,
            bytes: icon_file(offscreen, icon)?,
        });
    }
    let drawing = Style::Colour.drawing(LARGE)?;
    assets.push(Asset {
        file: "notch-1024.png",
        bytes: raster::png(offscreen, &drawing, LARGE, INK_ON_DARK)?,
    });
    Ok(assets)
}

fn icon_file(offscreen: &Offscreen, icon: &Icon) -> io::Result<Vec<u8>> {
    let mut entries = Vec::new();
    for &side in icon.sizes {
        let drawing = icon.style.drawing(side)?;
        let entry = if side < ico::MAX_SIDE {
            let pixels = raster::raster(offscreen, &drawing, side, icon.ink)?;
            Entry::bitmap(side, &raster::straight_bgra(&pixels))
        } else {
            Entry::png(side, raster::png(offscreen, &drawing, side, icon.ink)?)
        };
        entries.push(entry.ok_or_else(|| unusable(icon.file))?);
    }
    ico::write(&entries).ok_or_else(|| unusable(icon.file))
}

fn unusable(file: &str) -> io::Error {
    let message = format!("{file}: a picture does not fit the icon format");
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(bytes: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
    }

    /// The sides listed in the directory of an icon file.
    fn sides(icon: &[u8]) -> Vec<u32> {
        (0..usize::from(u16_at(icon, 4)))
            .map(|index| match icon[6 + index * 16] {
                0 => 256,
                side => u32::from(side),
            })
            .collect()
    }

    fn asset<'a>(assets: &'a [Asset], file: &str) -> &'a [u8] {
        &assets
            .iter()
            .find(|asset| asset.file == file)
            .unwrap()
            .bytes
    }

    #[test]
    fn every_icon_file_has_every_size_it_should() {
        let assets = build(&Offscreen::new().unwrap()).unwrap();
        assert_eq!(sides(asset(&assets, "notch.ico")), APP_SIZES);
        assert_eq!(sides(asset(&assets, "tray-light.ico")), TRAY_SIZES);
        assert_eq!(sides(asset(&assets, "tray-dark.ico")), TRAY_SIZES);
    }

    #[test]
    fn the_large_picture_is_a_png_of_1024_pixels() {
        let assets = build(&Offscreen::new().unwrap()).unwrap();
        let png = asset(&assets, "notch-1024.png");
        assert_eq!(&png[1..4], b"PNG");
        assert_eq!(&png[16..24], &[0, 0, 4, 0, 0, 0, 4, 0]);
    }

    #[test]
    fn making_the_files_twice_gives_the_same_bytes() {
        let offscreen = Offscreen::new().unwrap();
        assert_eq!(build(&offscreen).unwrap(), build(&offscreen).unwrap());
    }

    #[test]
    fn the_two_tray_icons_differ_only_in_ink() {
        let assets = build(&Offscreen::new().unwrap()).unwrap();
        let (light, dark) = (
            asset(&assets, "tray-light.ico"),
            asset(&assets, "tray-dark.ico"),
        );
        assert_eq!(light.len(), dark.len());
        assert_ne!(light, dark);
    }
}
