//! Confirmed achievement and stat changes on their way to Steam.
//!
//! Steam can take many seconds to load and store a game's stats, so confirmed changes wait
//! here instead of blocking the pending bar: the user keeps editing and applying while one
//! batch is sent at a time.

use std::collections::{BTreeMap, VecDeque};

use crate::model::StatValue;

/// Changes to one game that are sent together.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    pub app_id: u32,
    /// The account the user saw when confirming; the worker refuses any other.
    pub account_id: Option<u32>,
    pub ach: BTreeMap<String, bool>,
    pub stats: BTreeMap<String, StatValue>,
}

impl Batch {
    fn len(&self) -> usize {
        self.ach.len() + self.stats.len()
    }
}

/// Batches in sending order; the first one may be running.
#[derive(Debug, Default)]
pub struct ApplyQueue {
    batches: VecDeque<Batch>,
    running: bool,
}

impl ApplyQueue {
    /// Adds a batch, joining one for the same game and account that has not started yet.
    pub fn push(&mut self, batch: Batch) {
        let skip = usize::from(self.running);
        match self
            .batches
            .iter_mut()
            .skip(skip)
            .find(|b| b.app_id == batch.app_id && b.account_id == batch.account_id)
        {
            Some(waiting) => {
                waiting.ach.extend(batch.ach);
                waiting.stats.extend(batch.stats);
            }
            None => self.batches.push_back(batch),
        }
    }

    /// Marks the first batch as running and returns a copy to send.
    pub fn start_next(&mut self) -> Option<Batch> {
        if self.running {
            return None;
        }
        let batch = self.batches.front()?.clone();
        self.running = true;
        Some(batch)
    }

    /// Removes the batch that was running.
    pub fn finish(&mut self) -> Option<Batch> {
        if !std::mem::take(&mut self.running) {
            return None;
        }
        self.batches.pop_front()
    }

    /// Removes every batch that has not started.
    pub fn take_waiting(&mut self) -> Vec<Batch> {
        self.batches.drain(usize::from(self.running)..).collect()
    }

    pub fn has_waiting(&self) -> bool {
        self.batches.len() > usize::from(self.running)
    }

    /// How many changes to `app_id` are waiting or running.
    pub fn count(&self, app_id: u32) -> usize {
        self.of(app_id).map(Batch::len).sum()
    }

    /// The newest queued state of an achievement.
    pub fn achievement(&self, app_id: u32, id: &str) -> Option<bool> {
        self.of(app_id).rev().find_map(|b| b.ach.get(id).copied())
    }

    /// The newest queued value of a stat.
    pub fn stat(&self, app_id: u32, id: &str) -> Option<StatValue> {
        self.of(app_id).rev().find_map(|b| b.stats.get(id).copied())
    }

    fn of(&self, app_id: u32) -> impl DoubleEndedIterator<Item = &Batch> {
        self.batches.iter().filter(move |b| b.app_id == app_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch(app_id: u32, id: &str, unlocked: bool) -> Batch {
        Batch {
            app_id,
            account_id: Some(1),
            ach: BTreeMap::from([(id.to_owned(), unlocked)]),
            stats: BTreeMap::new(),
        }
    }

    #[test]
    fn changes_confirmed_during_a_send_wait_for_the_next_one() {
        let mut q = ApplyQueue::default();
        q.push(batch(10, "A", true));
        assert_eq!(q.start_next(), Some(batch(10, "A", true)));
        q.push(batch(10, "A", false));
        assert_eq!(q.start_next(), None, "one send at a time");
        assert_eq!(q.achievement(10, "A"), Some(false), "the newest state wins");
        assert_eq!(q.finish(), Some(batch(10, "A", true)));
        assert_eq!(q.start_next(), Some(batch(10, "A", false)));
        q.finish();
        assert_eq!(q.count(10), 0);
        assert_eq!(q.achievement(10, "A"), None);
    }

    #[test]
    fn waiting_batches_join_per_game() {
        let mut q = ApplyQueue::default();
        q.push(batch(10, "A", true));
        q.start_next();
        q.push(batch(10, "B", true));
        q.push(batch(20, "A", true));
        q.push(batch(10, "C", true));
        assert_eq!(q.count(10), 3);
        assert_eq!(q.count(20), 1);
        let waiting = q.take_waiting();
        assert_eq!(waiting.len(), 2);
        assert_eq!(waiting[0].ach.len(), 2);
        assert!(!q.has_waiting());
        assert!(q.finish().is_some(), "the running batch stays");
    }

    #[test]
    fn accounts_are_never_mixed() {
        let mut q = ApplyQueue::default();
        q.push(batch(10, "A", true));
        q.push(Batch {
            account_id: Some(2),
            ..batch(10, "B", true)
        });
        assert_eq!(q.take_waiting().len(), 2);
    }
}
