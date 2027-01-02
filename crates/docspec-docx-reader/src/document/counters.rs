//! Paragraph counters of the numbered lists in a document.

use core::cmp::Ordering;
use std::collections::HashMap;

use crate::numbering::LEVEL_COUNT;

/// The current number of every level of every list used so far.
///
/// Holds one fixed-size entry per list, so its size depends on the number of
/// lists and not on the number of list items.
#[derive(Debug, Default)]
pub(crate) struct ListCounters {
    /// Maps numId to the number of the last paragraph at each level. A level
    /// that has not started, or has to restart, is 0.
    lists: HashMap<u32, [u64; LEVEL_COUNT]>,
}

impl ListCounters {
    /// Counts a paragraph at level `ilvl` of list `num_id` and returns its number.
    ///
    /// - The paragraph's own level goes up by one.
    /// - A shallower level that has not started is started, because Word shows
    ///   the skipped levels as if they had an item: levels 0, 2, 1 are numbered
    ///   "1", "1.a.I", "1.b".
    /// - A deeper level restarts if `restarts` returns `true` for it.
    pub(crate) fn count<F>(&mut self, num_id: u32, ilvl: u32, restarts: F) -> u64
    where
        F: Fn(u32) -> bool,
    {
        let mut number = 0;
        let counters = self.lists.entry(num_id).or_default();
        for (level, counter) in (0..).zip(counters.iter_mut()) {
            match level.cmp(&ilvl) {
                Ordering::Less => *counter = core::cmp::max(*counter, 1),
                Ordering::Equal => {
                    *counter = counter.saturating_add(1);
                    number = *counter;
                }
                Ordering::Greater if restarts(level) => *counter = 0,
                Ordering::Greater => {}
            }
        }
        number
    }

    /// The number of the last paragraph at level `ilvl` of list `num_id`, or 0
    /// if the level has not started.
    pub(crate) fn number(&self, num_id: u32, ilvl: u32) -> u64 {
        self.lists
            .get(&num_id)
            .zip(usize::try_from(ilvl).ok())
            .and_then(|(counters, index)| counters.get(index))
            .copied()
            .unwrap_or_default()
    }
}
