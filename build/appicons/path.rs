//! The path data of an SVG `d` attribute, read into closed outlines made of
//! straight lines and cubic curves, which is all the app draws.
//!
//! Every command of path data is read: `M L H V C S Q T A Z` and their
//! relative forms. The marks of other companies arrive in whatever form
//! their source wrote them, and they are never edited to suit a reader.

use super::arc::{Arc, arc_steps};
use super::reader::Reader;
use crate::geometry::{Point, Step};

/// One closed outline: it starts at `start`, follows `steps` and closes
/// with a straight line back to `start`.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub start: Point,
    pub steps: Vec<Step>,
}

/// Reads path data. Outlines that are left open are closed, as filling
/// does.
pub fn parse(d: &str) -> Result<Vec<Outline>, String> {
    let mut reader = Reader::new(d);
    let mut pen = Pen::default();
    while let Some(first) = reader.command()? {
        let mut command = first;
        loop {
            command = pen.apply(command, &mut reader)?;
            if !reader.at_number() {
                break;
            }
        }
    }
    Ok(pen.finish())
}

/// Draws the outlines as the commands come in.
#[derive(Default)]
struct Pen {
    done: Vec<Outline>,
    open: Option<Outline>,
    at: Option<Point>,
    /// The last control point of the curve just drawn, when it was a cubic
    /// one. `S` mirrors it.
    cubic: Option<Point>,
    /// The same for a quadratic curve and `T`.
    quadratic: Option<Point>,
}

impl Pen {
    /// Applies one command with its numbers. Returns the command that more
    /// numbers after it stand for.
    fn apply(&mut self, command: char, reader: &mut Reader<'_>) -> Result<char, String> {
        let relative = command.is_ascii_lowercase();
        let letter = command.to_ascii_uppercase();
        let (cubic, quadratic) = (self.cubic.take(), self.quadratic.take());
        match letter {
            'M' => {
                let start = self.point(reader, relative)?;
                self.begin(start);
                return Ok(if relative { 'l' } else { 'L' });
            }
            'Z' => {
                // Whatever is drawn next without a new `M` starts where
                // this outline started.
                let start = self.outline()?.start;
                self.begin(start);
                if reader.at_number() {
                    return Err("numbers after Z in path data".to_owned());
                }
            }
            'L' => {
                let end = self.point(reader, relative)?;
                self.step(Step::Line(end))?;
            }
            'H' => {
                let at = self.here()?;
                let x = reader.number()? + if relative { at.x } else { 0.0 };
                self.step(Step::Line(Point::new(x, at.y)))?;
            }
            'V' => {
                let at = self.here()?;
                let y = reader.number()? + if relative { at.y } else { 0.0 };
                self.step(Step::Line(Point::new(at.x, y)))?;
            }
            'C' => {
                let first = self.point(reader, relative)?;
                self.cubic_to(first, reader, relative)?;
            }
            'S' => {
                let first = self.mirrored(cubic)?;
                self.cubic_to(first, reader, relative)?;
            }
            'Q' => {
                let control = self.point(reader, relative)?;
                self.quadratic_to(control, reader, relative)?;
            }
            'T' => {
                let control = self.mirrored(quadratic)?;
                self.quadratic_to(control, reader, relative)?;
            }
            'A' => self.arc(reader, relative)?,
            other => return Err(format!("path command {other} is not known")),
        }
        Ok(command)
    }

    /// A cubic curve whose first control point is known already.
    fn cubic_to(
        &mut self,
        first: Point,
        reader: &mut Reader<'_>,
        relative: bool,
    ) -> Result<(), String> {
        let second = self.point(reader, relative)?;
        let end = self.point(reader, relative)?;
        self.step(Step::Curve(first, second, end))?;
        self.cubic = Some(second);
        Ok(())
    }

    /// A quadratic curve, drawn as the cubic one that follows it exactly.
    fn quadratic_to(
        &mut self,
        control: Point,
        reader: &mut Reader<'_>,
        relative: bool,
    ) -> Result<(), String> {
        let from = self.here()?;
        let end = self.point(reader, relative)?;
        self.step(Step::Curve(
            towards(from, control),
            towards(end, control),
            end,
        ))?;
        self.quadratic = Some(control);
        Ok(())
    }

    fn arc(&mut self, reader: &mut Reader<'_>, relative: bool) -> Result<(), String> {
        let arc = Arc {
            from: self.here()?,
            rx: reader.number()?,
            ry: reader.number()?,
            rotation: reader.number()?,
            large: reader.flag()?,
            sweep: reader.flag()?,
            to: self.point(reader, relative)?,
        };
        for step in arc_steps(&arc) {
            self.step(step)?;
        }
        Ok(())
    }

    fn here(&self) -> Result<Point, String> {
        self.at
            .ok_or_else(|| "path data must start with M".to_owned())
    }

    fn point(&self, reader: &mut Reader<'_>, relative: bool) -> Result<Point, String> {
        let x = reader.number()?;
        let y = reader.number()?;
        if relative {
            // The very first `m` of a path counts from the origin.
            let at = self.at.unwrap_or(Point::new(0.0, 0.0));
            Ok(Point::new(at.x + x, at.y + y))
        } else {
            Ok(Point::new(x, y))
        }
    }

    /// The control point a smooth curve starts with: the last one of the
    /// curve before it, seen from the other side of the current point.
    /// After anything but a curve of the same kind it is the current point.
    fn mirrored(&self, last: Option<Point>) -> Result<Point, String> {
        let at = self.here()?;
        Ok(match last {
            Some(control) => Point::new(2.0 * at.x - control.x, 2.0 * at.y - control.y),
            None => at,
        })
    }

