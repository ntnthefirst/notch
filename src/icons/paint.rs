//! Draws icons on a canvas.

use super::Style;
use super::data::Icon;
use super::fit::Frame;
use super::motion;
use super::path::Path;
use crate::geometry::{Point, Rect, Step, Subpath};
use crate::render::{Canvas, Figure, FillRule, Group, Paint, Result};
use crate::theme::Color;
use crate::theme::icons::SLASH_GAP;

/// Draws `icon` in the largest square that fits in the middle of `rect`.
///
/// Straight lines land on whole pixels at every display scale, and the
/// lines are as wide as the size asks: see
/// [`stroke_width`](super::stroke_width).
pub fn paint(
    canvas: &Canvas<'_>,
    icon: Icon,
    rect: Rect,
    colour: Color,
    style: Style,
) -> Result<()> {
    paint_struck(canvas, icon, rect, colour, style, 1.0)
}

/// Draws an icon whose drawing has a slash, such as a muted microphone,
/// with the slash drawn on for `progress`: without it at 0, complete at 1.
/// An icon without a slash is drawn as it is.
pub fn paint_struck(
    canvas: &Canvas<'_>,
    icon: Icon,
    rect: Rect,
    colour: Color,
    style: Style,
    progress: f32,
) -> Result<()> {
    let frame = Frame::new(rect, canvas.scale());
    // Only the finished slash: while it is drawn on, the icon stays the
    // one without a slash that it started from.
    let icon = if progress >= 1.0 {
        icon.struck_at(rect.size.width.min(rect.size.height) * canvas.scale())
    } else {
        icon
    };
    let glyph = icon.glyph(style);
    let (x, y) = frame.axes(glyph);
    let place = |grid: Point| frame.dips(Point::new(x.place(grid.x), y.place(grid.y)));
    let mut stroke = Path::default();
    stroke.extend_placed(glyph.stroke, place);
    let mut fill = Path::default();
    fill.extend_placed(glyph.fill, place);
    let slash = glyph
        .slash
        .and_then(|ends| motion::slash(ends, progress).map(|part| (ends, part)))
        .map(|(ends, part)| Slash {
            from: place(part.0),
            to: place(part.1),
            direction: Point::new(ends.1.x - ends.0.x, ends.1.y - ends.0.y),
        });
    Drawing {
        stroke: &stroke,
        fill: &fill,
        slash,
        frame: &frame,
    }
    .paint(canvas, colour)
}

/// Draws the play triangle at `progress` 0, the two bars of pause at 1,
/// and the one changing into the other in between.
pub fn paint_play_pause(
    canvas: &Canvas<'_>,
    rect: Rect,
    colour: Color,
    style: Style,
    progress: f32,
) -> Result<()> {
    let t = progress.clamp(0.0, 1.0);
    let frame = Frame::new(rect, canvas.scale());
    // Each end has its own stems; in between the grid goes from the one
    // to the other, so the change starts and ends on the icons as they
    // are drawn at rest, without a jump.
    let (play_x, play_y) = frame.axes(Icon::Play.glyph(style));
    let (pause_x, pause_y) = frame.axes(Icon::Pause.glyph(style));
    let (x, y) = (play_x.blend(&pause_x, t), play_y.blend(&pause_y, t));
    let place = |grid: Point| frame.dips(Point::new(x.place(grid.x), y.place(grid.y)));
    let shape = motion::play_pause(t, style);
    let mut stroke = Path::default();
    stroke.extend_placed(&shape.subpaths(), place);
    let fill = match style {
        Style::Filled => stroke.clone(),
        Style::Outline => Path::default(),
    };
    Drawing {
        stroke: &stroke,
        fill: &fill,
        slash: None,
        frame: &frame,
    }
    .paint(canvas, colour)
}

