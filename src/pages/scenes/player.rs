//! The icon of a made-up player, for the tile on the corner of the
//! artwork: a light disc with a triangle left out of it. Real icons come
//! from the apps on this PC, and none of them belongs in an image.

use std::sync::Arc;

use crate::platform::bitmap::Pixels;

/// The disc, and the triangle in it, as shares of the side: how far the
/// triangle starts from the middle, how far its point is, and half its
/// height.
const DISC: f32 = 0.5;
const BACK: f32 = 0.13;
const POINT: f32 = 0.24;
const HALF_HEIGHT: f32 = 0.2;

/// The icon at `side` by `side` pixels.
pub(super) fn icon(side: u32) -> Arc<Pixels> {
    let side = side.max(1);
    let extent = side as f32;
    let mut bgra = Vec::with_capacity(side as usize * side as usize * 4);
    for row in 0..side {
        for column in 0..side {
            let at = |index: u32| (index as f32 + 0.5) / extent - 0.5;
            let (x, y) = (at(column), at(row));
            // How far inside each shape the pixel is, in pixels.
            let in_disc = (DISC - x.hypot(y)) * extent;
            let slope = HALF_HEIGHT * (POINT - x) / (POINT + BACK) - y.abs();
            let in_triangle = slope.min(x + BACK) * extent;
            let cover = |inside: f32| (inside + 0.5).clamp(0.0, 1.0);
            let shown = cover(in_disc) * (1.0 - cover(in_triangle));
            bgra.extend([(shown * 255.0).round() as u8; 4]);
        }
    }
    match Pixels::new(side, side, bgra) {
        Some(pixels) => Arc::new(pixels),
        None => panic!("an icon of {side} pixels is a picture"),
    }
}