    fn begin(&mut self, start: Point) {
        self.done.extend(self.open.take());
        self.open = Some(Outline {
            start,
            steps: Vec::new(),
        });
        self.at = Some(start);
    }

    fn outline(&mut self) -> Result<&mut Outline, String> {
        self.open
            .as_mut()
            .ok_or_else(|| "path data must start with M".to_owned())
    }

    fn step(&mut self, step: Step) -> Result<(), String> {
        self.outline()?.steps.push(step);
        self.at = Some(step.end());
        Ok(())
    }

    /// The outlines that enclose something.
    fn finish(mut self) -> Vec<Outline> {
        self.done.extend(self.open.take());
        self.done.retain(|outline| !outline.steps.is_empty());
        self.done
    }
}

/// The point two thirds of the way from `from` to `control`: where the
/// control points of a cubic curve lie that follows a quadratic one
/// exactly.
fn towards(from: Point, control: Point) -> Point {
    Point::new(
        from.x + (control.x - from.x) * 2.0 / 3.0,
        from.y + (control.y - from.y) * 2.0 / 3.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    fn close(a: Point, b: Point) -> bool {
        (a.x - b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4
    }

    #[test]
    fn lines_in_every_form_make_one_outline() {
        let outlines = parse("M1 2L5 2l0 4H3v-1z").unwrap();
        assert_eq!(
            outlines,
            [Outline {
                start: p(1.0, 2.0),
                steps: vec![
                    Step::Line(p(5.0, 2.0)),
                    Step::Line(p(5.0, 6.0)),
                    Step::Line(p(3.0, 6.0)),
                    Step::Line(p(3.0, 5.0)),
                ],
            }]
        );
    }

    #[test]
    fn numbers_may_stand_right_against_each_other() {
        let outlines = parse("M.5.5l1-2 .25.75z").unwrap();
        assert_eq!(
            outlines[0].steps,
            [Step::Line(p(1.5, -1.5)), Step::Line(p(1.75, -0.75))]
        );
    }

    #[test]
    fn pairs_after_a_move_are_lines() {
        let outlines = parse("m1 1 2 0 0 2").unwrap();
        assert_eq!(outlines[0].start, p(1.0, 1.0));
        assert_eq!(
            outlines[0].steps,
            [Step::Line(p(3.0, 1.0)), Step::Line(p(3.0, 3.0))]
        );
    }

    #[test]
    fn a_smooth_curve_mirrors_the_control_point_before_it() {
        let outlines = parse("M0 0C0 4 4 8 8 8s8-4 8-8").unwrap();
        assert_eq!(
            outlines[0].steps,
            [
                Step::Curve(p(0.0, 4.0), p(4.0, 8.0), p(8.0, 8.0)),
                Step::Curve(p(12.0, 8.0), p(16.0, 4.0), p(16.0, 0.0)),
            ]
        );
    }

    #[test]
    fn a_smooth_curve_after_a_line_starts_at_the_current_point() {
        let outlines = parse("M0 0L4 0S8 4 8 8").unwrap();
        assert_eq!(
            outlines[0].steps[1],
            Step::Curve(p(4.0, 0.0), p(8.0, 4.0), p(8.0, 8.0))
        );
    }

    #[test]
    fn quadratic_curves_become_cubic_ones_through_the_same_points() {
        let outlines = parse("M0 0Q6 0 6 6T12 12").unwrap();
        let Step::Curve(first, second, end) = outlines[0].steps[0] else {
            panic!("not a curve");
        };
        assert!(close(first, p(4.0, 0.0)) && close(second, p(6.0, 2.0)));
        assert_eq!(end, p(6.0, 6.0));
        // The second one mirrors the control point (6, 0) to (6, 12).
        let Step::Curve(first, second, end) = outlines[0].steps[1] else {
            panic!("not a curve");
        };
        assert!(close(first, p(6.0, 10.0)) && close(second, p(8.0, 12.0)));
        assert_eq!(end, p(12.0, 12.0));
    }

    #[test]
    fn arcs_become_curves_that_end_where_the_arc_ends() {
        let outlines = parse("M0 5a5 5 0 1010 0 5 5 0 10-10 0z").unwrap();
        let steps = &outlines[0].steps;
        assert_eq!(steps.len(), 4);
        assert!(steps.iter().all(|step| matches!(step, Step::Curve(..))));
        assert_eq!(steps[1].end(), p(10.0, 5.0));
        assert_eq!(steps[3].end(), p(0.0, 5.0));
    }

    #[test]
    fn a_closed_outline_lets_the_next_one_start_where_it_started() {
        let outlines = parse("M1 1h2v2zl-1 0 0-1").unwrap();
        assert_eq!(outlines.len(), 2);
        assert_eq!(outlines[1].start, p(1.0, 1.0));
        assert_eq!(outlines[1].steps[0], Step::Line(p(0.0, 1.0)));
    }

    #[test]
    fn outlines_that_enclose_nothing_are_left_out() {
        assert!(parse("M1 1M2 2Z").unwrap().is_empty());
        assert!(parse("").unwrap().is_empty());
    }

    #[test]
    fn what_is_not_path_data_is_an_error() {
        for d in [
            "L1 1",
            "M1",
            "M1 1 X",
            "M0 0 L 1",
            "M0 0Z5",
            "5 5",
            "M0 0a1 1 0 2 0 1 1",
        ] {
            assert!(parse(d).is_err(), "{d:?}");
        }
    }
}
