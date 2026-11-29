//! Recency ordering for the byte-bounded tile caches.
//!
//! Both the encoded-payload pool and the GPU texture cache evict their least
//! recently used entry when a budget is exceeded. Keeping the access stamp in
//! each map entry answers whether a key is present, but finding the victim
//! then costs a scan of every entry. This index keeps the stamps in a
//! [`BTreeMap`], so the victim is the first entry and recording a use is one
//! removal plus one insertion.
//!
//! The stamp lives in the map entry as well, because that is where the cache
//! reads it; [`RecencyOrder::note`] returns the new stamp so the two stay in
//! step, and every removal from the map must call [`RecencyOrder::forget`]
//! with the stamp it held.

use std::collections::BTreeMap;

/// One monotonic access order over a keyed cache's entries.
#[derive(Debug)]
pub(crate) struct RecencyOrder<Key> {
    /// Access stamp to key. `BTreeMap` iterates by ascending stamp, so the
    /// first entry is the least recently used.
    by_stamp: BTreeMap<u64, Key>,
    /// Source of stamps; strictly increasing, so no two entries share one.
    stamp_counter: u64,
}

impl<Key> RecencyOrder<Key>
where
    Key: Ord + Copy,
{
    /// Starts an empty order.
    pub(crate) fn new() -> Self {
        Self {
            by_stamp: BTreeMap::new(),
            stamp_counter: 0,
        }
    }

    /// Records `key` as the most recently used entry, dropping the stamp it
    /// held before (when it was already ordered), and returns the new stamp
    /// the caller stores in its map entry.
    pub(crate) fn note(&mut self, key: Key, previous_stamp: Option<u64>) -> u64 {
        if let Some(stamp) = previous_stamp {
            self.by_stamp.remove(&stamp);
        }
        self.stamp_counter += 1;
        self.by_stamp.insert(self.stamp_counter, key);
        self.stamp_counter
    }

    /// Drops the entry recorded at `stamp`; every removal from the keyed map
    /// calls this with the stamp the removed entry held.
    pub(crate) fn forget(&mut self, stamp: u64) {
        self.by_stamp.remove(&stamp);
    }

    /// The least recently used key, or `None` when nothing is ordered.
    pub(crate) fn least_recent(&self) -> Option<Key> {
        self.by_stamp.values().next().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::RecencyOrder;

    #[test]
    fn reports_the_least_recently_noted_key_first() {
        let mut order = RecencyOrder::new();
        order.note(10u32, None);
        order.note(20, None);
        order.note(30, None);
        assert_eq!(order.least_recent(), Some(10));
    }

    #[test]
    fn renoting_moves_a_key_to_the_back() {
        let mut order = RecencyOrder::new();
        let first_stamp = order.note(10u32, None);
        order.note(20, None);
        order.note(10, Some(first_stamp));
        assert_eq!(order.least_recent(), Some(20));
    }

    #[test]
    fn forgetting_removes_the_ordered_stamp() {
        let mut order = RecencyOrder::new();
        let first_stamp = order.note(10u32, None);
        order.note(20, None);
        order.forget(first_stamp);
        assert_eq!(order.least_recent(), Some(20));
    }

    #[test]
    fn an_empty_order_has_no_least_recent_key() {
        assert_eq!(RecencyOrder::<u32>::new().least_recent(), None);
    }
}
