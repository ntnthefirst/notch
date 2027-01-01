//! The logo: the one-colour mark and the surfaces it is judged on.

use super::Color;

/// The mark on a dark taskbar.
pub const INK_ON_DARK: Color = Color::rgb(255, 255, 255);
/// The mark on a light taskbar. Not pure black: Windows draws its own tray
/// glyphs a shade softer, and the mark should sit among them.
pub const INK_ON_LIGHT: Color = Color::rgb(26, 26, 26);

/// Stands in for a dark taskbar or a dark Explorer window.
pub const DARK_SURFACE: Color = Color::rgb(32, 32, 32);
/// Stands in for a light taskbar or a light Explorer window.
pub const LIGHT_SURFACE: Color = Color::rgb(243, 243, 243);

/// Side of a small icon (tray, title bar) at 100%, in pixels.
pub const SMALL_ICON: u32 = 16;
/// Side of a large icon (Alt+Tab, dialogs) at 100%, in pixels.
pub const LARGE_ICON: u32 = 32;

/// How much of its ink the panel of the one-colour mark has.
pub const MARK_PANEL: f32 = 0.42;
/// How round its corners are: where the two handles of a curve lie, as a
/// part of the corner.
pub const MARK_CURVE: f32 = 0.8125;

/// A piece of the one-colour mark that hangs from its line, in pixels.
#[derive(Clone, Copy, Debug)]
pub struct Hanging {
    /// From the side of the mark to the side of the piece.
    pub inset: f32,
    pub bottom: f32,
    /// The corners below, and the way it widens where it meets the line.
    pub corner: f32,
    pub flare: f32,
}

const fn hanging(inset: f32, bottom: f32, corner: f32, flare: f32) -> Hanging {
    Hanging {
        inset,
        bottom,
        corner,
        flare,
    }
}

/// The one-colour mark drawn on the pixels of one size, as in the files
/// under `assets/logo/grid`.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub side: f32,
    /// Where the line from side to side starts and ends, from the top.
    pub line: (f32, f32),
    pub panel: Hanging,
    pub notch: Hanging,
}

/// The sizes it has a drawing for, smallest first.
pub const MARKS: [Mark; 6] = [
    Mark {
        side: 16.0,
        line: (4.0, 5.0),
        panel: hanging(1.0, 12.0, 3.75, 0.0),
        notch: hanging(5.0, 8.0, 1.5, 0.0),
    },
    Mark {
        side: 20.0,
        line: (5.0, 6.0),
        panel: hanging(1.0, 15.0, 4.875, 0.0),
        notch: hanging(6.0, 9.0, 1.875, 0.0),
    },
    Mark {
        side: 24.0,
        line: (6.0, 8.0),
        panel: hanging(2.0, 18.0, 5.0, 0.75),
        notch: hanging(7.0, 12.0, 2.0, 0.75),
    },
    Mark {
        side: 32.0,
        line: (8.0, 10.0),
        panel: hanging(2.0, 23.0, 6.5, 1.5),
        notch: hanging(10.0, 15.0, 2.5, 1.5),
    },
    Mark {
        side: 40.0,
        line: (10.0, 12.0),
        panel: hanging(3.0, 29.0, 8.5, 1.5),
        notch: hanging(13.0, 18.0, 3.0, 1.5),
    },
    Mark {
        side: 48.0,
        line: (12.0, 15.0),
        panel: hanging(3.0, 35.0, 10.0, 2.25),
        notch: hanging(15.0, 23.0, 4.0, 2.25),
    },
];

/// The drawing for a mark of `side` pixels: the largest that fits.
pub fn mark(side: f32) -> &'static Mark {
    let fits = MARKS.iter().rev().find(|mark| mark.side <= side + 0.5);
    fits.unwrap_or(&MARKS[0])
}
