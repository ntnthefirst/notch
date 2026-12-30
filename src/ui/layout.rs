//! Dividing a rectangle: free space around, rows and columns with fixed and
//! flexible parts, grids, alignment, and whole pixels.
//!
//! Everything here is arithmetic on rectangles in DIPs. Nothing is kept
//! between calls and nothing asks for memory: a page computes its layout
//! anew for every frame, from the rectangle it is given.

use crate::geometry::{Rect, Size};
use crate::theme::kit::HAIRLINE_PX;

/// Free space inside each side of a rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Insets {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// The same space on every side.
    pub const fn all(space: f32) -> Self {
        Self::new(space, space, space, space)
    }

    /// `horizontal` left and right, `vertical` above and below.
    pub const fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self::new(horizontal, vertical, horizontal, vertical)
    }
}

impl Rect {
    /// The rectangle that is left inside the free space. It never turns
    /// inside out: with more space than room, nothing is left.
    pub fn inset(&self, insets: Insets) -> Self {
        let width = (self.width() - insets.left - insets.right).max(0.0);
        let height = (self.height() - insets.top - insets.bottom).max(0.0);
        Self::new(
            self.left() + insets.left,
            self.top() + insets.top,
            width,
            height,
        )
    }

    /// Cuts a strip of `width` off the left. Returns the strip and what is
    /// left after `gap` more.
    pub fn split_left(&self, width: f32, gap: f32) -> (Self, Self) {
        let [strip, rest] = row(*self, gap, [Track::Fixed(width), Track::Flex(1.0)]);
        (strip, rest)
    }

    /// Cuts a strip of `width` off the right. Returns what is left and the
    /// strip.
    pub fn split_right(&self, width: f32, gap: f32) -> (Self, Self) {
        let [rest, strip] = row(*self, gap, [Track::Flex(1.0), Track::Fixed(width)]);
        (rest, strip)
    }

    /// Cuts a strip of `height` off the top. Returns the strip and what is
    /// left after `gap` more.
    pub fn split_top(&self, height: f32, gap: f32) -> (Self, Self) {
        let [strip, rest] = column(*self, gap, [Track::Fixed(height), Track::Flex(1.0)]);
        (strip, rest)
    }

    /// Cuts a strip of `height` off the bottom. Returns what is left and
    /// the strip.
    pub fn split_bottom(&self, height: f32, gap: f32) -> (Self, Self) {
        let [rest, strip] = column(*self, gap, [Track::Flex(1.0), Track::Fixed(height)]);
        (rest, strip)
    }
}

/// One part of a row or a column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    /// Exactly this long.
    Fixed(f32),
    /// A share of what the fixed parts and the gaps leave over, in
    /// proportion to this weight.
    Flex(f32),
}

/// Lengths of `tracks` along a line of `length` with `gap` between them.
fn lengths<const N: usize>(length: f32, gap: f32, tracks: [Track; N]) -> [f32; N] {
    let gaps = gap * N.saturating_sub(1) as f32;
    let mut fixed = 0.0;
    let mut weight = 0.0;
    for track in tracks {
        match track {
            Track::Fixed(size) => fixed += size.max(0.0),
            Track::Flex(share) => weight += share.max(0.0),
        }
    }
    // Fixed parts keep their size, also when there is too little room;
    // then the flexible ones get nothing and the row runs over.
    let spare = (length - gaps - fixed).max(0.0);
    tracks.map(|track| match track {
        Track::Fixed(size) => size.max(0.0),
        Track::Flex(share) if weight > 0.0 => spare * share.max(0.0) / weight,
        Track::Flex(_) => 0.0,
    })
}

/// Divides `area` into parts side by side, left to right, each as high as
/// the area.
pub fn row<const N: usize>(area: Rect, gap: f32, tracks: [Track; N]) -> [Rect; N] {
    let mut x = area.left();
    lengths(area.width(), gap, tracks).map(|width| {
        let part = Rect::new(x, area.top(), width, area.height());
        x += width + gap;
        part
    })
}

/// Divides `area` into parts below each other, top to bottom, each as wide
/// as the area.
pub fn column<const N: usize>(area: Rect, gap: f32, tracks: [Track; N]) -> [Rect; N] {
    let mut y = area.top();
    lengths(area.height(), gap, tracks).map(|height| {
        let part = Rect::new(area.left(), y, area.width(), height);
        y += height + gap;
        part
    })
}

