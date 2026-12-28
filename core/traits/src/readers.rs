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

    /// Sorts them by counting, so it takes as long as there are entries.
    pub fn new(mut all: Vec<(Read, Reader)>) -> Readers {
        let places = (all.len().max(64) / 2).next_power_of_two();
        let mut starts = vec![0u32; places + 1];
        for (read, _) in &all {
            starts[Self::place(*read, places) + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut entries = all.clone();
        let mut next = starts.clone();
        for entry in all.drain(..) {
            let at = &mut next[Self::place(entry.0, places)];
            entries[*at as usize] = entry;
            *at += 1;
        }
        Readers { starts, entries, later: FxHashMap::default(), later_count: 0 }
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
    /// Are there so many later ones that sorting all anew pays?
    pub fn is_untidy(&self) -> bool {
        self.later_count > self.entries.len() / 4 + 1024
    }
}
