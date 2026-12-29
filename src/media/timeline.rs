//! Where a session is on its timeline, also between the moments it says so.
//!
//! Apps report a position only now and then: some once a second, some only
//! when the user seeks. In between, the position follows from the time
//! that has passed and the playback speed.

use crate::theme::media as tuning;

/// A timeline as a session reported it, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineReading {
    pub start_ms: u64,
    pub end_ms: u64,
    pub min_seek_ms: u64,
    pub max_seek_ms: u64,
    pub position_ms: u64,
    /// How old the position already was when it was read: the app stamps
    /// the moment it reported, which can be minutes ago.
    pub age_ms: u64,
}

/// Whether a session moves along its timeline, and how fast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    playing: bool,
    rate: f64,
}

impl Motion {
    /// Standing still.
    pub const STILL: Self = Self {
        playing: false,
        rate: 1.0,
    };

    /// A speed that makes no sense becomes normal speed: apps that leave
    /// the field empty report zero while they play.
    pub fn new(playing: bool, rate: f64) -> Self {
        let usable = rate.is_finite() && rate.abs() >= tuning::RATE_MIN;
        let rate = if usable {
            rate.clamp(-tuning::RATE_MAX, tuning::RATE_MAX)
        } else {
            1.0
        };
        Self { playing, rate }
    }

    pub const fn playing(self) -> bool {
        self.playing
    }

    pub const fn rate(self) -> f64 {
        self.rate
    }
}

/// A session's timeline, placed on the caller's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeline {
    start_ms: u64,
    end_ms: u64,
    min_seek_ms: u64,
    max_seek_ms: u64,
    position_ms: u64,
    /// The moment at which `position_ms` was true. Signed, because that
    /// moment can lie before the start of the caller's clock.
    anchor_ms: i64,
    /// When the session reported this timeline.
    reported_ms: u64,
}

impl Timeline {
    pub fn new(reading: TimelineReading, now_ms: u64) -> Self {
        Self {
            start_ms: reading.start_ms,
            end_ms: reading.end_ms.max(reading.start_ms),
            min_seek_ms: reading.min_seek_ms,
            max_seek_ms: reading.max_seek_ms,
            position_ms: reading.position_ms,
            anchor_ms: signed(now_ms).saturating_sub(signed(reading.age_ms)),
            reported_ms: now_ms,
        }
    }

    pub const fn start_ms(&self) -> u64 {
        self.start_ms
    }

    pub const fn end_ms(&self) -> u64 {
        self.end_ms
    }

    /// When the session reported this timeline, on the caller's clock.
    pub const fn reported_ms(&self) -> u64 {
        self.reported_ms
    }

    /// Length of what plays. `None` when the app gave none, as for a live
    /// stream: there is nothing to draw a progress bar against.
    pub const fn duration_ms(&self) -> Option<u64> {
        if self.end_ms > self.start_ms {
            Some(self.end_ms - self.start_ms)
        } else {
            None
        }
    }

    /// The position at `now_ms`, never outside the timeline.
    pub fn position_ms(&self, now_ms: u64, motion: Motion) -> u64 {
        let upper = if self.duration_ms().is_some() {
            self.end_ms
        } else {
            u64::MAX
        };
        if !motion.playing {
            return self.position_ms.clamp(self.start_ms, upper);
        }
        let elapsed = signed(now_ms).saturating_sub(self.anchor_ms).max(0);
        let moved = self.position_ms as f64 + elapsed as f64 * motion.rate;
        // A float-to-integer cast saturates, so a position far past either
        // end lands on that end.
        (moved.round() as u64).clamp(self.start_ms, upper)
    }

    /// The stretch the user can seek within. `None` when the session
    /// cannot seek at all.
    pub fn seek_range(&self) -> Option<(u64, u64)> {
        if self.max_seek_ms > self.min_seek_ms {
            return Some((self.min_seek_ms, self.max_seek_ms));
        }
        // Many apps leave the seek range empty and mean the whole length.
        self.duration_ms().map(|_| (self.start_ms, self.end_ms))
    }

    /// The nearest position the user can seek to.
    pub fn clamp_seek(&self, position_ms: u64) -> Option<u64> {
        self.seek_range()
            .map(|(low, high)| position_ms.clamp(low, high))
    }

    /// The position at a point along the progress bar, from 0 at the
    /// start to 1 at the end.
    pub fn at_fraction(&self, fraction: f32) -> u64 {
        let Some(duration) = self.duration_ms() else {
            return self.start_ms;
        };
        let fraction = if fraction.is_nan() {
            0.0
        } else {
            f64::from(fraction.clamp(0.0, 1.0))
        };
        self.start_ms + (duration as f64 * fraction).round() as u64
    }