/// `count` equal parts side by side: the part at `index`.
pub fn equal_columns(area: Rect, gap: f32, count: usize, index: usize) -> Rect {
    Grid::new(area, count, 1, gap, 0.0).cell(index, 0)
}

/// Rows of `height` below each other from the top of `area`: the row at
/// `index`. A list uses this; the rows may run past the area.
pub fn stacked_row(area: Rect, height: f32, gap: f32, index: usize) -> Rect {
    let y = area.top() + index as f32 * (height + gap);
    Rect::new(area.left(), y, area.width(), height)
}

/// Equal cells in columns and rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    area: Rect,
    columns: usize,
    rows: usize,
    gap_x: f32,
    gap_y: f32,
}

impl Grid {
    pub fn new(area: Rect, columns: usize, rows: usize, gap_x: f32, gap_y: f32) -> Self {
        Self {
            area,
            columns: columns.max(1),
            rows: rows.max(1),
            gap_x,
            gap_y,
        }
    }

    /// Size of one cell.
    pub fn cell_size(&self) -> Size {
        let gaps_x = self.gap_x * (self.columns - 1) as f32;
        let gaps_y = self.gap_y * (self.rows - 1) as f32;
        Size::new(
            ((self.area.width() - gaps_x) / self.columns as f32).max(0.0),
            ((self.area.height() - gaps_y) / self.rows as f32).max(0.0),
        )
    }

    /// The cell in `column` and `row`, both counted from zero.
    pub fn cell(&self, column: usize, row: usize) -> Rect {
        self.span(column, row, 1, 1)
    }

    /// The rectangle over `columns` by `rows` cells from the cell in
    /// `column` and `row`, gaps between them included.
    pub fn span(&self, column: usize, row: usize, columns: usize, rows: usize) -> Rect {
        let cell = self.cell_size();
        let (columns, rows) = (columns.max(1) as f32, rows.max(1) as f32);
        Rect::new(
            self.area.left() + column as f32 * (cell.width + self.gap_x),
            self.area.top() + row as f32 * (cell.height + self.gap_y),
            cell.width * columns + self.gap_x * (columns - 1.0),
            cell.height * rows + self.gap_y * (rows - 1.0),
        )
    }
}

/// Where something smaller stands along one axis of the room it is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

impl Align {
    /// Where something of `length` starts in a room that starts at `from`
    /// and is `room` long.
    fn offset(self, from: f32, room: f32, length: f32) -> f32 {
        match self {
            Self::Start => from,
            Self::Center => from + (room - length) / 2.0,
            Self::End => from + room - length,
        }
    }
}

/// A rectangle of `size` placed in `within`.
pub fn place(size: Size, within: Rect, horizontal: Align, vertical: Align) -> Rect {
    Rect::new(
        horizontal.offset(within.left(), within.width(), size.width),
        vertical.offset(within.top(), within.height(), size.height),
        size.width,
        size.height,
    )
}

/// `value` DIPs moved to the nearest edge between two physical pixels at
/// `scale` pixels per DIP.
pub fn snap(value: f32, scale: f32) -> f32 {
    if scale > 0.0 && scale.is_finite() {
        (value * scale).round() / scale
    } else {
        value
    }
}

/// `rect` with every side on a pixel edge. Sides are snapped one by one,
/// so rectangles that touched before still touch, without a gap or an
/// overlap of a pixel.
pub fn snap_rect(rect: Rect, scale: f32) -> Rect {
    let left = snap(rect.left(), scale);
    let top = snap(rect.top(), scale);
    Rect::new(
        left,
        top,
        snap(rect.right(), scale) - left,
        snap(rect.bottom(), scale) - top,
    )
}

/// `pixels` physical pixels in DIPs at `scale`.
pub fn pixels(pixels: f32, scale: f32) -> f32 {
    if scale > 0.0 && scale.is_finite() {
        pixels / scale
    } else {
        pixels
    }
}

/// Thickness of a hairline in DIPs: exactly one physical pixel.
pub fn hairline(scale: f32) -> f32 {
    pixels(HAIRLINE_PX, scale)
}

#[cfg(test)]
mod tests;
