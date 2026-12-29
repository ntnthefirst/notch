//! A path that owns its subpaths, for geometry that is worked out per frame.

use crate::geometry::{Point, Step, Subpath};

/// Any number of subpaths, kept in two flat lists.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    spans: Vec<Span>,
    steps: Vec<Step>,
}

/// One subpath of a [`Path`]: its steps are those up to `end`, after the
/// steps of the subpath before it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    start: Point,
    end: usize,
    closed: bool,
}

impl Path {
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// Adds a subpath.
    pub fn push(&mut self, start: Point, steps: impl IntoIterator<Item = Step>, closed: bool) {
        self.steps.extend(steps);
        self.spans.push(Span {
            start,
            end: self.steps.len(),
            closed,
        });
    }

    /// Adds a subpath of straight lines through `points`. A point that
    /// repeats the one before it adds nothing, and fewer than two different
    /// points make no subpath.
    pub fn push_lines(&mut self, points: &[Point], closed: bool) {
        let Some(&start) = points.first() else {
            return;
        };
        let before = self.steps.len();
        let mut last = start;
        for &point in points {
            if point != last {
                self.steps.push(Step::Line(point));
                last = point;
            }
        }
        if self.steps.len() > before {
            self.spans.push(Span {
                start,
                end: self.steps.len(),
                closed,
            });
        }
    }

    /// Adds every subpath of `subpaths`, with each of its points moved by
    /// `place`.
    pub fn extend_placed(&mut self, subpaths: &[Subpath<'_>], place: impl Fn(Point) -> Point) {
        for subpath in subpaths {
            let steps = subpath.steps.iter().map(|step| match *step {
                Step::Line(end) => Step::Line(place(end)),
                Step::Curve(first, second, end) => {
                    Step::Curve(place(first), place(second), place(end))
                }
            });
            self.push(place(subpath.start), steps, subpath.closed);
        }
    }

    /// The subpaths, in the form the canvas draws.
    pub fn subpaths(&self) -> Vec<Subpath<'_>> {
        let mut from = 0;
        self.spans
            .iter()
            .map(|span| {
                let steps = self.steps.get(from..span.end).unwrap_or_default();
                from = span.end;
                Subpath {
                    start: span.start,
                    steps,
                    closed: span.closed,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subpaths_come_back_as_they_went_in() {
        let mut path = Path::default();
        assert!(path.is_empty());
        path.push_lines(&[Point::new(0.0, 0.0), Point::new(4.0, 0.0)], false);
        path.push(
            Point::new(1.0, 1.0),
            [
                Step::Line(Point::new(2.0, 1.0)),
                Step::Curve(
                    Point::new(3.0, 1.0),
                    Point::new(3.0, 2.0),
                    Point::new(2.0, 2.0),
                ),
            ],
            true,
        );
        let subpaths = path.subpaths();
        assert_eq!(subpaths.len(), 2);
        assert_eq!(subpaths[0].start, Point::new(0.0, 0.0));
        assert_eq!(subpaths[0].steps, [Step::Line(Point::new(4.0, 0.0))]);
        assert!(!subpaths[0].closed);
        assert_eq!(subpaths[1].steps.len(), 2);
        assert!(subpaths[1].closed);
    }

    #[test]
    fn a_single_point_is_no_line() {
        let mut path = Path::default();
        let point = Point::new(1.0, 1.0);
        path.push_lines(&[point], false);
        path.push_lines(&[point, point], false);
        path.push_lines(&[], false);
        assert!(path.is_empty());
    }

    #[test]
    fn repeated_points_are_skipped() {
        let (a, b) = (Point::new(0.0, 0.0), Point::new(4.0, 0.0));
        let mut path = Path::default();
        path.push_lines(&[a, a, b, b, a], true);
        let subpaths = path.subpaths();
        assert_eq!(subpaths[0].start, a);
        assert_eq!(subpaths[0].steps, [Step::Line(b), Step::Line(a)]);
    }

    #[test]
    fn placing_moves_every_point_of_every_step() {
        let steps = [
            Step::Line(Point::new(1.0, 0.0)),
            Step::Curve(
                Point::new(2.0, 0.0),
                Point::new(2.0, 1.0),
                Point::new(1.0, 1.0),
            ),
        ];
        let subpath = Subpath {
            start: Point::new(0.0, 0.0),
            steps: &steps,
            closed: true,
        };
        let mut path = Path::default();
        path.extend_placed(&[subpath], |point| {
            Point::new(point.x * 2.0, point.y + 10.0)
        });
        let placed = path.subpaths();
        assert_eq!(placed[0].start, Point::new(0.0, 10.0));
        assert_eq!(
            placed[0].steps,
            [
                Step::Line(Point::new(2.0, 10.0)),
                Step::Curve(
                    Point::new(4.0, 10.0),
                    Point::new(4.0, 11.0),
                    Point::new(2.0, 11.0)
                ),
            ]
        );
        assert!(placed[0].closed);
    }
}
