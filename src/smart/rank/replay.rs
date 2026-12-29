//! Test support: replays a timeline of signals through the ranking.

use super::*;
use crate::theme::clock::MINUTE_MS;

pub(super) const MIN: i64 = MINUTE_MS as i64;
pub(super) const TICK_MS: u64 = 100;

pub(super) fn quiet() -> Signals {
    Signals::default()
}

pub(super) fn music() -> Signals {
    Signals {
        music: Some(Music::Playing),
        ..quiet()
    }
}

/// Replays a timeline step by step, feeding each answer into the next call.
pub(super) struct Replay {
    pub shown: Option<Shown>,
    pub small_switches: u32,
    pub tile_switches: u32,
    /// The shortest time the small notch showed anything before moving on.
    pub shortest_stay_ms: u64,
}

impl Replay {
    pub fn new() -> Self {
        Self {
            shown: None,
            small_switches: 0,
            tile_switches: 0,
            shortest_stay_ms: u64::MAX,
        }
    }

    pub fn at(&mut self, now_ms: u64, signals: &Signals) -> (Topic, Topic) {
        let next = rank(signals, self.shown, now_ms);
        if let Some(before) = self.shown {
            if before.small.topic != next.small.topic {
                self.small_switches += 1;
                let stay = now_ms - before.small.since_ms;
                self.shortest_stay_ms = self.shortest_stay_ms.min(stay);
            }
            self.tile_switches += u32::from(before.tile.topic != next.tile.topic);
        }
        let asking = Topic::ALL
            .iter()
            .filter(|topic| signals.rating(**topic).is_some())
            .count();
        assert!(
            next.small.topic != next.tile.topic || asking == 1,
            "both slots show {:?} at {now_ms} ms while {asking} topics ask",
            next.small.topic
        );
        self.shown = Some(next);
        (next.small.topic, next.tile.topic)
    }

    pub fn small(&self) -> Slot {
        self.shown.unwrap().small
    }
}

/// Repeatable noise, so a noisy timeline is the same on every run.
pub(super) struct Noise(pub u64);

impl Noise {
    pub fn percent(&mut self, chance: u64) -> bool {
        // Xorshift: enough to scatter flips over a timeline.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % 100 < chance
    }
}
