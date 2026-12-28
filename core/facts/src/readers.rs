//! Who read what.
use crate::{fact::Table, ids::*, Map, World};

/// An array sorted by what was read, and later entries beside it. Entries are hints: the reader may have been made
/// again since, without reading this. Whoever comes to it once too often finds that nothing has changed.
#[derive(Default)]
pub(crate) struct Readers {
    /// Where the entries of each place begin: see `Read::place`.
    starts: Vec<u32>,
    entries: Vec<(Read, FactId)>,
    later: Map<Read, Vec<FactId>>,
    later_count: usize,
}
impl Readers {
    pub fn new<W: World>(facts: &Table<W>) -> Readers {
        let all = || {
            facts.iter().flat_map(|(id, fact)| {
                fact.made()
                    .into_iter()
                    .flat_map(move |made| made.reads.iter().map(move |r| (*r, id)))
            })
        };
        let count: usize = facts
            .iter()
            .filter_map(|(_, fact)| fact.made())
            .map(|made| made.reads.len())
            .sum();
        let bits = (count.max(64) / 2).next_power_of_two().trailing_zeros();
        let mut starts = vec![0u32; (1 << bits) + 1];
        for (read, _) in all() {
            starts[read.place(bits) + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let Some(filler) = facts.numbers().next() else {
            return Readers::default();
        };
        let mut entries = vec![(Read::from(filler), filler); count];
        let mut next = starts.clone();
        for (read, reader) in all() {
            let at = &mut next[read.place(bits)];
            entries[*at as usize] = (read, reader);
            *at += 1;
        }
        Readers { starts, entries, later: Map::default(), later_count: 0 }
    }
    pub fn of(&self, read: Read) -> impl Iterator<Item = FactId> + '_ {
        let sorted = if self.starts.is_empty() {
            0..0
        } else {
            let place = read.place((self.starts.len() - 1).trailing_zeros());
            self.starts[place] as usize..self.starts[place + 1] as usize
        };
        let sorted = self.entries[sorted].iter().filter(move |e| e.0 == read).map(|e| e.1);
        sorted.chain(self.later.get(&read).into_iter().flatten().copied())
    }
    pub fn add(&mut self, read: Read, reader: FactId) {
        self.later.entry(read).or_default().push(reader);
        self.later_count += 1;
    }
    /// Are there so many later ones that sorting all anew pays?
    pub fn is_untidy(&self) -> bool {
        self.later_count > self.entries.len() / 4 + 1024
    }
}
