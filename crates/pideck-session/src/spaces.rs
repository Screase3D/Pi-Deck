//! Groups of windows. Only one of them is on the screen, the windows of the
//! others are put away. Which window belongs where is only known here, the
//! compositor just sees windows that are minimised.
//!
//! They have the numbers 1, 2, 3 without gaps. One without windows goes away
//! as soon as nobody is there, so there is nothing to tidy up.

use std::collections::BTreeMap;

/// More than anybody keeps in mind.
pub const MOST: u32 = 6;

/// Two windows that share the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub left: u32,
    pub right: u32,
    /// Percent of the screen for the left one.
    pub share: u32,
}

impl Pair {
    pub fn mate(self, window: u32) -> Option<u32> {
        match window {
            w if w == self.left => Some(self.right),
            w if w == self.right => Some(self.left),
            _ => None,
        }
    }

    /// Which part of the width a window has, in percent.
    pub fn part(self, window: u32) -> Option<(u32, u32)> {
        match window {
            w if w == self.left => Some((0, self.share)),
            w if w == self.right => Some((self.share, 100)),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct Spaces {
    now: u32,
    of: BTreeMap<u32, u32>,
    pairs: BTreeMap<u32, Pair>,
}

impl Default for Spaces {
    fn default() -> Self {
        Self {
            now: 1,
            of: BTreeMap::new(),
            pairs: BTreeMap::new(),
        }
    }
}

impl Spaces {
    /// The one on the screen.
    pub fn now(&self) -> u32 {
        self.now
    }

    pub fn knows(&self, window: u32) -> bool {
        self.of.contains_key(&window)
    }

    /// Windows nobody knows are always there.
    pub fn of(&self, window: u32) -> u32 {
        self.of.get(&window).copied().unwrap_or(self.now)
    }

    pub fn is_here(&self, window: u32) -> bool {
        self.of(window) == self.now
    }

    /// How many there are.
    pub fn count(&self) -> u32 {
        self.of.values().copied().max().unwrap_or(1).max(self.now)
    }

    fn is_empty(&self, space: u32) -> bool {
        !self.of.values().any(|s| *s == space)
    }

    /// A new window belongs to the space on the screen.
    pub fn come(&mut self, window: u32) {
        self.of.entry(window).or_insert(self.now);
    }

    pub fn leave(&mut self, window: u32) {
        self.of.remove(&window);
        self.pairs.retain(|_, pair| pair.mate(window).is_none());
        self.close_ranks();
    }

    /// Whether there is one with this number, or could be: the next free one
    /// is always there for the asking.
    fn is_possible(&self, space: u32) -> bool {
        (1..=(self.count() + 1).min(MOST)).contains(&space)
    }

    /// `false` if there is nothing to do.
    pub fn go(&mut self, to: u32) -> bool {
        if to == self.now || !self.is_possible(to) {
            return false;
        }
        let before = self.now;
        self.now = to;
        self.close_ranks();
        // From an empty one to the next empty one leads nowhere.
        self.now != before || !self.is_empty(self.now)
    }

    /// Where a step leads. Nothing at both ends.
    pub fn step(&self, by: i32) -> Option<u32> {
        let to = self.now.checked_add_signed(by)?;
        let there = to >= 1 && to <= self.count();
        let fresh = to == self.count() + 1 && to <= MOST && !self.is_empty(self.now);
        (there || fresh).then_some(to)
    }

    /// Moves a window, and the one it shares the screen with. Tells which ones
    /// that were.
    pub fn put(&mut self, window: u32, to: u32) -> Vec<u32> {
        let from = self.of(window);
        if !self.knows(window) || to == from || !self.is_possible(to) {
            return Vec::new();
        }
        let mut moved = vec![window];
        if let Some(pair) = self.pairs.get(&from).copied() {
            if let Some(mate) = pair.mate(window) {
                moved.push(mate);
                self.pairs.remove(&from);
                // There may already be two that share the screen.
                self.pairs.insert(to, pair);
            }
        }
        for one in &moved {
            self.of.insert(*one, to);
        }
        self.close_ranks();
        moved
    }

    #[cfg(test)]
    pub fn pair(&self) -> Option<Pair> {
        self.pairs.get(&self.now).copied()
    }

    pub fn pair_of(&self, window: u32) -> Option<Pair> {
        self.pairs
            .get(&self.of(window))
            .copied()
            .filter(|pair| pair.mate(window).is_some())
    }

    pub fn set_pair(&mut self, pair: Option<Pair>) {
        match pair {
            Some(pair) => self.pairs.insert(self.now, pair),
            None => self.pairs.remove(&self.now),
        };
    }

    /// Closes the gaps of those that have become empty.
    fn close_ranks(&mut self) {
        let mut space = 1;
        while space <= self.count() {
            if space == self.now || !self.is_empty(space) {
                space += 1;
                continue;
            }
            let closer = |s: u32| if s > space { s - 1 } else { s };
            for at in self.of.values_mut() {
                *at = closer(*at);
            }
            self.pairs = std::mem::take(&mut self.pairs)
                .into_iter()
                .filter(|(at, _)| *at != space)
                .map(|(at, pair)| (closer(at), pair))
                .collect();
            self.now = closer(self.now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(windows: &[(u32, u32)], now: u32) -> Spaces {
        Spaces {
            now,
            of: windows.iter().copied().collect(),
            pairs: BTreeMap::new(),
        }
    }

    #[test]
    fn begins_with_one() {
        let mut spaces = Spaces::default();
        assert_eq!((spaces.now(), spaces.count()), (1, 1));
        // An empty one leads nowhere.
        assert_eq!(spaces.step(1), None);
        assert_eq!(spaces.step(-1), None);
        spaces.come(7);
        assert!(spaces.is_here(7));
        assert_eq!(spaces.step(1), Some(2));
        assert!(!spaces.go(3), "there is no third one yet");
        assert!(spaces.go(2));
        assert_eq!((spaces.now(), spaces.count()), (2, 2));
        assert!(!spaces.is_here(7));
        // What opens now belongs here.
        spaces.come(8);
        spaces.come(7);
        assert_eq!((spaces.of(7), spaces.of(8)), (1, 2));
    }

    #[test]
    fn an_empty_one_goes_away() {
        let mut spaces = with(&[(7, 1), (8, 2), (9, 3)], 2);
        spaces.leave(8);
        // Whoever is there may stay and open something else.
        assert_eq!((spaces.now(), spaces.count()), (2, 3));
        assert!(spaces.go(3));
        assert_eq!((spaces.now(), spaces.count(), spaces.of(9)), (2, 2, 2));
        spaces.leave(7);
        assert_eq!((spaces.now(), spaces.count()), (1, 1));
        assert!(spaces.is_here(9));
    }

    #[test]
    fn windows_move() {
        let mut spaces = with(&[(7, 1), (8, 1), (9, 2)], 1);
        assert_eq!(spaces.put(8, 2), [8]);
        assert_eq!(spaces.of(8), 2);
        assert!(spaces.put(8, 2).is_empty(), "already there");
        assert!(spaces.put(8, 4).is_empty(), "too far");
        assert_eq!(spaces.put(8, 3), [8]);
        assert_eq!(spaces.count(), 3);
        // The last one of the second leaves, the third moves up.
        assert_eq!(spaces.put(9, 1), [9]);
        assert_eq!((spaces.of(8), spaces.count()), (2, 2));
        // The last one of the space on the screen: it stays, but empty.
        let mut spaces = with(&[(7, 1), (9, 2)], 1);
        assert_eq!(spaces.put(7, 2), [7]);
        assert_eq!((spaces.now(), spaces.of(7), spaces.of(9)), (1, 2, 2));
        assert!(spaces.put(42, 1).is_empty(), "nobody knows it");
    }

    #[test]
    fn two_that_share_the_screen_stay_together() {
        let mut spaces = with(&[(7, 1), (8, 1), (9, 1), (5, 2)], 1);
        let pair = Pair {
            left: 7,
            right: 8,
            share: 60,
        };
        spaces.set_pair(Some(pair));
        assert_eq!(spaces.pair_of(9), None);
        assert_eq!(pair.part(8), Some((60, 100)));
        assert_eq!(spaces.put(8, 2), [8, 7]);
        assert_eq!(spaces.pair(), None);
        assert_eq!(spaces.pair_of(7), Some(pair));
        assert!(spaces.go(2));
        assert_eq!(spaces.pair(), Some(pair));
        spaces.leave(7);
        assert_eq!(spaces.pair(), None);
    }

    #[test]
    fn there_is_an_end() {
        let all: Vec<(u32, u32)> = (1..=MOST).map(|n| (n + 10, n)).collect();
        let mut spaces = with(&all, MOST);
        assert_eq!(spaces.step(1), None);
        assert_eq!(spaces.step(-1), Some(MOST - 1));
        assert!(!spaces.go(MOST + 1));
        assert!(!spaces.go(0));
        spaces.go(1);
        assert_eq!(spaces.step(-1), None);
        assert_eq!(spaces.step(-5), None);
    }
}
