//! A bounded store of laid-out texts.
//!
//! Looking a text up allocates nothing: the key is a hash of the string and
//! of how it is set, and the string is only copied when a new layout is put
//! in. When the store is full, the layout that went unused the longest
//! makes room.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::{Fit, Lines, TextAlign};
use crate::theme::TextStyle;
use crate::theme::typography::Weight;

/// Everything besides the string that makes one layout differ from another.
/// Sizes are kept as their bits, so they compare and hash exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Setting {
    size: u32,
    line: u32,
    weight: Weight,
    tabular: bool,
    width: u32,
    lines: Lines,
    align: TextAlign,
}

impl Setting {
    /// `style` is the style as it is set, after the text size setting of
    /// Windows was applied.
    pub(super) fn new(style: &TextStyle, fit: &Fit) -> Self {
        Self {
            size: style.size.to_bits(),
            line: style.line.to_bits(),
            weight: style.weight,
            tabular: style.tabular,
            width: fit.width.to_bits(),
            lines: fit.lines,
            align: fit.align,
        }
    }
}

struct Entry<V> {
    text: Box<str>,
    setting: Setting,
    value: V,
    /// When the entry was last asked for, on the store's own counter.
    used: u64,
}

pub(super) struct Cache<V> {
    entries: HashMap<u64, Entry<V>>,
    capacity: usize,
    counter: u64,
}

impl<V: Clone> Cache<V> {
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            capacity: capacity.max(1),
            counter: 0,
        }
    }

    pub(super) fn get(&mut self, text: &str, setting: &Setting) -> Option<V> {
        self.counter += 1;
        let entry = self.entries.get_mut(&key(text, setting))?;
        // Two texts can share a hash. Then the newer one simply replaces
        // the older when it is put in.
        if entry.setting != *setting || &*entry.text != text {
            return None;
        }
        entry.used = self.counter;
        Some(entry.value.clone())
    }

    pub(super) fn insert(&mut self, text: &str, setting: Setting, value: V) {
        let key = key(text, &setting);
        if self.entries.len() >= self.capacity && !self.entries.contains_key(&key) {
            self.drop_oldest();
        }
        self.counter += 1;
        let entry = Entry {
            text: text.into(),
            setting,
            value,
            used: self.counter,
        };
        self.entries.insert(key, entry);
    }

    fn drop_oldest(&mut self) {
        let oldest = self
            .entries
            .iter()
            .min_by_key(|(_, entry)| entry.used)
            .map(|(key, _)| *key);
        if let Some(key) = oldest {
            self.entries.remove(&key);
        }
    }

    /// Forgets every layout and gives the memory back.
    pub(super) fn clear(&mut self) {
        self.entries = HashMap::new();
    }

    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }
}

fn key(text: &str, setting: &Setting) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    setting.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::typography::{BODY, CAPTION};

    fn setting(style: &TextStyle, width: f32) -> Setting {
        Setting::new(style, &Fit::line(width))
    }

    #[test]
    fn a_text_is_found_again_under_the_same_setting_only() {
        let mut cache = Cache::new(8);
        cache.insert("Vandaag", setting(&BODY, 100.0), 1);
        assert_eq!(cache.get("Vandaag", &setting(&BODY, 100.0)), Some(1));
        assert_eq!(cache.get("Vandaag", &setting(&BODY, 101.0)), None);
        assert_eq!(cache.get("Vandaag", &setting(&CAPTION, 100.0)), None);
        assert_eq!(cache.get("Vandaag", &setting(&BODY.strong(), 100.0)), None);
        assert_eq!(cache.get("Vandaag", &setting(&BODY.tabular(), 100.0)), None);
        assert_eq!(cache.get("Morgen", &setting(&BODY, 100.0)), None);
    }

    #[test]
    fn the_room_a_text_gets_is_part_of_the_setting() {
        let mut cache = Cache::new(8);
        let line = Setting::new(&BODY, &Fit::line(80.0));
        cache.insert("a", line, 1);
        for other in [
            Fit::lines(80.0, 2),
            Fit::wrap(80.0),
            Fit::line(80.0).centered(),
        ] {
            assert_eq!(cache.get("a", &Setting::new(&BODY, &other)), None);
        }
        assert_eq!(cache.get("a", &line), Some(1));
    }

    #[test]
    fn it_never_holds_more_than_its_capacity() {
        let mut cache = Cache::new(3);
        for (number, text) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
            cache.insert(text, setting(&BODY, 10.0), number);
            assert!(cache.len() <= 3);
        }
        assert_eq!(cache.len(), 3);
    }

    #[test]
    fn the_one_unused_the_longest_makes_room() {
        let mut cache = Cache::new(2);
        let body = setting(&BODY, 10.0);
        cache.insert("a", body, 1);
        cache.insert("b", body, 2);
        // "a" is asked for again, so "b" is now the oldest.
        assert_eq!(cache.get("a", &body), Some(1));
        cache.insert("c", body, 3);
        assert_eq!(cache.get("b", &body), None);
        assert_eq!(cache.get("a", &body), Some(1));
        assert_eq!(cache.get("c", &body), Some(3));
    }

    #[test]
    fn putting_a_text_in_again_replaces_it_without_dropping_another() {
        let mut cache = Cache::new(2);
        let body = setting(&BODY, 10.0);
        cache.insert("a", body, 1);
        cache.insert("b", body, 2);
        cache.insert("a", body, 7);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get("a", &body), Some(7));
        assert_eq!(cache.get("b", &body), Some(2));
    }

    #[test]
    fn clearing_empties_it() {
        let mut cache = Cache::new(4);
        cache.insert("a", setting(&BODY, 10.0), 1);
        cache.clear();
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.get("a", &setting(&BODY, 10.0)), None);
    }
}
