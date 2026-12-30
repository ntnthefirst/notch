//! Tuning of focus sessions and the countdown timer.

use super::clock::{HOUR_MS, MINUTE_MS, SECOND_MS};
use super::kit::{CONTROL, ICON, ICON_BUTTON, SPACE, SPACE_TIGHT};
use super::pages::{PAGE_HEIGHT, PAGE_WIDTH, ZONE_GAP};

/// Shortest and longest focus session. Any other length is brought inside.
pub const SESSION_MIN_MS: u64 = MINUTE_MS;
pub const SESSION_MAX_MS: u64 = 8 * HOUR_MS;

/// Shortest and longest countdown.
pub const COUNTDOWN_MIN_MS: u64 = SECOND_MS;
pub const COUNTDOWN_MAX_MS: u64 = 24 * HOUR_MS;

/// A distracting app may stay in front this long before the nudge.
pub const NUDGE_AFTER_MS: u64 = MINUTE_MS;
/// The same app is not nudged about again within this time.
pub const NUDGE_INTERVAL_MS: u64 = 10 * MINUTE_MS;
/// Apps that count as distracting until the user picks their own.
pub const DISTRACTING_APPS: &[&str] =
    &["discord", "steam", "steamwebhelper", "telegram", "whatsapp"];

/// The longest list of distracting apps.
pub const DISTRACTING_MAX: usize = 32;

/// Most held notifications that are handed back after a session. Beyond
/// this the oldest are let go; they are still counted.
pub const HELD_MAX: usize = 500;

// The page, in DIPs. Both views share the same three zones, so the
// hairlines stay put when the view changes.

/// The zone on the left, which leads, and the one on the right.
pub const LEAD_WIDTH: f32 = 240.0;
pub const SIDE_WIDTH: f32 = 168.0;
/// What is left for the zone between them.
pub const MIDDLE_WIDTH: f32 = PAGE_WIDTH - LEAD_WIDTH - SIDE_WIDTH - 4.0 * ZONE_GAP;

/// The switch between focus and system, at the top of the left zone, and
/// the free space under it.
pub const VIEWS_WIDTH: f32 = 168.0;
pub const VIEWS_GAP: f32 = SPACE;

/// The lengths a session can be started with, and by how much a running
/// one is made longer.
pub const SESSION_CHOICES_MIN: [u64; 3] = [25, 50, 90];
pub const EXTEND_MS: u64 = 10 * MINUTE_MS;
/// The lengths a timer can be started with.
pub const TIMER_CHOICES_MIN: [u64; 3] = [5, 10, 15];
/// The segmented control with the lengths of a session.
pub const CHOICES_WIDTH: f32 = 144.0;

/// Free space between the ring and the time beside it, and between the
/// buttons under them.
pub const RING_GAP: f32 = 16.0;
pub const BUTTON_GAP: f32 = SPACE;

/// The column with the names of the sliders.
pub const LEVEL_LABEL: f32 = 108.0;
/// The room kept right of a slider, where the mute button stands.
pub const LEVEL_TRAIL: f32 = ICON_BUTTON;
pub const LEVEL_GAP: f32 = SPACE_TIGHT;
pub const LEVEL_ROW: f32 = CONTROL;
/// The mark before the line about the battery, and the space after it.
pub const MARK: f32 = ICON;
pub const MARK_GAP: f32 = 6.0;

/// The tile of an app before its name: in the launcher, above the quick
/// actions and in the nudge.
pub const APP_TILE: f32 = 20.0;
/// The icon inside the ring.
pub const RING_MARK: f32 = 24.0;

/// Free space between the parts of a zone.
pub const GROUP_GAP: f32 = SPACE;
/// The most lines a sentence about something that went wrong runs to.
pub const NOTE_LINES: u32 = 2;

const _: () = assert!(MIDDLE_WIDTH >= 200.0);
const _: () = assert!(CONTROL + VIEWS_GAP + 3.0 * LEVEL_ROW <= PAGE_HEIGHT);
