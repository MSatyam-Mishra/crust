//! The extent bookkeeping behind a virtualized list.
//!
//! A virtualized `ListView` only builds the items that can be seen, so it needs
//! to answer two questions without touching every item: *how long is the whole
//! list?* and *which item is at this scroll offset?*
//!
//! [`ExtentCache`] answers both. Items that have been laid out at least once
//! contribute their real extent; the rest are assumed to be the average of the
//! ones already measured. As the user scrolls, more items get measured and the
//! estimate converges on the truth.

/// The extent assumed for items that have never been laid out, before anything
/// at all has been measured. Roughly a Material list tile.
const INITIAL_GUESS: f32 = 56.0;

/// Remembers how long each item of a list turned out to be.
pub(crate) struct ExtentCache {
    /// `None` for items that have not been laid out yet.
    extents: Vec<Option<f32>>,
    known_sum: f32,
    known_count: usize,
    /// Running offsets of every item, rebuilt only when an extent changes.
    prefix: Vec<f32>,
    prefix_dirty: bool,
    /// Set when the caller promised every item has the same extent. Then no
    /// measuring happens at all and every query is O(1), however long the list.
    fixed: Option<f32>,
}

impl ExtentCache {
    pub fn new() -> ExtentCache {
        ExtentCache {
            extents: Vec::new(),
            known_sum: 0.0,
            known_count: 0,
            prefix: Vec::new(),
            prefix_dirty: true,
            fixed: None,
        }
    }

