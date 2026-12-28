//! Which answers have read what. Made at the first edit and kept up to date from then on.
use crate::{ids::*, reads::Read};
use rustc_hash::FxHashMap;

/// Who has read something: an answer, or what it says about lifetimes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Reader {
    /// The number of its table.
    pub table: u8,
    pub part: Part,
    pub id: AnswerId,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Part {
    Found,
    Lifetimes,
}

/// An array sorted by what was read, and later entries beside it. Entries are hints: the answer may have been made
/// again since without reading this, or its number may mean another question. Whoever uses them looks.
#[derive(Default)]
pub(crate) struct Readers {
    /// Where the entries of each place begin.
    starts: Vec<u32>,
    entries: Vec<(Read, Reader)>,
    later: FxHashMap<Read, Vec<Reader>>,
    later_count: usize,
}

impl Readers {
    fn place(read: Read, places: usize) -> usize {
        use std::hash::BuildHasher;
        (rustc_hash::FxBuildHasher.hash_one(read) >> 32) as usize & (places - 1)
    }

    /// Sorts all there are, by counting, so it takes as long as there are entries. `each` names them, in the same order
    /// each time. The arrays are used again: they are the largest there are, and if each time new ones were made beside
    /// the old, small blocks would settle in the holes, and the process would grow by an array each time.
    /// `about`: how many there may be.
    pub fn sort_anew(&mut self, about: usize, each: impl Fn(&mut dyn FnMut(Read, Reader))) {
        let places = (about.max(64) / 2).next_power_of_two();
        self.later.clear();
        self.later_count = 0;
        // Counted two places further on: so each place can be filled from its beginning, and ends as the next begins.
        self.starts.clear();
        self.starts.resize(places + 2, 0);
        each(&mut |read, _| self.starts[Self::place(read, places) + 2] += 1);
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
            let at = &mut self.starts[Self::place(read, places) + 1];
            self.entries[*at as usize] = (read, reader);
            *at += 1;
        });
        self.starts.pop();
    }
    pub fn of(&self, read: Read) -> impl Iterator<Item = Reader> + '_ {
        let sorted = if self.starts.is_empty() {
            0..0
        } else {
            let place = Self::place(read, self.starts.len() - 1);
            self.starts[place] as usize..self.starts[place + 1] as usize
        };
        let sorted = self.entries[sorted].iter().filter(move |e| e.0 == read).map(|e| e.1);
        sorted.chain(self.later.get(&read).into_iter().flatten().copied())
    }
    pub fn add(&mut self, read: Read, reader: Reader) {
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
