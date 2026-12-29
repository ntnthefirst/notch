//! The Direct2D factory: where every other Direct2D object comes from.

use std::marker::PhantomData;

use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_SOLID, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_LINE_JOIN_ROUND, D2D1_STROKE_STYLE_PROPERTIES1, D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
    D2D1CreateFactory, ID2D1Factory1, ID2D1PathGeometry1, ID2D1StrokeStyle1,
};
use windows::core::Result;

use crate::geometry::{Point, Step, Subpath};

/// Creates the Direct2D objects that do not belong to one render target.
///
/// It stays on the thread that made it, like everything created from it.
pub struct Factory {
    inner: ID2D1Factory1,
    /// Round ends and round corners, for every line the app strokes.
    round_stroke: ID2D1StrokeStyle1,
    // A single-threaded factory does no locking of its own.
    _not_send: PhantomData<*const ()>,
}

impl Factory {
    pub fn new() -> Result<Self> {
        // SAFETY: the call has no preconditions; with no options it uses
        // the defaults.
        let inner: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
        let round = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            // Only read for mitred corners, where it has to be at least one.
            miterLimit: 1.0,
            dashStyle: D2D1_DASH_STYLE_SOLID,
            dashOffset: 0.0,
            transformType: D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
        };
        // SAFETY: the factory is a live COM object and the properties
        // outlive the call. A solid line takes no dash lengths.
        let round_stroke = unsafe { inner.CreateStrokeStyle(&round, None) }?;
        Ok(Self {
            inner,
            round_stroke,
            _not_send: PhantomData,
        })
    }

    /// The Direct2D interface, for the code that creates render targets.
    pub fn raw(&self) -> &ID2D1Factory1 {
        &self.inner
    }

    /// The stroke style with round ends and round corners.
    pub(super) fn round_stroke(&self) -> &ID2D1StrokeStyle1 {
        &self.round_stroke
    }

    /// The area enclosed by a path that starts at `start`, follows `steps`
    /// and closes with a straight line back to `start`.
    pub(super) fn closed_path(&self, start: Point, steps: &[Step]) -> Result<ID2D1PathGeometry1> {
        self.path(&[Subpath {
            start,
            steps,
            closed: true,
        }])
    }

    /// One path made of every subpath. When it is filled, a point is inside
    /// when it lies within an odd number of subpaths, so a subpath drawn
    /// inside another one is a hole.
    pub(super) fn path(&self, subpaths: &[Subpath<'_>]) -> Result<ID2D1PathGeometry1> {
        // SAFETY: the factory is a live COM object and the call takes no
        // arguments.
        let path = unsafe { self.inner.CreatePathGeometry() }?;
        // SAFETY: a new path geometry can be opened exactly once, which is
        // here. The sink is closed below, before the geometry is used.
        let sink = unsafe { path.Open() }?;
        // SAFETY: the calls on the sink come in the order Direct2D requires:
        // begin, segments, end for each subpath, then close. All arguments
        // are plain values or point at a local that outlives the call.
        unsafe {
            for subpath in subpaths {
                sink.BeginFigure(subpath.start.into(), D2D1_FIGURE_BEGIN_FILLED);
                for step in subpath.steps {
                    match *step {
                        Step::Line(end) => sink.AddLine(end.into()),
                        Step::Curve(first, second, end) => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: first.into(),
                            point2: second.into(),
                            point3: end.into(),
                        }),
                    }
                }
                sink.EndFigure(if subpath.closed {
                    D2D1_FIGURE_END_CLOSED
                } else {
                    D2D1_FIGURE_END_OPEN
                });
            }
            sink.Close()?;
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_has_a_segment_per_step_and_one_that_closes_it() {
        let factory = Factory::new().unwrap();
        let steps = [
            Step::Line(Point::new(10.0, 0.0)),
            Step::Curve(
                Point::new(10.0, 5.0),
                Point::new(5.0, 10.0),
                Point::new(0.0, 10.0),
            ),
        ];
        let path = factory.closed_path(Point::new(0.0, 0.0), &steps).unwrap();
        // SAFETY: the path is a live, closed geometry.
        let segments = unsafe { path.GetSegmentCount() }.unwrap();
        assert_eq!(segments, 3);
    }

    #[test]
    fn an_open_subpath_gets_no_closing_segment() {
        let factory = Factory::new().unwrap();
        let line = [Step::Line(Point::new(10.0, 0.0))];
        let subpath = |closed| Subpath {
            start: Point::new(0.0, 0.0),
            steps: &line,
            closed,
        };
        let path = factory.path(&[subpath(false), subpath(true)]).unwrap();
        // SAFETY: the path is a live, closed geometry.
        let (subpaths, segments) = unsafe {
            (
                path.GetFigureCount().unwrap(),
                path.GetSegmentCount().unwrap(),
            )
        };
        assert_eq!((subpaths, segments), (2, 3));
    }
}
