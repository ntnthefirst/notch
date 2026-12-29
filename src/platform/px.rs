//! Positions and sizes in physical pixels, the unit Windows places windows
//! and reports the cursor in. Plain data: nothing here calls Windows.
//!
//! The desktop spans every monitor. Its origin is the top-left corner of the
//! primary one, so a monitor to the left of it or above it has negative
//! coordinates.

/// A pixel on the desktop, or in a window when measured from its corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PxPoint {
    pub x: i32,
    pub y: i32,
}

impl PxPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// A width and a height in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PxSize {
    pub width: i32,
    pub height: i32,
}

impl PxSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// A rectangle of pixels. `right` and `bottom` are just outside it, as in a
/// Windows `RECT`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PxRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PxRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// The rectangle of `size` whose top-left corner is `origin`.
    pub const fn at(origin: PxPoint, size: PxSize) -> Self {
        Self::new(
            origin.x,
            origin.y,
            origin.x.saturating_add(size.width),
            origin.y.saturating_add(size.height),
        )
    }

    pub const fn origin(&self) -> PxPoint {
        PxPoint::new(self.left, self.top)
    }

    pub const fn size(&self) -> PxSize {
        PxSize::new(self.width(), self.height())
    }

    pub const fn width(&self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    pub const fn height(&self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    pub const fn contains(&self, point: PxPoint) -> bool {
        point.x >= self.left && point.x < self.right && point.y >= self.top && point.y < self.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_knows_its_corner_and_size() {
        let rect = PxRect::at(PxPoint::new(-1920, -200), PxSize::new(800, 224));
        assert_eq!(rect, PxRect::new(-1920, -200, -1120, 24));
        assert_eq!(rect.origin(), PxPoint::new(-1920, -200));
        assert_eq!(rect.size(), PxSize::new(800, 224));
    }

    #[test]
    fn the_right_and_bottom_edges_are_outside() {
        let rect = PxRect::new(10, 20, 30, 40);
        assert!(rect.contains(PxPoint::new(10, 20)));
        assert!(rect.contains(PxPoint::new(29, 39)));
        assert!(!rect.contains(PxPoint::new(30, 39)));
        assert!(!rect.contains(PxPoint::new(29, 40)));
        assert!(!rect.contains(PxPoint::new(9, 20)));
    }

    #[test]
    fn sizes_far_out_of_range_do_not_overflow() {
        let rect = PxRect::at(PxPoint::new(i32::MAX, 0), PxSize::new(10, 10));
        assert_eq!(rect.right, i32::MAX);
        assert_eq!(PxRect::new(i32::MAX, 0, i32::MIN, 0).width(), i32::MIN);
    }
}
