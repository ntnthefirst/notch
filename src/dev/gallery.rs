//! Saves every scene as PNG files, to be looked at.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use super::offscreen::Offscreen;
use super::scenes::{self, Backdrop};

/// How many threads draw at most. Enough to be done in a fraction of the
/// time, and few enough to leave the PC to whoever is working on it.
const THREADS: usize = 4;

/// Draws every variant of every scene and saves each as a PNG in `dir`,
/// which is created when needed. Returns the number of files written.
pub fn save_all(dir: &Path) -> io::Result<usize> {
    fs::create_dir_all(dir)?;
    let images: Vec<_> = scenes::all()
        .flat_map(|scene| scene.variants().into_iter().map(move |one| (scene, one)))
        .collect();
    let next = AtomicUsize::new(0);
    let draw = || -> io::Result<()> {
        let offscreen = Offscreen::new()?;
        while let Some((scene, variant)) = images.get(next.fetch_add(1, Ordering::Relaxed)) {
            let image = scene.render(&offscreen, variant, Backdrop::Desk)?;
            fs::write(dir.join(scene.file_name(variant)), image.png()?)?;
        }
        Ok(())
    };
    let processors = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        let threads: Vec<_> = (0..THREADS.min(processors))
            .map(|_| scope.spawn(draw))
            .collect();
        threads.into_iter().try_for_each(|thread| {
            let drawn = thread.join();
            drawn.unwrap_or_else(|_| Err(io::Error::other("a scene could not be drawn")))
        })
    })?;
    Ok(images.len())
}
