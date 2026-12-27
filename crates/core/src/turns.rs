//! Notifications that arrive together: they take turns in the pill, and lie in heaps in the list.
use std::collections::VecDeque;

/// So many wait at most. Whatever does not fit is still in the list.
const MOST: usize = 5;
/// How long one is shown while others wait, in seconds.
const SHORT: u32 = 3;

/// What waits for its turn. The key says who wrote: a second message of theirs takes the place of the first.
#[derive(Clone, Debug)]
pub struct Turns<K, T>(VecDeque<(K, T)>);
impl<K, T> Default for Turns<K, T> {
    fn default() -> Self {
        Turns(VecDeque::new())
    }
}
impl<K: PartialEq, T> Turns<K, T> {
    pub fn push(&mut self, who: K, what: T) {
        if let Some(x) = self.0.iter_mut().find(|x| x.0 == who) {
            x.1 = what;
            return;
        }
        if self.0.len() == MOST {
            self.0.pop_front();
        }
        self.0.push_back((who, what));
    }
    pub fn take(&mut self) -> Option<T> {
        self.0.pop_front().map(|x| x.1)
    }
    pub fn keep(&mut self, mut wanted: impl FnMut(&T) -> bool) {
        self.0.retain(|x| wanted(&x.1));
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn waiting(&self) -> usize {
        self.0.len()
    }
    /// For how many seconds to show one now, of the `secs` it would get on its own.
    pub fn seconds(&self, secs: u32) -> u32 {
        if self.0.is_empty() {
            secs
        } else {
            secs.min(SHORT)
        }
    }
}

/// Put what belongs together on one heap: places in the list, in the order they have there.
pub fn heaps<K: PartialEq>(keys: impl IntoIterator<Item = K>) -> Vec<Vec<usize>> {
    let mut out: Vec<(K, Vec<usize>)> = vec![];
    for (i, k) in keys.into_iter().enumerate() {
        match out.iter_mut().find(|h| h.0 == k) {
            Some(h) => h.1.push(i),
            None => out.push((k, vec![i])),
        }
    }
    out.into_iter().map(|h| h.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_skipped() {
        let mut t = Turns::default();
        assert_eq!(t.seconds(6), 6);
        for (k, v) in [("ann", 1), ("ben", 2), ("cat", 3)] {
            t.push(k, v);
        }
        assert_eq!((t.waiting(), t.seconds(6), t.seconds(2)), (3, 3, 2));
        assert_eq!([t.take(), t.take(), t.take(), t.take()], [Some(1), Some(2), Some(3), None]);
    }
    #[test]
    fn who_writes_twice_waits_once() {
        let mut t = Turns::default();
        for (k, v) in [("ann", 1), ("ben", 2), ("ann", 3)] {
            t.push(k, v);
        }
        assert_eq!([t.take(), t.take(), t.take()], [Some(3), Some(2), None]);
    }
    #[test]
    fn a_flood_ends() {
        let mut t = Turns::default();
        (0..100).for_each(|i| t.push(i, i));
        assert_eq!((t.waiting(), t.take()), (MOST, Some(95)));
    }
    #[test]
    fn what_is_gone_gets_no_turn() {
        let mut t = Turns::default();
        (0..4).for_each(|i| t.push(i, i));
        t.keep(|i| i % 2 == 1);
        assert_eq!([t.take(), t.take(), t.take()], [Some(1), Some(3), None]);
    }
    #[test]
    fn heaps_keep_the_order() {
        assert_eq!(heaps(["mail", "chat", "mail", "news", "chat"]), [vec![0, 2], vec![1, 4], vec![3]]);
        assert!(heaps(Vec::<u8>::new()).is_empty());
    }
}
