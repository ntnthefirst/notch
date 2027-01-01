//! How things move. Distances are in DIPs and times in seconds.

use crate::motion::Spring;

/// The shell growing from small to open: quick, with an overshoot of about
/// one and a half percent, just enough to feel alive.
pub const OPEN: Spring = Spring::new(0.42, 0.8);

/// The shell shrinking again: no overshoot, so nothing wobbles against the
/// screen edge.
pub const CLOSE: Spring = Spring::new(0.3, 1.0);

/// Hover and press feedback: over before it is noticed as an animation.
pub const QUICK: Spring = Spring::new(0.18, 1.0);

/// A page settling after a swipe. No overshoot: a page must not bounce past
/// its place.
pub const PAGE: Spring = Spring::new(0.34, 1.0);

/// A value this close to its target, and too slow to leave it again, counts
/// as arrived. For values measured in DIPs.
pub const SETTLE_DISTANCE: f32 = 0.05;

/// The same for values that run from 0 to 1, such as a progress or an
/// opacity.
pub const SETTLE_FRACTION: f32 = 0.0005;

/// How much of the finger's movement a page still follows once it is dragged
/// past the first or last page. The further out, the less.
pub const RUBBER_BAND: f32 = 0.55;

/// A swipe released faster than this, in DIPs per second, goes on to the next
/// page however short it was.
pub const FLICK_VELOCITY: f32 = 400.0;

/// How quickly a coasting strip slows down: the share of its speed it loses
/// per second, as a rate. A released strip travels its speed divided by this.
pub const INERTIA_FRICTION: f32 = 5.0;

/// The fastest a strip can be thrown, in DIPs per second, so a wild flick
/// does not send it months away.
pub const INERTIA_MAX_SPEED: f32 = 4000.0;

/// How much later each next digit to the left starts rolling, as a share of
/// the whole roll.
pub const ROLL_STAGGER: f32 = 0.12;

/// The most the stagger of all digits together may take from the roll, so
/// each digit keeps at least the rest of it for its own movement.
pub const ROLL_STAGGER_LIMIT: f32 = 0.5;

/// A knob or a selection mark travelling to its new place: quick, and with
/// a trace of overshoot so it lands instead of stopping.
pub const CONTROL: Spring = Spring::new(0.26, 0.86);

/// A bar or ring following the value it shows, and a list following a
/// mouse wheel. No overshoot: a progress must not run past what it is.
pub const FOLLOW: Spring = Spring::new(0.3, 1.0);

/// Digits rolling to a new number.
pub const ROLL: Spring = Spring::new(0.36, 1.0);

/// A tooltip appearing and leaving.
pub const TOOLTIP: Spring = Spring::new(0.2, 1.0);

/// Scrolled content going back after it was pulled past its end.
pub const SCROLL_RETURN: Spring = Spring::new(0.4, 1.0);

/// The bubble of the page switcher flowing to another tab: quick off the
/// mark, and a few percent past its place before it settles there.
pub const BUBBLE: Spring = Spring::new(0.36, 0.7);

/// A bubble coming up where it is, with the same life in it.
pub const BUBBLE_GROW: Spring = Spring::new(0.28, 0.75);
