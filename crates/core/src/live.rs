//! What goes on at the moment, and how it shares the middle of the bar.
//!
//! Two activities with something to tell have the pill to themselves. The others sit beside it as bubbles, and so does
//! everything that has nothing to tell: it must not push the rest aside.

/// At most so many at once.
pub const MOST: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Live<K> {
    pub id: K,
    /// The smaller, the further in front.
    pub rank: u8,
    /// There is more to say than that it goes on.
    pub tells: bool,
    /// Nothing happens until the user does something.
    pub waits: bool,
}

/// Who is in the pill, and who beside it. `lead` was chosen by the user and comes right after what waits.
pub fn arrange<K: Clone + PartialEq>(mut all: Vec<Live<K>>, lead: Option<&K>) -> (Vec<K>, Vec<K>) {
    all.sort_by_key(|l| (!l.waits, !(l.tells && lead == Some(&l.id)), !l.tells, l.rank));
    all.truncate(MOST);
    let (tell, quiet): (Vec<_>, Vec<_>) = all.into_iter().partition(|l| l.tells || l.waits);
    let mut main: Vec<K> = tell.into_iter().map(|l| l.id).collect();
    let mut rest = main.split_off(main.len().min(2));
    rest.extend(quiet.into_iter().map(|l| l.id));
    (main, rest)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn live(id: char, rank: u8, tells: bool) -> Live<char> {
        Live { id, rank, tells, waits: false }
    }
    fn shown(v: &[Live<char>], lead: Option<char>) -> (String, String) {
        let (a, b) = arrange(v.to_vec(), lead.as_ref());
        (a.into_iter().collect(), b.into_iter().collect())
    }
    fn is(s: (String, String), main: &str, rest: &str) {
        assert_eq!((s.0.as_str(), s.1.as_str()), (main, rest));
    }
    #[test]
    fn two_share_the_pill_and_the_rest_are_bubbles() {
        let all = [live('c', 2, true), live('a', 0, true), live('d', 3, true), live('b', 1, true), live('e', 4, true)];
        is(shown(&all[1..2], None), "a", "");
        is(shown(&all[..2], None), "ac", "");
        is(shown(&all, None), "ab", "cd");
    }
    #[test]
    fn who_has_nothing_to_tell_leaves_the_pill_alone() {
        is(shown(&[live('a', 0, false), live('b', 1, true)], None), "b", "a");
        is(shown(&[live('a', 0, false)], None), "", "a");
        // Not even when it is asked to the front.
        is(shown(&[live('a', 0, false), live('b', 1, true)], Some('a')), "b", "a");
    }
    #[test]
    fn a_bubble_can_change_places() {
        let all = [live('a', 0, true), live('b', 1, true), live('c', 2, true)];
        is(shown(&all, Some('c')), "ca", "b");
        is(shown(&all, Some('x')), "ab", "c");
    }
    #[test]
    fn whoever_waits_comes_first() {
        let asks = Live { waits: true, ..live('w', 9, false) };
        is(shown(&[live('a', 0, true), live('b', 1, true), asks], Some('b')), "wb", "a");
    }
}
