//! What is kept in memory, bounded both in bytes and in number.
//!
//! When something has to go, it is what was used longest ago. The list is
//! short enough that a plain vector, searched from one end, is the
//! simplest thing that works.

pub(super) struct Cache<K, V> {
    /// Least recently used first.
    entries: Vec<Entry<K, V>>,
    bytes: usize,
    max_bytes: usize,
    max_entries: usize,
}

struct Entry<K, V> {
    key: K,
    value: V,
    bytes: usize,
}

impl<K: PartialEq, V> Cache<K, V> {
    pub(super) const fn new(max_bytes: usize, max_entries: usize) -> Self {
        Self {
            entries: Vec::new(),
            bytes: 0,
            max_bytes,
            max_entries,
        }
    }

    /// The value kept under `key`, which counts as a use of it.
    pub(super) fn get(&mut self, key: &K) -> Option<&V> {
        let index = self.entries.iter().position(|entry| entry.key == *key)?;
        let entry = self.entries.remove(index);
        self.entries.push(entry);
        self.entries.last().map(|entry| &entry.value)
    }

    /// Keeps `value`, which takes `bytes` of memory, in place of whatever
    /// was kept under `key`. Older values go until everything fits. A
    /// value that would not fit by itself is not kept at all.
    pub(super) fn put(&mut self, key: K, value: V, bytes: usize) {
        self.remove_where(|kept| *kept == key);
        if bytes > self.max_bytes || self.max_entries == 0 {
            return;
        }
        self.bytes += bytes;
        self.entries.push(Entry { key, value, bytes });
        while self.bytes > self.max_bytes || self.entries.len() > self.max_entries {
            let oldest = self.entries.remove(0);
            self.bytes -= oldest.bytes;
        }
    }

    /// Lets go of every value whose key `gone` picks out.
    pub(super) fn remove_where(&mut self, gone: impl Fn(&K) -> bool) {
        self.entries.retain(|entry| !gone(&entry.key));
        self.bytes = self.entries.iter().map(|entry| entry.bytes).sum();
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }

    /// Bytes of memory the kept values take together.
    pub(super) const fn bytes(&self) -> usize {
        self.bytes
    }

    #[cfg(test)]
    pub(super) const fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(cache: &Cache<&'static str, u32>) -> Vec<&'static str> {
        cache.entries.iter().map(|entry| entry.key).collect()
    }

    #[test]
    fn what_was_put_in_comes_out() {
        let mut cache = Cache::new(100, 10);
        cache.put("a", 1, 10);
        cache.put("b", 2, 20);
        assert_eq!(cache.get(&"a"), Some(&1));
        assert_eq!(cache.get(&"b"), Some(&2));
        assert_eq!(cache.get(&"c"), None);
        assert_eq!((cache.len(), cache.bytes()), (2, 30));
    }

    #[test]
    fn the_same_key_again_replaces_the_value() {
        let mut cache = Cache::new(100, 10);
        cache.put("a", 1, 60);
        cache.put("a", 2, 70);
        assert_eq!(cache.get(&"a"), Some(&2));
        assert_eq!((cache.len(), cache.bytes()), (1, 70));
    }

    #[test]
    fn the_oldest_go_when_the_bytes_run_out() {
        let mut cache = Cache::new(100, 10);
        cache.put("a", 1, 40);
        cache.put("b", 2, 40);
        cache.put("c", 3, 40);
        assert_eq!(keys(&cache), ["b", "c"]);
        assert_eq!(cache.bytes(), 80);
        // One large value can push out several small ones.
        cache.put("d", 4, 100);
        assert_eq!(keys(&cache), ["d"]);
        assert_eq!(cache.bytes(), 100);
    }

    #[test]
    fn the_oldest_go_when_there_are_too_many() {
        let mut cache = Cache::new(100, 2);
        cache.put("a", 1, 0);
        cache.put("b", 2, 0);
        cache.put("c", 3, 0);
        assert_eq!(keys(&cache), ["b", "c"]);
    }

    #[test]
    fn using_a_value_keeps_it_longer() {
        let mut cache = Cache::new(100, 2);
        cache.put("a", 1, 10);
        cache.put("b", 2, 10);
        assert_eq!(cache.get(&"a"), Some(&1));
        cache.put("c", 3, 10);
        assert_eq!(keys(&cache), ["a", "c"]);
    }

    #[test]
    fn a_value_too_large_for_the_whole_cache_is_not_kept() {
        let mut cache = Cache::new(100, 10);
        cache.put("a", 1, 50);
        cache.put("b", 2, 101);
        assert_eq!(keys(&cache), ["a"]);
        // Nor does it leave the value it would have replaced.
        cache.put("a", 3, 101);
        assert_eq!((cache.len(), cache.bytes()), (0, 0));
    }

    #[test]
    fn a_cache_without_room_keeps_nothing() {
        let mut cache = Cache::new(100, 0);
        cache.put("a", 1, 0);
        assert_eq!(cache.len(), 0);
    }

    #[test]
    fn values_can_be_let_go_by_key_or_all_at_once() {
        let mut cache = Cache::new(100, 10);
        cache.put("a", 1, 10);
        cache.put("ab", 2, 20);
        cache.put("b", 3, 30);
        cache.remove_where(|key| key.starts_with('a'));
        assert_eq!(keys(&cache), ["b"]);
        assert_eq!(cache.bytes(), 30);
        cache.clear();
        assert_eq!((cache.len(), cache.bytes()), (0, 0));
    }
}
