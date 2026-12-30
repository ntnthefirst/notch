//! Marks as glyphs: the path data that the build makes from
//! `assets/appicons`, and where a glyph goes on a tile.
//!
//! A glyph is only ever moved and scaled evenly. These are the marks of
//! other companies, and a mark must not be distorted.

use crate::geometry::{Point, Step};
use crate::render::{Figure, FillRule};
use crate::theme::appicons as tokens;

/// One shape in one colour.
#[derive(Debug, PartialEq)]
pub struct Glyph {
    /// The name of the file it was made from, without the ending.
    pub name: &'static str,
    pub figures: &'static [Figure<'static>],
    pub rule: FillRule,
    /// The box the shape fills, in the units of its file.
    pub bounds: Bounds,
    /// The area inside the outline of the shape: what a band stretched
    /// around it would enclose. In the same units.
    pub area: f32,
    /// The middle of that outline: the point it would balance on.
    pub centre: Point,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Bounds {
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    /// The longer of the two sides.
    pub fn extent(&self) -> f32 {
        self.width().max(self.height())
    }
}

// The numbers in the path data are whatever the source of a shape wrote.
// Some come with many digits, and one may happen to look like a constant
// of mathematics.
#[allow(clippy::approx_constant, clippy::excessive_precision)]
mod data {
    use super::{Bounds, Figure, FillRule, Glyph, Point, Step};

    include!(concat!(env!("OUT_DIR"), "/appicons.rs"));
}

pub use data::{ALL, GITHUB};

/// Where a glyph goes: its own coordinates are scaled, then moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub scale: f32,
    /// Where the origin of the glyph's own coordinates lands.
    pub origin: Point,
}

impl Fit {
    pub fn point(&self, point: Point) -> Point {
        Point::new(
            self.origin.x + point.x * self.scale,
            self.origin.y + point.y * self.scale,
        )
    }

    pub fn step(&self, step: &Step) -> Step {
        match *step {
            Step::Line(end) => Step::Line(self.point(end)),
            Step::Curve(first, second, end) => {
                Step::Curve(self.point(first), self.point(second), self.point(end))
            }
        }
    }
}

/// The share of its box that a disc fills.
const DISC: f32 = std::f32::consts::FRAC_PI_4;

impl Glyph {
    /// How large the glyph is drawn on a tile with this side: the longer
    /// side of its box.
    ///
    /// The eye takes the size of a shape from its outline. A square looks
    /// larger than a disc of the same width, as its corners add to it. So
    /// a round glyph gets the full share of the tile, and one whose
    /// outline fills more of its box is drawn smaller, until its outline
    /// encloses as much as that of the round one.
    pub fn extent_on(&self, side: f32) -> f32 {
        let fill = self.area / self.bounds.extent().powi(2);
        // A glyph that fills less than a disc is not drawn any larger:
        // the clear space around it has to stay.
        side * tokens::GLYPH_SHARE * (DISC / fill.max(DISC)).sqrt()
    }

