//! Puts the straight lines of an icon on whole pixels.
//!
//! An icon is drawn once, on a grid of 24 units, and shown at many sizes.
//! Scaled plainly, a line lands between two pixel columns and turns into a
//! grey smear, most of all at 16 pixels. So each axis is bent a little: the
//! stems of the drawing (its straight horizontal or vertical lines and the
//! outermost points of its curves) go to the nearest place where a line of
//! this width is sharp, and everything between two stems is spread evenly.
//!
//! Distances between neighbouring stems are rounded to whole pixels, one by
//! one. That keeps a rhythm even: three bars that are equally far apart in
//! the drawing stay equally far apart on screen.

use super::data::Stem;
use crate::theme::icons::WIDER_FROM;

/// A thousandth of a pixel. A distance this close to halfway between two
/// pixels counts as exactly halfway, so that rounding errors cannot send
/// two equal distances different ways.
const TIE: f32 = 1e-3;

/// How one axis of the grid lands on the pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    /// Pixel position of grid position zero, were nothing snapped.
    origin: f32,
    /// Pixels per grid unit.
    unit: f32,
    /// Stems as (grid position, pixel position), in rising order.
    knots: Vec<(f32, f32)>,
}

impl Axis {
    /// An axis with the given `stems`, which must be sorted, for lines
    /// that are `line` pixels wide.
    pub fn new(stems: &[Stem], origin: f32, unit: f32, line: f32) -> Self {
        let plain = |stem: f32| origin + stem * unit;
        // Where in a pixel a stem belongs: a dot is as wide as its line
        // and its own size together, and has to be sharp as a whole.
        let part = |stem: &Stem| phase(line + stem.across * unit);
        let mut knots: Vec<(f32, f32)> = Vec::with_capacity(stems.len());
        // First relative to the lowest stem: whole pixels between
        // neighbours, apart from what their places in a pixel differ.
        let mut placed = 0.0_f32;
        let mut before: Option<&Stem> = None;
        for stem in stems {
            if let Some(before) = before {
                let shift = part(stem) - part(before);
                placed += ((stem.at - before.at) * unit - shift + TIE).round() + shift;
            }
            knots.push((stem.at, placed));
            before = Some(stem);
        }
        if let (Some(first), Some(&(low, _)), Some(&(high, span))) =
            (stems.first(), knots.first(), knots.last())
        {
            // Then as a whole to where the drawing has them, as near as
            // the pixels allow. Halfway, it goes up or left, for every
            // icon alike, so a row of icons stays aligned.
            let wanted = (plain(low) + plain(high) - span) / 2.0;
            let start = part(first) + (wanted - part(first) - 0.5 - TIE).ceil();
            for knot in &mut knots {
                knot.1 += start;
            }
        }
        Self {
            origin,
            unit,
            knots,
        }
    }

    /// The pixel position of a grid position.
    pub fn place(&self, grid: f32) -> f32 {
        let (Some(&first), Some(&last)) = (self.knots.first(), self.knots.last()) else {
            return self.origin + grid * self.unit;
        };
        // Outside the stems the drawing keeps its scale, so round ends
        // and corners keep their shape.
        if grid <= first.0 {
            return first.1 + (grid - first.0) * self.unit;
        }
        if grid >= last.0 {
            return last.1 + (grid - last.0) * self.unit;
        }
        let after = self.knots.partition_point(|knot| knot.0 <= grid);
        match (self.knots.get(after - 1), self.knots.get(after)) {
            (Some(&(from, from_px)), Some(&(to, to_px))) => {
                from_px + (grid - from) * (to_px - from_px) / (to - from)
            }
            _ => last.1,
        }
    }

    /// An axis partway between two others: `self` at 0, `other` at 1.
    pub fn blend<'a>(&'a self, other: &'a Self, t: f32) -> Blend<'a> {
        Blend {
            from: self,
            to: other,
            t,
        }
    }
}

/// See [`Axis::blend`].
#[derive(Clone, Copy, Debug)]
pub struct Blend<'a> {
    from: &'a Axis,
    to: &'a Axis,
    t: f32,
}

impl Blend<'_> {
    pub fn place(&self, grid: f32) -> f32 {
        let (from, to) = (self.from.place(grid), self.to.place(grid));
        from + (to - from) * self.t
    }
}

/// Where in a pixel the middle of a line of `width` pixels has to lie to
/// look sharp: `0.0` is on the border between two pixels, `0.5` in the
/// middle of one.
///
/// A line is sharpest when it covers whole pixels. One that counts as an
/// odd number of pixels wide does so around the middle of a pixel, one
/// that counts as an even number around a border.
pub fn phase(width: f32) -> f32 {
    let width = width.max(1.0);
    let below = width.floor();
    let pixels = if width - below > WIDER_FROM {
        below + 1.0
    } else {
        below
    };
    if pixels % 2.0 == 0.0 { 0.0 } else { 0.5 }
}

#[cfg(test)]
#[path = "snap_tests.rs"]
mod tests;
