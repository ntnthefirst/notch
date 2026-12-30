//! The generated pictures of the sample data: their sizes and colours.
//!
//! The scenes are drawn with made-up content. Its album covers, camera
//! picture and thumbnails are painted in code, so no real picture is ever
//! part of an image that leaves this PC.

use super::Color;

/// Side of an album cover, in pixels.
pub const COVER_SIDE: u32 = 128;
/// The picture that stands in for a camera, in pixels: 16 by 9.
pub const CAMERA_WIDTH: u32 = 192;
pub const CAMERA_HEIGHT: u32 = 108;
/// Side of the thumbnail of a file, in pixels.
pub const THUMBNAIL_SIDE: u32 = 96;
/// A copied picture, in pixels.
pub const CLIPPING_WIDTH: u32 = 160;
pub const CLIPPING_HEIGHT: u32 = 100;

/// How far the grain lifts or lowers a pixel, out of 1. Enough to break up
/// the bands of a gradient, too little to be seen as dots.
pub const GRAIN: f32 = 0.018;
/// Width of the soft edge of a painted shape, as a part of the picture.
pub const SOFT_EDGE: f32 = 0.012;

/// Most memory all pictures of all samples together may take.
pub const PIXEL_BUDGET_BYTES: usize = 2 * 1024 * 1024;

/// The colours of one picture, from darkest to lightest, then an accent.
pub type Paints = [Color; 4];

/// The paints of each album cover.
pub const COVER_PAINTS: [Paints; 5] = [
    // Warm dusk.
    [
        Color::rgb(38, 24, 66),
        Color::rgb(196, 78, 98),
        Color::rgb(250, 176, 110),
        Color::rgb(255, 232, 170),
    ],
    // Deep sea.
    [
        Color::rgb(8, 22, 44),
        Color::rgb(18, 84, 122),
        Color::rgb(64, 176, 190),
        Color::rgb(214, 246, 226),
    ],
    // Moss and sand.
    [
        Color::rgb(28, 44, 38),
        Color::rgb(74, 112, 86),
        Color::rgb(190, 186, 132),
        Color::rgb(240, 226, 190),
    ],
    // Paper and ink.
    [
        Color::rgb(30, 32, 48),
        Color::rgb(226, 88, 62),
        Color::rgb(238, 198, 92),
        Color::rgb(244, 238, 224),
    ],
    // Night lights.
    [
        Color::rgb(14, 12, 28),
        Color::rgb(92, 60, 180),
        Color::rgb(236, 92, 160),
        Color::rgb(72, 200, 236),
    ],
];

/// A quiet room, for the picture that stands in for a camera.
pub const ROOM: Paints = [
    Color::rgb(34, 38, 48),
    Color::rgb(74, 82, 98),
    Color::rgb(150, 160, 172),
    Color::rgb(238, 214, 170),
];

/// Paper, ink and one colour, for pictures of pages and windows.
pub const PAPER: Paints = [
    Color::rgb(52, 58, 70),
    Color::rgb(170, 176, 188),
    Color::rgb(246, 246, 242),
    Color::rgb(66, 132, 244),
];
