//! Who read what.
use crate::{ids::*, Map};

/// An array sorted by what was read, and later entries beside it. Entries are hints: the reader may have been made
/// again since, without reading this, or its number may mean another fact. Whoever comes to it once too often finds
/// that nothing has changed.
#[derive(Default)]
pub(crate) struct Readers {
    /// Where the entries of each place begin: see `ReadHint::place`.
    starts: Vec<u32>,
    entries: Vec<(ReadHint, FactHint)>,
    later: Map<ReadHint, Vec<FactHint>>,
    later_count: usize,
}
impl Readers {
    /// Sorts all there are, by counting, so it takes as long as there are entries. `each` names them, in the same order
    /// each time. The arrays are used again: they are the largest there are, and if each time new ones were made beside
    /// the old, small blocks would settle in the holes, and the process would grow by an array each time.
    /// `about`: how many there may be.
    pub fn sort_anew(&mut self, about: usize, each: impl Fn(&mut dyn FnMut(ReadHint, FactHint))) {
        let bits = (about.max(64) / 2).next_power_of_two().trailing_zeros();
        let places = 1 << bits;
        self.later.clear();
        self.later_count = 0;
        // Counted two places further on: so each place can be filled from its beginning, and ends as the next begins.
        self.starts.clear();
        self.starts.resize(places + 2, 0);
        each(&mut |read, _| self.starts[read.place(bits) + 2] += 1);
        for i in 2..self.starts.len() {
            self.starts[i] += self.starts[i - 1];
        }
        let count = self.starts[places + 1] as usize;
        if self.entries.capacity() < count || self.entries.capacity() / 2 > count + 1024 {
            // The old array goes first, and a little room keeps the next ones from needing another.
            self.entries = Vec::new();
            self.entries.reserve_exact(count + count / 8);
        }
        self.entries.clear();
        each(&mut |read, reader| {
            if self.entries.is_empty() {
                self.entries.resize(count, (read, reader));
            }
            let at = &mut self.starts[read.place(bits) + 1];
            self.entries[*at as usize] = (read, reader);
            *at += 1;
        });
        self.starts.pop();
    }
    pub fn of(&self, read: ReadHint) -> impl Iterator<Item = FactHint> + '_ {
        let sorted = if self.starts.is_empty() {
            0..0
        } else {
            let place = read.place((self.starts.len() - 1).trailing_zeros());
            self.starts[place] as usize..self.starts[place + 1] as usize
        };
        let sorted = self.entries[sorted].iter().filter(move |e| e.0 == read).map(|e| e.1);
        sorted.chain(self.later.get(&read).into_iter().flatten().copied())
    }
    pub fn add(&mut self, read: ReadHint, reader: FactHint) {
        self.later.entry(read).or_default().push(reader);
        self.later_count += 1;
    }
    pub fn len(&self) -> usize {
        self.entries.len() + self.later_count
    }
    /// Are there so many later ones that sorting all anew pays?
    pub fn is_untidy(&self) -> bool {
        self.later_count > self.entries.len() / 4 + 1024
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slots::Number;
    use derust_holding::Generation;

    fn read(slot: u32) -> ReadHint {
        Read::from(FactId::new(Number { slot, generation: Generation::default() })).hint()
    }

    /// Sorted anew again and again, with a few more or fewer: the answers are right, and the arrays stay where they
    /// are.
    #[test]
    fn arrays_that_stay() {
        let mut readers = Readers::default();
        let mut places = vec![];
        for round in 0..40u32 {
            let count = 10_000 + round * 7919 % 500;
            let all = |f: &mut dyn FnMut(ReadHint, FactHint)| {
                (0..count).for_each(|i| f(read(i % 700), FactHint(i * 3 + round)))
            };
            readers.sort_anew(readers.len(), all);
            assert_eq!(readers.len(), count as usize);
            for number in 0..710 {
                let read = read(number);
                let mut expected = vec![];
                all(&mut |r, reader| expected.extend((r == read).then_some(reader)));
                assert_eq!(readers.of(read).collect::<Vec<_>>(), expected);
            }
            for i in 0..100 {
                readers.add(read(i), FactHint(i));
            }
            places.push((readers.starts.as_ptr(), readers.entries.as_ptr()));
        }
        // The first time nobody knew how many there would be.
        assert!(places[1..].iter().all(|place| *place == places[1]), "{places:?}");
        // One that has become far too large goes.
        readers.sort_anew(1000, |f| (0..1000).for_each(|i| f(read(i), FactHint(i))));
        assert!(readers.entries.capacity() < 2000);
    }
}
