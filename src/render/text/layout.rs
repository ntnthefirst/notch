//! A text that has been laid out: measured, and ready to be hit-tested and
//! drawn.

use std::ops::Range;
use std::rc::Rc;

use windows::Win32::Foundation::{BOOL, ERROR_INSUFFICIENT_BUFFER};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_HIT_TEST_METRICS, DWRITE_LINE_METRICS, DWRITE_TEXT_METRICS, IDWriteTextLayout,
};
use windows::core::Result;

use crate::edit::units;
use crate::geometry::{Point, Rect, Size};

/// Rectangles of a selection that are read without asking for memory. A
/// selection has one per line and per change of direction, so a field of
/// a few lines never needs more.
const INLINE_RECTS: usize = 8;

/// A laid-out text. Cloning it is cheap: the copies share the layout.
#[derive(Clone)]
pub struct Layout(Rc<Laid>);

struct Laid {
    text: Box<str>,
    dwrite: IDWriteTextLayout,
    /// The box around the ink of all lines, in the room that was given.
    bounds: Rect,
    line: f32,
    baseline: f32,
    lines: usize,
    trimmed: bool,
}

/// What the typesetter decided before DirectWrite was asked.
pub(super) struct Placed {
    pub(super) dwrite: IDWriteTextLayout,
    /// Height of one line.
    pub(super) line: f32,
    /// Baseline of a line, below its top.
    pub(super) baseline: f32,
    /// Whether the text can have lost its end to an ellipsis.
    pub(super) can_trim: bool,
    /// Whether the typesetter already shortened the text itself.
    pub(super) cut: bool,
}

impl Layout {
    pub(super) fn new(text: &str, placed: Placed) -> Result<Self> {
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: the layout is a live COM object and `metrics` is valid
        // for the write.
        unsafe { placed.dwrite.GetMetrics(&mut metrics) }?;
        let lines = metrics.lineCount.max(1) as usize;
        let trimmed = placed.cut || (placed.can_trim && any_line_trimmed(&placed.dwrite, lines)?);
        Ok(Self(Rc::new(Laid {
            text: text.into(),
            // Lines are all equally high, whatever falls back to another
            // font, so the height is known without asking.
            bounds: Rect::new(metrics.left, 0.0, metrics.width, lines as f32 * placed.line),
            dwrite: placed.dwrite,
            line: placed.line,
            baseline: placed.baseline,
            lines,
            trimmed,
        })))
    }

    /// Width of the widest line and height of all lines together.
    pub fn size(&self) -> Size {
        self.0.bounds.size
    }

    /// Where the lines are in the room the text was given: further in than
    /// the left edge when they are centred or set against the far side.
    pub fn bounds(&self) -> Rect {
        self.0.bounds
    }

    /// Height of one line.
    pub fn line_height(&self) -> f32 {
        self.0.line
    }

    /// Distance from the top of the text to the baseline of its first line.
    pub fn baseline(&self) -> f32 {
        self.0.baseline
    }

    /// The number of lines; an empty text has one.
    pub fn lines(&self) -> usize {
        self.0.lines
    }

    /// Whether part of the text gave way to an ellipsis.
    pub fn is_trimmed(&self) -> bool {
        self.0.trimmed
    }

    /// The text that was laid out. For a text clamped to a few lines this
    /// is what is shown: the part that fits, and the ellipsis.
    pub fn text(&self) -> &str {
        &self.0.text
    }

    /// The bytes of the text that the line `index`, from zero, holds.
    pub(super) fn line_span(&self, index: usize) -> Result<Range<usize>> {
        let metrics = line_metrics(&self.0.dwrite, self.0.lines)?;
        let units = |lines: &[DWRITE_LINE_METRICS]| -> usize {
            lines.iter().map(|line| line.length as usize).sum()
        };
        let before = units(metrics.get(..index).unwrap_or(&metrics));
        let through = units(metrics.get(..=index).unwrap_or(&metrics));
        let text = &self.0.text;
        Ok(units::from_utf16(text, before)..units::from_utf16(text, through))
    }

    pub(in crate::render) fn raw(&self) -> &IDWriteTextLayout {
        &self.0.dwrite
    }