    /// How far along the progress bar a position is, from 0 to 1.
    pub fn fraction_of(&self, position_ms: u64) -> f32 {
        let Some(duration) = self.duration_ms() else {
            return 0.0;
        };
        let into = position_ms.clamp(self.start_ms, self.end_ms) - self.start_ms;
        (into as f64 / duration as f64) as f32
    }

    /// Fixes the position at `now_ms` as it follows from `motion`, so a
    /// change of motion from here on starts from the right place.
    pub(super) fn settle(&mut self, now_ms: u64, motion: Motion) {
        self.position_ms = self.position_ms(now_ms, motion);
        self.anchor_ms = signed(now_ms);
    }

    /// The same timeline with the session at `position_ms` at `now_ms`.
    pub(super) fn moved_to(&self, position_ms: u64, now_ms: u64) -> Self {
        Self {
            position_ms,
            anchor_ms: signed(now_ms),
            ..*self
        }
    }
}

fn signed(ms: u64) -> i64 {
    i64::try_from(ms).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 100_000;
    const PLAYING: Motion = Motion {
        playing: true,
        rate: 1.0,
    };

    fn reading(position_ms: u64, end_ms: u64) -> TimelineReading {
        TimelineReading {
            start_ms: 0,
            end_ms,
            min_seek_ms: 0,
            max_seek_ms: end_ms,
            position_ms,
            age_ms: 0,
        }
    }

    #[test]
    fn a_playing_session_moves_on_between_reports() {
        let timeline = Timeline::new(reading(30_000, 200_000), NOW);
        assert_eq!(timeline.position_ms(NOW, PLAYING), 30_000);
        assert_eq!(timeline.position_ms(NOW + 1_500, PLAYING), 31_500);
        assert_eq!(timeline.position_ms(NOW + 60_000, PLAYING), 90_000);
        assert_eq!(timeline.reported_ms(), NOW);
    }

    #[test]
    fn a_session_that_stands_still_keeps_its_position() {
        let timeline = Timeline::new(reading(30_000, 200_000), NOW);
        assert_eq!(timeline.position_ms(NOW + 60_000, Motion::STILL), 30_000);
        assert_eq!(
            timeline.position_ms(NOW + 60_000, Motion::new(false, 2.0)),
            30_000
        );
    }

    #[test]
    fn the_age_of_a_report_counts_as_time_played() {
        let old = TimelineReading {
            age_ms: 40_000,
            ..reading(30_000, 200_000)
        };
        let timeline = Timeline::new(old, NOW);
        assert_eq!(timeline.position_ms(NOW, PLAYING), 70_000);
        assert_eq!(timeline.position_ms(NOW, Motion::STILL), 30_000);
    }

    #[test]
    fn a_report_older_than_the_clock_still_counts_in_full() {
        // The app clock started 50 ms ago; the track runs for two minutes.
        let old = TimelineReading {
            age_ms: 120_000,
            ..reading(0, 200_000)
        };
        let timeline = Timeline::new(old, 50);
        assert_eq!(timeline.position_ms(50, PLAYING), 120_000);
        assert_eq!(timeline.position_ms(1_050, PLAYING), 121_000);
    }

    #[test]
    fn the_position_follows_the_playback_speed() {
        let timeline = Timeline::new(reading(30_000, 200_000), NOW);
        assert_eq!(
            timeline.position_ms(NOW + 10_000, Motion::new(true, 2.0)),
            50_000
        );
        assert_eq!(
            timeline.position_ms(NOW + 10_000, Motion::new(true, 0.5)),
            35_000
        );
        assert_eq!(
            timeline.position_ms(NOW + 10_000, Motion::new(true, -1.0)),
            20_000
        );
    }

    #[test]
    fn the_position_never_leaves_the_timeline() {
        let timeline = Timeline::new(reading(190_000, 200_000), NOW);
        assert_eq!(timeline.position_ms(NOW + 60_000, PLAYING), 200_000);
        assert_eq!(timeline.position_ms(u64::MAX, PLAYING), 200_000);
        let rewinding = Motion::new(true, -4.0);
        assert_eq!(timeline.position_ms(NOW + 600_000, rewinding), 0);

        let beyond = Timeline::new(reading(500_000, 200_000), NOW);
        assert_eq!(beyond.position_ms(NOW, Motion::STILL), 200_000);
        let offset = TimelineReading {
            start_ms: 10_000,
            ..reading(2_000, 200_000)
        };
        let before = Timeline::new(offset, NOW);
        assert_eq!(before.position_ms(NOW, Motion::STILL), 10_000);
    }

    #[test]
    fn a_clock_that_jumps_back_never_plays_backwards() {
        let timeline = Timeline::new(reading(30_000, 200_000), NOW);
        assert_eq!(timeline.position_ms(NOW - 5_000, PLAYING), 30_000);
        assert_eq!(timeline.position_ms(0, PLAYING), 30_000);
    }

    #[test]
    fn a_speed_that_makes_no_sense_is_normal_speed() {
        for rate in [0.0, f64::NAN, f64::INFINITY, -f64::INFINITY, 1e-9] {
            assert_eq!(Motion::new(true, rate).rate(), 1.0, "{rate}");
        }
        assert_eq!(Motion::new(true, 1_000.0).rate(), tuning::RATE_MAX);
        assert_eq!(Motion::new(true, -1_000.0).rate(), -tuning::RATE_MAX);
        assert_eq!(Motion::new(true, 1.25).rate(), 1.25);
        assert!(Motion::new(true, 1.0).playing());
        assert!(!Motion::STILL.playing());
    }

    #[test]
    fn a_live_stream_has_no_length_and_no_end() {
        let live = Timeline::new(reading(5_000, 0), NOW);
        assert_eq!(live.duration_ms(), None);
        assert_eq!(live.position_ms(NOW + 1_000, PLAYING), 6_000);
        assert_eq!(live.seek_range(), None);
        assert_eq!(live.clamp_seek(1_000), None);
        assert_eq!(live.at_fraction(0.5), 0);
        assert_eq!(live.fraction_of(5_000), 0.0);
    }

    #[test]
    fn an_end_before_the_start_counts_as_no_length() {
        let odd = TimelineReading {
            start_ms: 9_000,
            ..reading(9_500, 4_000)
        };
        let timeline = Timeline::new(odd, NOW);
        assert_eq!(timeline.duration_ms(), None);
        assert_eq!(timeline.end_ms(), 9_000);
        assert_eq!(timeline.start_ms(), 9_000);
    }

    #[test]
    fn seeking_stays_within_what_the_session_allows() {
        let narrow = TimelineReading {
            min_seek_ms: 20_000,
            max_seek_ms: 90_000,
            ..reading(30_000, 200_000)
        };
        let timeline = Timeline::new(narrow, NOW);
        assert_eq!(timeline.seek_range(), Some((20_000, 90_000)));
        assert_eq!(timeline.clamp_seek(5_000), Some(20_000));
        assert_eq!(timeline.clamp_seek(50_000), Some(50_000));
        assert_eq!(timeline.clamp_seek(150_000), Some(90_000));
    }

    #[test]
    fn an_empty_seek_range_means_the_whole_length() {
        let empty = TimelineReading {
            start_ms: 1_000,
            min_seek_ms: 0,
            max_seek_ms: 0,
            ..reading(30_000, 200_000)
        };
        let timeline = Timeline::new(empty, NOW);
        assert_eq!(timeline.seek_range(), Some((1_000, 200_000)));
        assert_eq!(timeline.clamp_seek(0), Some(1_000));
    }

    #[test]
    fn fractions_map_onto_the_progress_bar() {
        let offset = TimelineReading {
            start_ms: 100_000,
            ..reading(150_000, 300_000)
        };
        let timeline = Timeline::new(offset, NOW);
        assert_eq!(timeline.duration_ms(), Some(200_000));
        assert_eq!(timeline.at_fraction(0.0), 100_000);
        assert_eq!(timeline.at_fraction(0.25), 150_000);
        assert_eq!(timeline.at_fraction(1.0), 300_000);
        assert_eq!(timeline.at_fraction(-3.0), 100_000);
        assert_eq!(timeline.at_fraction(7.0), 300_000);
        assert_eq!(timeline.at_fraction(f32::NAN), 100_000);

        assert_eq!(timeline.fraction_of(100_000), 0.0);
        assert_eq!(timeline.fraction_of(150_000), 0.25);
        assert_eq!(timeline.fraction_of(300_000), 1.0);
        assert_eq!(timeline.fraction_of(0), 0.0);
        assert_eq!(timeline.fraction_of(u64::MAX), 1.0);
    }

    #[test]
    fn settling_fixes_the_position_for_a_change_of_motion() {
        let mut timeline = Timeline::new(reading(30_000, 200_000), NOW);
        // Paused after ten seconds: the position stays where it got to.
        timeline.settle(NOW + 10_000, PLAYING);
        assert_eq!(timeline.position_ms(NOW + 50_000, Motion::STILL), 40_000);
        // Playing again a minute later: the pause does not count.
        timeline.settle(NOW + 70_000, Motion::STILL);
        assert_eq!(timeline.position_ms(NOW + 75_000, PLAYING), 45_000);
    }
}