    /// Puts the glyph on a square tile whose top left corner is at
    /// `corner`, drawn so that the longer side of its box is `extent`.
    ///
    /// The middle of its outline goes to the middle of the tile, which is
    /// not always the middle of its box. The box never leaves the square
    /// of `extent` in the middle of the tile, though, so the free space
    /// around the glyph is what the size promises.
    pub fn fit(&self, corner: Point, side: f32, extent: f32) -> Fit {
        let bounds = self.bounds;
        let scale = extent / bounds.extent();
        let box_centre = Point::new(
            (bounds.left + bounds.right) / 2.0,
            (bounds.top + bounds.bottom) / 2.0,
        );
        let room_x = (bounds.extent() - bounds.width()) / 2.0;
        let room_y = (bounds.extent() - bounds.height()) / 2.0;
        let centre_x = box_centre.x + (self.centre.x - box_centre.x).clamp(-room_x, room_x);
        let centre_y = box_centre.y + (self.centre.y - box_centre.y).clamp(-room_y, room_y);
        Fit {
            scale,
            origin: Point::new(
                corner.x + side / 2.0 - centre_x * scale,
                corner.y + side / 2.0 - centre_y * scale,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// Every coordinate of a glyph.
    fn points(glyph: &Glyph) -> Vec<Point> {
        let mut points = Vec::new();
        for figure in glyph.figures {
            points.push(figure.start);
            for step in figure.steps {
                match *step {
                    Step::Line(end) => points.push(end),
                    Step::Curve(first, second, end) => points.extend([first, second, end]),
                }
            }
        }
        points
    }

    #[test]
    fn the_build_wrote_every_glyph_once_under_a_plain_name() {
        let mut names = HashSet::new();
        for glyph in ALL {
            assert!(names.insert(glyph.name), "{} is there twice", glyph.name);
            assert!(
                glyph
                    .name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            );
        }
        assert!(names.contains("github"));
    }

    #[test]
    fn every_glyph_is_a_shape_with_finite_numbers() {
        for glyph in ALL {
            assert!(!glyph.figures.is_empty(), "{}", glyph.name);
            for figure in glyph.figures {
                assert!(!figure.steps.is_empty(), "{}", glyph.name);
            }
            for point in points(glyph) {
                assert!(point.x.is_finite() && point.y.is_finite(), "{}", glyph.name);
            }
        }
    }

    #[test]
    fn the_measured_box_holds_the_ends_of_every_step() {
        for glyph in ALL {
            let bounds = glyph.bounds;
            assert!(bounds.width() > 0.0 && bounds.height() > 0.0);
            for figure in glyph.figures {
                let ends = figure.steps.iter().map(Step::end);
                for point in ends.chain([figure.start]) {
                    let inside = (bounds.left..=bounds.right).contains(&point.x)
                        && (bounds.top..=bounds.bottom).contains(&point.y);
                    assert!(inside, "{}: {point:?} outside {bounds:?}", glyph.name);
                }
            }
        }
    }

    #[test]
    fn the_outline_fits_in_the_box_and_its_middle_lies_inside() {
        for glyph in ALL {
            let bounds = glyph.bounds;
            let area = bounds.width() * bounds.height();
            assert!(
                glyph.area > 0.0 && glyph.area <= area + 1e-3,
                "{}",
                glyph.name
            );
            assert!((bounds.left..=bounds.right).contains(&glyph.centre.x));
            assert!((bounds.top..=bounds.bottom).contains(&glyph.centre.y));
        }
    }

    #[test]
    fn the_mark_of_github_measures_what_it_is() {
        // A disc of 24 across that is open at the bottom, whatever is cut
        // out of it.
        let disc = std::f32::consts::PI * 144.0;
        assert_eq!(GITHUB.bounds.extent(), 24.0);
        assert!(
            GITHUB.area < disc && GITHUB.area > 0.95 * disc,
            "{}",
            GITHUB.area
        );
        assert!((GITHUB.centre.x - 12.0).abs() < 0.01);
        // The middle of the disc lies a little below the middle of its
        // box, and so does its weight.
        let box_middle = (GITHUB.bounds.top + GITHUB.bounds.bottom) / 2.0;
        assert!(GITHUB.centre.y > box_middle && GITHUB.centre.y < 12.297);
    }

    /// A glyph without figures, to try sizes with.
    fn sample(bounds: Bounds, area: f32, centre: Point) -> Glyph {
        Glyph {
            name: "sample",
            figures: &[],
            rule: FillRule::NonZero,
            bounds,
            area,
            centre,
        }
    }

    const SQUARE: Bounds = Bounds {
        left: 0.0,
        top: 0.0,
        right: 24.0,
        bottom: 24.0,
    };

    #[test]
    fn a_round_glyph_takes_the_full_share_and_a_fuller_one_is_drawn_smaller() {
        let middle = Point::new(12.0, 12.0);
        let disc = sample(SQUARE, 576.0 * DISC, middle).extent_on(100.0);
        let square = sample(SQUARE, 576.0, middle).extent_on(100.0);
        assert!((disc - 100.0 * tokens::GLYPH_SHARE).abs() < 1e-3);
        assert!(square < disc);
        // Both outlines then enclose the same area.
        assert!((square * square - disc * disc * DISC).abs() < 1e-2);
    }

    #[test]
    fn a_sparse_glyph_is_not_drawn_larger_than_a_round_one() {
        let middle = Point::new(12.0, 12.0);
        let disc = sample(SQUARE, 576.0 * DISC, middle).extent_on(100.0);
        let sliver = sample(SQUARE, 576.0 * 0.2, middle).extent_on(100.0);
        assert_eq!(sliver, disc);
    }

    #[test]
    fn no_glyph_takes_more_than_its_share_of_the_tile() {
        for glyph in ALL {
            for side in [16.0, 20.0, 32.0, 44.0, 96.0] {
                let extent = glyph.extent_on(side);
                assert!(extent <= side * tokens::GLYPH_SHARE + 1e-3);
                assert!(extent >= side * tokens::GLYPH_SHARE * 0.8, "{}", glyph.name);
            }
        }
    }

    #[test]
    fn the_size_follows_the_side_of_the_tile() {
        let small = GITHUB.extent_on(20.0);
        let large = GITHUB.extent_on(40.0);
        assert!((large - 2.0 * small).abs() < 1e-3);
    }

    /// The box of a glyph as it lands on a tile of 32 at (10, 20).
    fn placed(glyph: &Glyph, extent: f32) -> (Point, Point) {
        let fit = glyph.fit(Point::new(10.0, 20.0), 32.0, extent);
        let bounds = glyph.bounds;
        (
            fit.point(Point::new(bounds.left, bounds.top)),
            fit.point(Point::new(bounds.right, bounds.bottom)),
        )
    }

    #[test]
    fn a_glyph_keeps_its_proportions_and_gets_the_size_asked_for() {
        for glyph in ALL {
            let (top_left, bottom_right) = placed(glyph, 14.0);
            let (width, height) = (bottom_right.x - top_left.x, bottom_right.y - top_left.y);
            // One scale for both directions: the shape is never stretched.
            let own = glyph.bounds.width() / glyph.bounds.height();
            assert!((width / height - own).abs() < 1e-3, "{}", glyph.name);
            assert!((width.max(height) - 14.0).abs() < 1e-3, "{}", glyph.name);
        }
    }

    #[test]
    fn the_middle_of_the_outline_goes_to_the_middle_of_the_tile() {
        // Its weight is left of the middle of its box, and its box is
        // lower than wide, so there is room to move it down but not
        // sideways.
        let bounds = Bounds {
            left: 0.0,
            top: 0.0,
            right: 24.0,
            bottom: 20.0,
        };
        let glyph = sample(bounds, 300.0, Point::new(9.0, 11.0));
        let fit = glyph.fit(Point::new(0.0, 0.0), 48.0, 24.0);
        assert_eq!(fit.scale, 1.0);
        // Down by one: the balance point lands on the middle row.
        assert_eq!(fit.point(Point::new(0.0, 11.0)).y, 24.0);
        // Sideways the box already fills the square: it stays centred.
        assert_eq!(fit.point(Point::new(12.0, 0.0)).x, 24.0);
    }

    #[test]
    fn the_box_never_leaves_the_square_in_the_middle_of_the_tile() {
        let lopsided = sample(
            Bounds {
                left: 0.0,
                top: 0.0,
                right: 24.0,
                bottom: 20.0,
            },
            300.0,
            Point::new(3.0, 19.0),
        );
        for glyph in ALL.iter().copied().chain([&lopsided]) {
            let extent = glyph.extent_on(32.0);
            let (top_left, bottom_right) = placed(glyph, extent);
            let (near, far) = (16.0 - extent / 2.0, 16.0 + extent / 2.0);
            assert!(top_left.x >= 10.0 + near - 1e-3 && bottom_right.x <= 10.0 + far + 1e-3);
            assert!(top_left.y >= 20.0 + near - 1e-3 && bottom_right.y <= 20.0 + far + 1e-3);
        }
    }
}
