//! What layout and hit-testing ask of a rectangle.

use super::{Point, Rect, Size};

impl Rect {
    /// A rectangle that holds nothing, for an element that is not shown.
    pub const EMPTY: Self = Self::new(0.0, 0.0, 0.0, 0.0);

    pub const fn left(&self) -> f32 {
        self.origin.x
    }

    pub const fn top(&self) -> f32 {
        self.origin.y
    }

    /// The x just past the right side.
    pub const fn right(&self) -> f32 {
        self.origin.x + self.size.width
    }

    /// The y just past the bottom side.
    pub const fn bottom(&self) -> f32 {
        self.origin.y + self.size.height
    }

    pub const fn width(&self) -> f32 {
        self.size.width
    }

    pub const fn height(&self) -> f32 {
        self.size.height
    }

    /// Whether the rectangle covers no area at all.
    pub fn is_empty(&self) -> bool {
        // Written so that a size that is not a number counts as empty too.
        !(self.size.width > 0.0 && self.size.height > 0.0)
    }

    /// Whether `point` lies inside. The left and top sides belong to the
    /// rectangle and the right and bottom sides do not, so two rectangles
    /// side by side never both hold the same point.
    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.left()
            && point.x < self.right()
            && point.y >= self.top()
            && point.y < self.bottom()
    }

    /// The same rectangle moved by `dx` and `dy`.
    pub const fn moved(&self, dx: f32, dy: f32) -> Self {
        Self::new(
            self.origin.x + dx,
            self.origin.y + dy,
            self.size.width,
            self.size.height,
        )
    }

    /// The part both rectangles cover, or [`Rect::EMPTY`] when they do not
    /// touch.
    pub fn intersection(&self, other: &Self) -> Self {
        let left = self.left().max(other.left());
        let top = self.top().max(other.top());
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right > left && bottom > top {
            Self::new(left, top, right - left, bottom - top)
        } else {
            Self::EMPTY
        }
    }

    /// The smallest rectangle around both.
    pub fn union(&self, other: &Self) -> Self {
        let left = self.left().min(other.left());
        let top = self.top().min(other.top());
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Self::new(left, top, right - left, bottom - top)
    }

    /// The rectangle grown by `by` on every side; shrunk when `by` is
    /// negative, never to less than nothing.
    pub fn grown(&self, by: f32) -> Self {
        let width = (self.size.width + 2.0 * by).max(0.0);
        let height = (self.size.height + 2.0 * by).max(0.0);
        let center = self.center();
        Self::new(
            center.x - width / 2.0,
            center.y - height / 2.0,
            width,
            height,
        )
    }

    /// A rectangle of `size` with the same centre as this one.
    pub fn centered(&self, size: Size) -> Self {
        let center = self.center();
        Self::new(
            center.x - size.width / 2.0,
            center.y - size.height / 2.0,
            size.width,
            size.height,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECT: Rect = Rect::new(10.0, 20.0, 30.0, 40.0);

    #[test]
    fn the_sides_follow_from_origin_and_size() {
        assert_eq!((RECT.left(), RECT.top()), (10.0, 20.0));
        assert_eq!((RECT.right(), RECT.bottom()), (40.0, 60.0));
        assert_eq!((RECT.width(), RECT.height()), (30.0, 40.0));
    }

    #[test]
    fn the_right_and_bottom_sides_are_outside() {
        assert!(RECT.contains(Point::new(10.0, 20.0)));
        assert!(RECT.contains(Point::new(39.9, 59.9)));
        assert!(!RECT.contains(Point::new(40.0, 30.0)));
        assert!(!RECT.contains(Point::new(20.0, 60.0)));
        assert!(!RECT.contains(Point::new(9.9, 30.0)));
    }

    #[test]
    fn nothing_is_inside_an_empty_rectangle() {
        assert!(Rect::EMPTY.is_empty());
        assert!(!Rect::EMPTY.contains(Point::new(0.0, 0.0)));
        assert!(Rect::new(0.0, 0.0, f32::NAN, 4.0).is_empty());
        assert!(Rect::new(0.0, 0.0, -1.0, 4.0).is_empty());
        assert!(!RECT.is_empty());
    }

    #[test]
    fn rectangles_that_overlap_share_their_overlap() {
        let other = Rect::new(30.0, 10.0, 30.0, 30.0);
        assert_eq!(RECT.intersection(&other), Rect::new(30.0, 20.0, 10.0, 20.0));
        assert_eq!(other.intersection(&RECT), RECT.intersection(&other));
    }

    #[test]
    fn the_union_holds_both() {
        let other = Rect::new(30.0, 10.0, 30.0, 30.0);
        assert_eq!(RECT.union(&other), Rect::new(10.0, 10.0, 50.0, 50.0));
        assert_eq!(other.union(&RECT), RECT.union(&other));
        assert_eq!(RECT.union(&RECT), RECT);
    }

    #[test]
    fn rectangles_that_only_touch_share_nothing() {
        let beside = Rect::new(40.0, 20.0, 10.0, 10.0);
        assert_eq!(RECT.intersection(&beside), Rect::EMPTY);
        let far = Rect::new(100.0, 100.0, 5.0, 5.0);
        assert_eq!(RECT.intersection(&far), Rect::EMPTY);
    }

    #[test]
    fn growing_keeps_the_centre_and_never_turns_inside_out() {
        assert_eq!(RECT.grown(2.0), Rect::new(8.0, 18.0, 34.0, 44.0));
        assert_eq!(RECT.grown(-5.0), Rect::new(15.0, 25.0, 20.0, 30.0));
        let gone = RECT.grown(-100.0);
        assert!(gone.is_empty());
        assert_eq!(gone.center(), RECT.center());
    }

    #[test]
    fn moving_and_centring_keep_the_size() {
        assert_eq!(RECT.moved(-10.0, 5.0), Rect::new(0.0, 25.0, 30.0, 40.0));
        let inner = RECT.centered(Size::new(10.0, 10.0));
        assert_eq!(inner, Rect::new(20.0, 35.0, 10.0, 10.0));
    }
}