/// Draws the check mark for the first `progress` of its length: nothing at
/// 0, the whole mark at 1.
pub fn paint_check(canvas: &Canvas<'_>, rect: Rect, colour: Color, progress: f32) -> Result<()> {
    let frame = Frame::new(rect, canvas.scale());
    let (x, y) = frame.axes(Icon::Check.outline());
    let place = |grid: Point| frame.dips(Point::new(x.place(grid.x), y.place(grid.y)));
    let mut stroke = Path::default();
    stroke.extend_placed(&motion::check(progress).subpaths(), place);
    Drawing {
        stroke: &stroke,
        fill: &Path::default(),
        slash: None,
        frame: &frame,
    }
    .paint(canvas, colour)
}

/// The part of a slash that is drawn, in DIPs.
struct Slash {
    from: Point,
    to: Point,
    /// Where the whole slash points, for when the drawn part is too short
    /// to tell.
    direction: Point,
}

/// An icon placed on the canvas, in DIPs.
struct Drawing<'a> {
    stroke: &'a Path,
    fill: &'a Path,
    slash: Option<Slash>,
    frame: &'a Frame,
}

impl Drawing<'_> {
    fn paint(&self, canvas: &Canvas<'_>, colour: Color) -> Result<()> {
        if self.stroke.is_empty() && self.fill.is_empty() {
            return Ok(());
        }
        let Some(slash) = &self.slash else {
            return self.body(canvas, colour, None);
        };
        // The slash clears a band out of what it crosses, so the two can
        // be told apart at any size: everything else is drawn through a
        // mask with the shape of that band left out.
        let width = self.frame.stroke();
        let clearance = width * (0.5 + SLASH_GAP);
        let (start, band) = motion::capsule(slash.from, slash.to, clearance, slash.direction);
        let (corner, sides) = outline(&self.bounds());
        let mask = [
            Figure {
                start: corner,
                steps: &sides,
            },
            Figure {
                start,
                steps: &band,
            },
        ];
        self.body(canvas, colour, Some(&mask))?;
        let line = [Step::Line(slash.to)];
        let slash = Subpath {
            start: slash.from,
            steps: &line,
            closed: false,
        };
        canvas.stroke_path(&[slash], width, colour)
    }

    /// The lines and the fill, through `mask` when there is one.
    fn body(&self, canvas: &Canvas<'_>, colour: Color, mask: Option<&[Figure<'_>]>) -> Result<()> {
        let width = self.frame.stroke();
        let stroke = self.stroke.subpaths();
        let fill: Vec<Figure<'_>> = self
            .fill
            .subpaths()
            .iter()
            .map(|outline| Figure {
                start: outline.start,
                steps: outline.steps,
            })
            .collect();
        let lay = |colour: Color| -> Result<()> {
            if !fill.is_empty() {
                // Even-odd, so an outline inside another one is a hole.
                canvas.fill_shape(&fill, FillRule::EvenOdd, Paint::Solid(colour))?;
            }
            canvas.stroke_path(&stroke, width, colour)
        };
        // Lines and fill overlap. Laid down one after the other in a
        // colour that is not opaque, the overlap would show; as a group
        // they get their opacity once.
        let overlap_shows = !fill.is_empty() && colour.a < 1.0;
        if mask.is_none() && !overlap_shows {
            return lay(colour);
        }
        let group = Group {
            bounds: self.bounds(),
            opacity: colour.a,
            mask,
        };
        canvas.group(&group, || lay(Color { a: 1.0, ..colour }))
    }

    /// The square of the icon with room for lines that end on its edge.
    fn bounds(&self) -> Rect {
        let square = self.frame.square();
        let room = self.frame.stroke();
        Rect::new(
            square.origin.x - room,
            square.origin.y - room,
            square.size.width + 2.0 * room,
            square.size.height + 2.0 * room,
        )
    }
}

/// A rectangle as a closed outline: its first corner and the other three.
fn outline(rect: &Rect) -> (Point, [Step; 3]) {
    let (left, top) = (rect.origin.x, rect.origin.y);
    let (right, bottom) = (left + rect.size.width, top + rect.size.height);
    (
        rect.origin,
        [
            Step::Line(Point::new(right, top)),
            Step::Line(Point::new(right, bottom)),
            Step::Line(Point::new(left, bottom)),
        ],
    )
}
