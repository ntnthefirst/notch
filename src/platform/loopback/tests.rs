//! The parts that need no device. Nothing here listens to what this
//! machine plays: that is a manual check.

use std::time::{Duration, Instant};

use super::*;

#[test]
fn frames_follow_from_the_sample_rate() {
    assert_eq!(frames_in(48_000, 1_000), 48_000);
    assert_eq!(frames_in(48_000, 33), 1_584);
    assert_eq!(frames_in(44_100, 10), 441);
    assert_eq!(frames_in(0, 33), 0);
}

#[test]
fn the_owner_hears_of_changes_only() {
    let start = Instant::now();
    let frame = Duration::from_millis(u64::from(WAVE_FRAME_MS));
    let mut bars = Bars::new(3);
    // Nothing to show yet.
    assert_eq!(bars.changed(&[0.0, 0.0, 0.0], start), None);
    let first = [0.2, 0.5, 0.1];
    assert_eq!(bars.changed(&first, start), Some(first.as_slice()));
    // The same again is no news.
    assert_eq!(bars.changed(&first, start + frame * 4), None);
}

#[test]
fn the_owner_hears_at_most_once_per_frame() {
    let start = Instant::now();
    let frame = Duration::from_millis(u64::from(WAVE_FRAME_MS));
    let mut bars = Bars::new(2);
    assert!(bars.changed(&[0.2, 0.2], start).is_some());
    // Too soon after the last one.
    assert_eq!(bars.changed(&[0.3, 0.3], start + frame / 2), None);
    let later = [0.4, 0.4];
    assert_eq!(bars.changed(&later, start + frame), Some(later.as_slice()));
}

#[test]
fn the_end_of_a_fade_is_never_held_back() {
    let start = Instant::now();
    let mut bars = Bars::new(2);
    assert!(bars.changed(&[0.2, 0.2], start).is_some());
    let down = [0.0, 0.0];
    assert_eq!(
        bars.changed(&down, start + Duration::from_millis(1)),
        Some(down.as_slice())
    );
    assert_eq!(bars.changed(&down, start + Duration::from_secs(1)), None);
}
