//! Swiping between pages.
//!
//! The pages lie side by side in a strip. The strip's position is how far it
//! has been pulled along, in DIPs: zero shows the first page, one page width
//! shows the second. While a finger is down the strip follows it one to one.
//! Past the first or last page it still follows, but less and less, like a
//! rubber band. On release the page to settle on is picked from where the
//! strip is and how fast it was moving.

use super::finite;
use crate::theme::motion as tokens;

/// The pages that can be swiped between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pages {
    /// Width of one page, in DIPs.
    pub width: f32,
    pub count: usize,
}

impl Pages {
    /// Where the strip rests when `page` is in view. Pages past the last one
    /// count as the last.
    pub fn position(&self, page: usize) -> f32 {
        page.min(self.last_page()) as f32 * self.page_width()
    }

    fn last_page(&self) -> usize {
        self.count.saturating_sub(1)
    }

    /// A width that can be divided by, whatever was passed in.
    fn page_width(&self) -> f32 {
        if self.width.is_finite() && self.width > 0.0 {
            self.width
        } else {
            1.0
        }
    }

    fn end(&self) -> f32 {
        self.position(self.last_page())
    }

    /// Where the strip shows when the finger asks for `wanted`: the same
    /// within the pages, and held back beyond them.
    fn resist(&self, wanted: f32) -> f32 {
        let (end, limit) = (self.end(), self.page_width());
        if wanted < 0.0 {
            -stretch(-wanted, limit)
        } else if wanted > end {
            end + stretch(wanted - end, limit)
        } else {
            wanted
        }
    }

    /// The opposite of [`Pages::resist`]: what the finger asks for when the
    /// strip shows at `shown`.
    fn unresist(&self, shown: f32) -> f32 {
        let (end, limit) = (self.end(), self.page_width());
        if shown < 0.0 {
            -unstretch(-shown, limit)
        } else if shown > end {
            end + unstretch(shown - end, limit)
        } else {
            shown
        }
    }

    /// How much the strip moves per unit of finger movement at `wanted`.
    fn follow(&self, wanted: f32) -> f32 {
        let (end, limit) = (self.end(), self.page_width());
        if wanted < 0.0 {
            stretch_slope(-wanted, limit)
        } else if wanted > end {
            stretch_slope(wanted - end, limit)
        } else {
            1.0
        }
    }
}

/// How far a rubber band shows when pulled `pull` past the end. It follows
/// less the further it is pulled and never shows further than `limit`.
pub fn stretch(pull: f32, limit: f32) -> f32 {
    limit * (1.0 - 1.0 / (pull * tokens::RUBBER_BAND / limit + 1.0))
}

/// The pull that makes the band show at `shown`.
fn unstretch(shown: f32, limit: f32) -> f32 {
    // The band never quite shows at its limit, so stay just short of it.
    let shown = shown.min(limit * 0.999);
    limit / tokens::RUBBER_BAND * shown / (limit - shown)
}

/// How much further the band shows per unit of extra pull.
fn stretch_slope(pull: f32, limit: f32) -> f32 {
    let ease = pull * tokens::RUBBER_BAND / limit + 1.0;
    tokens::RUBBER_BAND / (ease * ease)
}

/// One swipe, from the moment the finger comes down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageDrag {
    pages: Pages,
    /// The position the finger asked for when it came down.
    origin: f32,
}

/// Where a released strip is, how fast it moves, and where it should go.
/// Hand `position` and `velocity` to an [`Animated`](super::Animated) value
/// and launch it to [`Pages::position`] of `page`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Release {
    /// The page to settle on.
    pub page: usize,
    pub position: f32,
    /// In DIPs per second, positive towards later pages.
    pub velocity: f32,
}

impl PageDrag {
    /// The finger comes down while the strip is at `position`, at rest or in
    /// mid-flight.
    pub fn begin(pages: Pages, position: f32) -> Self {
        Self {
            pages,
            origin: pages.unresist(finite(position)),
        }
    }

    /// Where the strip is once the finger has moved `translation` DIPs to
    /// the right since it came down. Moving left brings later pages in.
    pub fn position(&self, translation: f32) -> f32 {
        self.pages.resist(self.wanted(translation))
    }

    /// The finger lets go after moving `translation` DIPs, at `velocity`
    /// DIPs per second, both positive to the right.
    pub fn release(&self, translation: f32, velocity: f32) -> Release {
        let wanted = self.wanted(translation);
        // The strip moves against the finger: a swipe to the left goes on.
        let speed = -finite(velocity);
        let along = wanted / self.pages.page_width();
        let page = if speed >= tokens::FLICK_VELOCITY {
            along.ceil()
        } else if speed <= -tokens::FLICK_VELOCITY {
            along.floor()
        } else {
            along.round()
        };
        Release {
            // The cast stops at zero, so before the first page is the first.
            page: (page as usize).min(self.pages.last_page()),
            position: self.pages.resist(wanted),
            velocity: speed * self.pages.follow(wanted),
        }
    }

    fn wanted(&self, translation: f32) -> f32 {
        self.origin - finite(translation)
    }
}

#[cfg(test)]
mod tests;
