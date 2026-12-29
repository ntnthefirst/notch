//! The Direct2D factory: where every other Direct2D object comes from.

use std::marker::PhantomData;

use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1CreateFactory, ID2D1Factory1, ID2D1PathGeometry1,
};
use windows::core::Result;

use crate::geometry::{Point, Step};

/// Creates the Direct2D objects that do not belong to one render target.
///
/// It stays on the thread that made it, like everything created from it.
pub struct Factory {
    inner: ID2D1Factory1,
    // A single-threaded factory does no locking of its own.
    _not_send: PhantomData<*const ()>,
}

impl Factory {
    pub fn new() -> Result<Self> {
        // SAFETY: the call has no preconditions; with no options it uses
        // the defaults.
        let inner = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
        Ok(Self {
            inner,
            _not_send: PhantomData,
        })
    }

    /// The Direct2D interface, for the code that creates render targets.
    pub fn raw(&self) -> &ID2D1Factory1 {
        &self.inner
    }

    /// The area enclosed by a path that starts at `start`, follows `steps`
    /// and closes with a straight line back to `start`.
    pub(super) fn closed_path(&self, start: Point, steps: &[Step]) -> Result<ID2D1PathGeometry1> {
        // SAFETY: the factory is a live COM object and the call takes no
        // arguments.
        let path = unsafe { self.inner.CreatePathGeometry() }?;
        // SAFETY: a new path geometry can be opened exactly once, which is
        // here. The sink is closed below, before the geometry is used.
        let sink = unsafe { path.Open() }?;
        // SAFETY: the figure calls come in the order Direct2D requires:
        // begin, segments, end, close. All arguments are plain values or
        // point at a local that outlives the call.
        unsafe {
            sink.BeginFigure(start.into(), D2D1_FIGURE_BEGIN_FILLED);
            for step in steps {
                match *step {
                    Step::Line(end) => sink.AddLine(end.into()),
                    Step::Curve(first, second, end) => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: first.into(),
                        point2: second.into(),
                        point3: end.into(),
                    }),
                }
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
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
}