    /// Declares that every item has exactly `extent`, so nothing needs
    /// measuring. `None` goes back to learning extents from layout.
    pub fn set_fixed(&mut self, extent: Option<f32>) {
        if self.fixed != extent {
            self.fixed = extent;
            self.prefix_dirty = true;
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.extents.len()
    }

    /// Grows or shrinks to `count` items, keeping what is already known about
    /// the items that remain.
    pub fn resize(&mut self, count: usize) {
        if self.extents.len() == count {
            return;
        }
        for dropped in self.extents.iter().skip(count).flatten() {
            self.known_sum -= dropped;
            self.known_count -= 1;
        }
        self.extents.resize(count, None);
        self.prefix_dirty = true;
    }

    /// Forgets every measurement (the item builder changed, so old sizes mean nothing).
    pub fn clear(&mut self) {
        self.extents.iter_mut().for_each(|e| *e = None);
        self.known_sum = 0.0;
        self.known_count = 0;
        self.prefix_dirty = true;
    }

    /// The extent to assume for an item that has not been laid out.
    pub fn estimate(&self) -> f32 {
        if let Some(e) = self.fixed {
            return e;
        }
        if self.known_count == 0 {
            INITIAL_GUESS
        } else {
            self.known_sum / self.known_count as f32
        }
    }

    /// Records the measured extent of item `index`. Returns whether this
    /// changed what the cache believes, meaning offsets need recomputing.
    pub fn set(&mut self, index: usize, extent: f32) -> bool {
        if self.fixed.is_some() {
            return false;
        }
        let Some(slot) = self.extents.get_mut(index) else { return false };
        match *slot {
            Some(old) if (old - extent).abs() < 0.01 => return false,
            Some(old) => {
                self.known_sum += extent - old;
            }
            None => {
                self.known_sum += extent;
                self.known_count += 1;
            }
        }
        *slot = Some(extent);
        self.prefix_dirty = true;
        true
    }

    #[cfg(test)]
    pub fn extent_of(&self, index: usize) -> f32 {
        if let Some(e) = self.fixed {
            return e;
        }
        self.extents.get(index).copied().flatten().unwrap_or_else(|| self.estimate())
    }

    fn rebuild_prefix(&mut self) {
        if !self.prefix_dirty {
            return;
        }
        let estimate = self.estimate();
        self.prefix.clear();
        self.prefix.reserve(self.extents.len() + 1);
        let mut running = 0.0;
        self.prefix.push(0.0);
        for e in &self.extents {
            running += e.unwrap_or(estimate);
            self.prefix.push(running);
        }
        self.prefix_dirty = false;
    }

    /// Distance from the start of the list to the start of item `index`.
    pub fn offset_of(&mut self, index: usize) -> f32 {
        if let Some(e) = self.fixed {
            return index.min(self.extents.len()) as f32 * e;
        }
        self.rebuild_prefix();
        self.prefix.get(index.min(self.extents.len())).copied().unwrap_or(0.0)
    }

    /// The total length of the list, real where known and estimated elsewhere.
    pub fn total(&mut self) -> f32 {
        self.offset_of(self.extents.len())
    }

    /// The index of the item containing `offset`, clamped to the list.
    pub fn index_at(&mut self, offset: f32) -> usize {
        if self.extents.is_empty() {
            return 0;
        }
        if let Some(e) = self.fixed {
            if e <= 0.0 {
                return 0;
            }
            return ((offset.max(0.0) / e) as usize).min(self.extents.len() - 1);
        }
        self.rebuild_prefix();
        let offset = offset.max(0.0);
        // prefix is sorted, so binary search finds the item straight away.
        match self.prefix.binary_search_by(|p| p.partial_cmp(&offset).unwrap_or(std::cmp::Ordering::Less)) {
            Ok(i) => i.min(self.extents.len() - 1),
            Err(i) => i.saturating_sub(1).min(self.extents.len() - 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unmeasured_list_uses_the_initial_guess() {
        let mut c = ExtentCache::new();
        c.resize(100);
        assert_eq!(c.total(), 100.0 * INITIAL_GUESS);
        assert_eq!(c.index_at(INITIAL_GUESS * 10.5), 10);
    }

    #[test]
    fn measured_items_replace_the_estimate() {
        let mut c = ExtentCache::new();
        c.resize(10);
        assert!(c.set(0, 100.0));
        assert!(c.set(1, 100.0));
        // Two items of 100 make 100 the estimate for the other eight.
        assert_eq!(c.estimate(), 100.0);
        assert_eq!(c.total(), 1000.0);
        assert_eq!(c.offset_of(3), 300.0);
    }

    #[test]
    fn setting_the_same_extent_twice_is_not_a_change() {
        let mut c = ExtentCache::new();
        c.resize(4);
        assert!(c.set(2, 40.0));
        assert!(!c.set(2, 40.0));
        assert!(c.set(2, 41.0));
    }

    #[test]
    fn index_at_finds_the_item_under_an_offset() {
        let mut c = ExtentCache::new();
        c.resize(4);
        c.set(0, 10.0);
        c.set(1, 20.0);
        c.set(2, 30.0);
        c.set(3, 40.0);
        assert_eq!(c.index_at(0.0), 0);
        assert_eq!(c.index_at(9.9), 0);
        assert_eq!(c.index_at(10.0), 1);
        assert_eq!(c.index_at(29.9), 1);
        assert_eq!(c.index_at(30.0), 2);
        assert_eq!(c.index_at(59.9), 2);
        assert_eq!(c.index_at(60.0), 3);
        // Past the end clamps to the last item.
        assert_eq!(c.index_at(10_000.0), 3);
    }

    #[test]
    fn shrinking_forgets_the_items_that_went_away() {
        let mut c = ExtentCache::new();
        c.resize(3);
        c.set(0, 10.0);
        c.set(1, 10.0);
        c.set(2, 100.0);
        c.resize(2);
        assert_eq!(c.len(), 2);
        assert_eq!(c.estimate(), 10.0);
        assert_eq!(c.total(), 20.0);
    }

    #[test]
    fn growing_keeps_what_was_measured() {
        let mut c = ExtentCache::new();
        c.resize(2);
        c.set(0, 50.0);
        c.set(1, 50.0);
        c.resize(4);
        assert_eq!(c.total(), 200.0, "the new items should take the measured average");
    }

    #[test]
    fn clearing_drops_every_measurement() {
        let mut c = ExtentCache::new();
        c.resize(2);
        c.set(0, 500.0);
        c.clear();
        assert_eq!(c.estimate(), INITIAL_GUESS);
    }

    #[test]
    fn a_fixed_extent_needs_no_measuring() {
        let mut c = ExtentCache::new();
        c.resize(1_000_000);
        c.set_fixed(Some(40.0));
        assert_eq!(c.total(), 40_000_000.0);
        assert_eq!(c.index_at(4000.0), 100);
        // Layout still reports extents; the cache ignores them.
        assert!(!c.set(5, 999.0));
        assert_eq!(c.extent_of(5), 40.0);
    }

    #[test]
    fn an_empty_list_has_no_offsets() {
        let mut c = ExtentCache::new();
        assert_eq!(c.total(), 0.0);
        assert_eq!(c.index_at(100.0), 0);
    }
}