    /// The top of the line that DirectWrite reports `top` for. What it
    /// reports is where the ascent of the font starts, a fraction off the
    /// line itself; all lines are equally high, so the line is the nearest
    /// whole number of them.
    fn line_top(&self, top: f32) -> f32 {
        (top / self.0.line).round() * self.0.line
    }

    /// Where a caret before the byte offset `index` stands: a rectangle
    /// without width, as high as its line.
    pub fn caret(&self, index: usize) -> Result<Rect> {
        let position = units::to_utf16(&self.0.text, index) as u32;
        let (mut x, mut y) = (0.0_f32, 0.0_f32);
        let mut metrics = DWRITE_HIT_TEST_METRICS::default();
        // SAFETY: the layout is a live COM object and all three results
        // are valid for the write. A position past the end is answered
        // with the end.
        unsafe {
            self.0
                .dwrite
                .HitTestTextPosition(position, false, &mut x, &mut y, &mut metrics)
        }?;
        Ok(Rect::new(x, self.line_top(y), 0.0, self.0.line))
    }

    /// The byte offset a click at `point` puts the caret at: the gap
    /// between two characters nearest to it.
    pub fn index_at(&self, point: Point) -> Result<usize> {
        let (mut trailing, mut inside) = (BOOL::default(), BOOL::default());
        let mut metrics = DWRITE_HIT_TEST_METRICS::default();
        // SAFETY: the layout is a live COM object and all three results
        // are valid for the write. Points outside the text are answered
        // with the nearest place in it.
        unsafe {
            self.0
                .dwrite
                .HitTestPoint(point.x, point.y, &mut trailing, &mut inside, &mut metrics)
        }?;
        let mut position = metrics.textPosition;
        if trailing.as_bool() {
            position += metrics.length;
        }
        Ok(units::from_utf16(&self.0.text, position as usize))
    }

    /// Puts the rectangles that cover the bytes in `range` in `rects`,
    /// replacing what was there: one per line, and more where the text
    /// changes direction.
    pub fn selection(&self, range: Range<usize>, rects: &mut Vec<Rect>) -> Result<()> {
        rects.clear();
        let start = units::to_utf16(&self.0.text, range.start);
        let end = units::to_utf16(&self.0.text, range.end);
        if end <= start {
            return Ok(());
        }
        let (start, length) = (start as u32, (end - start) as u32);
        let mut inline = [DWRITE_HIT_TEST_METRICS::default(); INLINE_RECTS];
        let mut count = 0_u32;
        let read = |into: &mut [DWRITE_HIT_TEST_METRICS], count: &mut u32| {
            // SAFETY: the layout is a live COM object, the slice is
            // valid for as many writes as its length says, and `count`
            // is valid for the write.
            unsafe {
                self.0
                    .dwrite
                    .HitTestTextRange(start, length, 0.0, 0.0, Some(into), count)
            }
        };
        let cover = |metrics: &DWRITE_HIT_TEST_METRICS| {
            let top = self.line_top(metrics.top);
            Rect::new(metrics.left, top, metrics.width, self.0.line)
        };
        match read(&mut inline, &mut count) {
            Ok(()) => rects.extend(inline.iter().take(count as usize).map(cover)),
            Err(error) if error.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => {
                let mut all = vec![DWRITE_HIT_TEST_METRICS::default(); count as usize];
                read(&mut all, &mut count)?;
                rects.extend(all.iter().take(count as usize).map(cover));
            }
            Err(error) => return Err(error),
        }
        Ok(())
    }
}

/// Whether DirectWrite cut any of the `lines` lines short.
fn any_line_trimmed(layout: &IDWriteTextLayout, lines: usize) -> Result<bool> {
    let metrics = line_metrics(layout, lines)?;
    Ok(metrics.iter().any(|line| line.isTrimmed.as_bool()))
}

/// What DirectWrite knows about each of the `lines` lines.
fn line_metrics(layout: &IDWriteTextLayout, lines: usize) -> Result<Vec<DWRITE_LINE_METRICS>> {
    let mut metrics = vec![DWRITE_LINE_METRICS::default(); lines];
    let mut count = 0_u32;
    // SAFETY: the layout is a live COM object, the slice is valid for as
    // many writes as its length says, and `count` is valid for the write.
    unsafe { layout.GetLineMetrics(Some(&mut metrics), &mut count) }?;
    metrics.truncate(count as usize);
    Ok(metrics)
}
