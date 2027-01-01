//! The bubble of glass in the page switcher: which tab it is on its way
//! to, where it is, and the shape it has there. Pure: the time comes in
//! with every frame.
//!
//! It belongs to a tab: the one under the pointer, or else the page that
//! is open, along with the strip while pages are swiped. How far it still
//! is from where it belongs is one number on a spring. So whatever
//! changes, the tab, the strip or the row itself, it goes on from where
//! the user last saw it.

use super::super::super::page::PageId;
use crate::geometry::{Point, Rect, Size};
use crate::motion::{Animated, Pace, Sample};
use crate::theme::motion::{BUBBLE, BUBBLE_GROW, SETTLE_DISTANCE, SETTLE_FRACTION};
use crate::theme::pages::{
    BUBBLE_FRESH, BUBBLE_HEIGHT, BUBBLE_PULL, BUBBLE_SEED, BUBBLE_STRETCH, BUBBLE_THIN,
    BUBBLE_WIDTH, TAB_STEP,
};

/// What the bubble follows in one frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lead<'a> {
    pub(super) pages: &'a [PageId],
    /// Where the strip is, in pages, and the page it rests on or travels
    /// to.
    pub(super) strip: Sample,
    pub(super) current: usize,
    /// The tab under the pointer.
    pub(super) hovered: Option<usize>,
}

/// The tab the bubble belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Anchor {
    page: Option<PageId>,
    /// It has it from the pointer and not from the page that is open.
    hovered: bool,
}

/// The last frame: what the user saw.
#[derive(Clone, Debug)]
struct Seen {
    pages: Vec<PageId>,
    anchor: Anchor,
    at: Sample,
}

/// The bubble in one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shown {
    /// Where it is, in tabs, and how fast it goes.
    pub(super) at: Sample,
    /// How much of it is there, from 0 to 1, or a little over while it
    /// comes up.
    pub(super) grown: f32,
    pub(super) moving: bool,
}

pub(in super::super) struct Bubble {
    /// How far it is from where it belongs, in tabs.
    off: Animated,
    grown: Animated,
    /// When the panel showed it for the first time.
    since: f64,
    seen: Option<Seen>,
}

impl Default for Bubble {
    fn default() -> Self {
        Self {
            off: Animated::new(0.0).with_precision(SETTLE_DISTANCE / TAB_STEP),
            grown: Animated::new(1.0).with_precision(SETTLE_FRACTION),
            since: 0.0,
            seen: None,
        }
    }
}

impl Bubble {
    /// Forgets where it was: the next frame has it at its tab at once.
    pub(in super::super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Goes along with what changed since the last frame, and says where
    /// the bubble is now.
    pub(super) fn follow(&mut self, lead: Lead<'_>, now: f64, pace: Pace) -> Shown {
        let place = place(&lead);
        let anchor = Anchor {
            page: lead
                .pages
                .get(lead.hovered.unwrap_or(lead.current))
                .copied(),
            hovered: lead.hovered.is_some(),
        };
        match &self.seen {
            None => self.since = now,
            Some(seen) if !is_same(seen, anchor, lead.pages) => {
                let was = carried_over(seen, lead.pages.len());
                self.send(
                    was,
                    place,
                    anchor.hovered && !seen.anchor.hovered,
                    now,
                    pace,
                );
            }
            Some(_) => {}
        }
        let (off, grown) = (self.off.sample(now), self.grown.sample(now));
        let at = Sample {
            value: place.value + off.value,
            velocity: place.velocity + off.velocity,
        };
        self.seen = Some(Seen {
            pages: lead.pages.to_vec(),
            anchor,
            at,
        });
        Shown {
            at,
            grown: grown.value,
            moving: !(self.off.is_settled(now) && self.grown.is_settled(now)),
        }
    }

    /// Sends the bubble from where it `was` to `place`.
    fn send(&mut self, was: Sample, place: Sample, enters: bool, now: f64, pace: Pace) {
        let off = was.value - place.value;
        if enters && off.abs() > 1.0 && now - self.since < BUBBLE_FRESH {
            self.off.set(0.0);
            self.grown.set(0.0);
            self.grown.retarget(now, 1.0, BUBBLE_GROW, pace);
            return;
        }
        self.off.set(off);
        let velocity = was.velocity - place.velocity;
        self.off.launch(now, velocity, 0.0, BUBBLE, pace);
    }
}

/// Where the bubble belongs. The strip can be pulled past its ends, and
/// the bubble stays in the row.
fn place(lead: &Lead<'_>) -> Sample {
    if let Some(index) = lead.hovered {
        return Sample {
            value: index as f32,
            velocity: 0.0,
        };
    }
    let last = lead.pages.len().saturating_sub(1) as f32;
    let value = lead.strip.value.clamp(0.0, last);
    let velocity = if value == lead.strip.value {
        lead.strip.velocity
    } else {
        0.0
    };
    Sample { value, velocity }
}

/// Whether the bubble still belongs to what it did in the last frame.
/// While the row stays as it is the strip carries it from page to page. In
/// another row it stays with its page, wherever that stands now.
fn is_same(seen: &Seen, anchor: Anchor, pages: &[PageId]) -> bool {
    let strip_carries = !anchor.hovered && seen.pages == pages;
    seen.anchor.hovered == anchor.hovered && (strip_carries || seen.anchor.page == anchor.page)
}

/// Where the bubble was last seen, told in a row of `count` tabs. A row
/// stands in the middle of the band, so its tabs move when there are more
/// or fewer, and the bubble does not.
fn carried_over(seen: &Seen, count: usize) -> Sample {
    let moved = (count as f32 - seen.pages.len() as f32) / 2.0;
    let last = count.saturating_sub(1) as f32;
    let value = if moved == 0.0 {
        seen.at.value
    } else {
        (seen.at.value + moved).clamp(0.0, last)
    };
    Sample {
        value,
        velocity: seen.at.velocity,
    }
}

/// The rectangle of a bubble in the middle of `tab`, going `velocity` tabs
/// per second. It is longer and a little lower the faster it goes.
pub(super) fn shape(tab: Rect, velocity: f32) -> Rect {
    let pull = (velocity * TAB_STEP).abs() * BUBBLE_PULL;
    // Gently to its longest, and never past it.
    let share = 1.0 - (-pull / BUBBLE_STRETCH).exp();
    tab.centered(Size::new(
        BUBBLE_WIDTH + BUBBLE_STRETCH * share,
        BUBBLE_HEIGHT - BUBBLE_THIN * share,
    ))
}

/// The size of a bubble that has come up for `grown`.
pub(in super::super) fn size_of(grown: f32) -> f32 {
    BUBBLE_SEED + (1.0 - BUBBLE_SEED) * grown
}

/// How far the bubble lies under the tab at `index` while it is at `at`.
pub(super) fn covered(at: f32, index: usize) -> f32 {
    (1.0 - (at - index as f32).abs()).max(0.0)
}

/// The middle of the tab at `at`, counted from the first one.
pub(super) fn middle(first: Rect, at: f32) -> Point {
    let center = first.center();
    Point::new(center.x + at * TAB_STEP, center.y)
}

#[cfg(test)]
mod tests;
