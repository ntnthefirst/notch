//! Saves every scene as PNG files, to be looked at.

use std::fs;
use std::io;
use std::path::Path;

use super::offscreen::Offscreen;
use super::scenes::{self, Backdrop};

/// Draws every variant of every scene and saves each as a PNG in `dir`,
/// which is created when needed. Returns the number of files written.
pub fn save_all(dir: &Path) -> io::Result<usize> {
    fs::create_dir_all(dir)?;
    let offscreen = Offscreen::new()?;
    let mut written = 0;
    for scene in scenes::all() {
        for variant in scene.variants() {
            let image = scene.render(&offscreen, &variant, Backdrop::Desk)?;
            fs::write(dir.join(scene.file_name(&variant)), image.png()?)?;
            written += 1;
        }
    }
    Ok(written)
}
