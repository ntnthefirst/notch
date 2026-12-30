//! The icons that are ready to draw, kept within fixed bounds.
//!
//! When the cache is full, what was drawn longest ago makes room. An app
//! that turned out to have no icon is remembered too, so it is not asked
//! for again every time its tile is drawn.

use std::collections::HashMap;
use std::sync::Arc;

use super::system::Wanted;
use crate::platform::bitmap::Pixels;

/// What is known about an icon that was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Icon(Arc<Pixels>),
    /// Windows has no icon for it.
    Nothing,
}

impl Found {
    fn bytes(&self) -> usize {
        match self {
            Self::Icon(pixels) => pixels.bytes().len(),
            Self::Nothing => 0,
        }
    }
}

struct Kept {
    found: Found,
    /// The turn at which it was last looked at.
    used: u64,
}

pub struct Cache {
    kept: HashMap<Wanted, Kept>,
    bytes: usize,
    turn: u64,
    max_icons: usize,
    max_bytes: usize,
}

impl Cache {
    /// A cache that never holds more than `max_icons` entries or
    /// `max_bytes` bytes of pixels.
    pub fn new(max_icons: usize, max_bytes: usize) -> Self {
        Self {
            kept: HashMap::new(),
            bytes: 0,
            turn: 0,
            max_icons,
            max_bytes,
        }
    }

    pub fn len(&self) -> usize {
        self.kept.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    /// The bytes of pixels held.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// What is known about `wanted`. Looking counts as use.
    pub fn get(&mut self, wanted: &Wanted) -> Option<Found> {
        self.turn += 1;
        let kept = self.kept.get_mut(wanted)?;
        kept.used = self.turn;
        Some(kept.found.clone())
    }

    /// Remembers what was found, and lets go of what was used longest ago
    /// until the cache is within its bounds again. A picture that alone is
    /// over the bounds is not kept at all.
    pub fn put(&mut self, wanted: Wanted, found: Found) {
        self.turn += 1;
        self.remove(&wanted);
        if found.bytes() > self.max_bytes || self.max_icons == 0 {
            return;
        }
        self.bytes += found.bytes();
        let used = self.turn;
        self.kept.insert(wanted, Kept { found, used });
        while self.kept.len() > self.max_icons || self.bytes > self.max_bytes {
            let oldest = self
                .kept
                .iter()
                .min_by_key(|(_, kept)| kept.used)
                .map(|(wanted, _)| wanted.clone());
            match oldest {
                Some(wanted) => self.remove(&wanted),
                None => break,
            }
        }
    }

    /// Lets go of everything.
    pub fn clear(&mut self) {
        self.kept.clear();
        self.bytes = 0;
    }

    fn remove(&mut self, wanted: &Wanted) {
        if let Some(kept) = self.kept.remove(wanted) {
            self.bytes -= kept.found.bytes();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::system::Source;
    use super::*;

    fn wanted(name: &str) -> Wanted {
        Wanted {
            source: Source::Shell(name.to_owned()),
            side: 16,
        }
    }

    /// An icon with `count` pixels.
    fn icon(count: u32) -> Found {
        let pixels = Pixels::new(count, 1, vec![0; count as usize * 4]).unwrap();
        Found::Icon(Arc::new(pixels))
    }

    #[test]
    fn what_was_put_is_found_again() {
        let mut cache = Cache::new(4, 1_000);
        assert_eq!(cache.get(&wanted("a")), None);
        cache.put(wanted("a"), icon(2));
        cache.put(wanted("b"), Found::Nothing);
        assert_eq!(cache.get(&wanted("a")), Some(icon(2)));
        assert_eq!(cache.get(&wanted("b")), Some(Found::Nothing));
        assert_eq!((cache.len(), cache.bytes()), (2, 8));
    }

    #[test]
    fn the_same_app_at_another_size_is_another_icon() {
        let mut cache = Cache::new(4, 1_000);
        cache.put(wanted("a"), icon(2));
        let larger = Wanted {
            side: 32,
            ..wanted("a")
        };
        assert_eq!(cache.get(&larger), None);
    }

    #[test]
    fn the_number_of_icons_is_bounded() {
        let mut cache = Cache::new(3, 1_000);
        for name in ["a", "b", "c", "d", "e"] {
            cache.put(wanted(name), icon(1));
            assert!(cache.len() <= 3);
        }
        assert_eq!(cache.get(&wanted("a")), None);
        assert_eq!(cache.get(&wanted("b")), None);
        assert!(cache.get(&wanted("e")).is_some());
    }

    #[test]
    fn the_bytes_are_bounded() {
        let mut cache = Cache::new(100, 40);
        for name in ["a", "b", "c", "d"] {
            cache.put(wanted(name), icon(4));
            assert!(cache.bytes() <= 40);
        }
        // Two of 16 bytes fit in 40, a third does not.
        assert_eq!((cache.len(), cache.bytes()), (2, 32));
        assert!(cache.get(&wanted("d")).is_some());
        assert!(cache.get(&wanted("c")).is_some());
    }

    #[test]
    fn what_was_used_longest_ago_goes_first() {
        let mut cache = Cache::new(2, 1_000);
        cache.put(wanted("a"), icon(1));
        cache.put(wanted("b"), icon(1));
        assert!(cache.get(&wanted("a")).is_some());
        cache.put(wanted("c"), icon(1));
        assert!(cache.get(&wanted("a")).is_some());
        assert_eq!(cache.get(&wanted("b")), None);
    }

    #[test]
    fn a_picture_over_the_bounds_is_not_kept() {
        let mut cache = Cache::new(4, 8);
        cache.put(wanted("a"), icon(2));
        cache.put(wanted("large"), icon(3));
        assert_eq!(cache.get(&wanted("large")), None);
        assert!(cache.get(&wanted("a")).is_some());
    }

    #[test]
    fn putting_again_replaces_and_keeps_the_count_of_bytes_right() {
        let mut cache = Cache::new(4, 1_000);
        cache.put(wanted("a"), icon(5));
        cache.put(wanted("a"), icon(2));
        cache.put(wanted("a"), Found::Nothing);
        assert_eq!((cache.len(), cache.bytes()), (1, 0));
    }

    #[test]
    fn clearing_lets_go_of_everything() {
        let mut cache = Cache::new(4, 1_000);
        cache.put(wanted("a"), icon(5));
        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.bytes(), 0);
        assert_eq!(cache.get(&wanted("a")), None);
    }
}
