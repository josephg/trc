//! Entries that are found by number, for all threads: readers take no lock. Most lie in one row, so that reading one
//! takes a single step. A row that others read cannot grow, so what finds no room goes into chunks, until nobody else
//! has the arena and `settle` makes the row longer. Only then are entries taken out as well; their numbers are given
//! out again.
use derust_holding::Generation;
use std::sync::{
    atomic::{AtomicU32, Ordering::Relaxed},
    Mutex, OnceLock,
};

pub struct Arena<X> {
    row: Chunk<X>,
    /// For the numbers behind the row. They double up to a size that takes no time to make: with chunks that double on
    /// and on, the entry that opens a new one waits for the making of as many as there are already, which is
    /// milliseconds in a large project.
    chunks: Chunks<X>,
    /// Behind those, for large projects: `CHUNKS` more for each entry.
    more: Box<[OnceLock<Chunks<X>>]>,
    len: AtomicU32,
    free: Mutex<Free>,
    /// How many are free, so that nobody needs the lock if there is none.
    free_count: AtomicU32,
    /// All below this number, but for `Free::used`, were there when `take_new` was called last.
    known: u32,
}

#[derive(Default)]
struct Free {
    numbers: Vec<u32>,
    /// Those that were given out again since `take_new` was called last.
    used: Vec<u32>,
}
/// Where one entry after another may lie.
struct Entry<X> {
    generation: Generation,
    there: OnceLock<X>,
}
impl<X> Default for Entry<X> {
    fn default() -> Self {
        Entry { generation: Generation::default(), there: OnceLock::new() }
    }
}
type Chunk<X> = Box<[Entry<X>]>;
type Chunks<X> = Box<[OnceLock<Chunk<X>>]>;

/// Where an entry is that has no room in the row.
struct Place {
    chunk: usize,
    at: usize,
}

fn places<X: Default>(count: usize) -> Box<[X]> {
    (0..count).map(|_| X::default()).collect()
}

impl<X> Arena<X> {
    /// The first chunk has so many places, the next ones twice as many each, those from `GROWING` on all `CHUNK`.
    const FIRST: usize = 1 << 7;
    const GROWING: usize = 5;
    const CHUNK: usize = Self::FIRST << Self::GROWING;
    const CHUNKS: usize = 1 << 7;
    /// Room for 67 million entries, without touching memory for them now: a process may see a single small crate.
    const MORE: usize = 1 << 7;

    /// `room`: for so many in the row at the start. Making it writes to each.
    pub fn new(room: usize) -> Self {
        Arena {
            row: places(room),
            chunks: places(Self::CHUNKS),
            more: places(Self::MORE - 1),
            len: AtomicU32::new(0),
            free: Mutex::default(),
            free_count: AtomicU32::new(0),
            known: 0,
        }
    }

    fn place(&self, i: usize) -> Place {
        // Counted so that the first of each chunk that grows is a power of two times `FIRST`.
        let i = i - self.row.len() + Self::FIRST;
        if i < Self::CHUNK {
            let chunk = (i / Self::FIRST).ilog2() as usize;
            return Place { chunk, at: i - (Self::FIRST << chunk) };
        }
        let i = i - Self::CHUNK;
        Place { chunk: Self::GROWING + i / Self::CHUNK, at: i % Self::CHUNK }
    }
    fn size_of(chunk: usize) -> usize {
        Self::FIRST << chunk.min(Self::GROWING)
    }

    pub fn push(&self, entry: X) -> u32 {
        let i = self.reused().unwrap_or_else(|| self.len.fetch_add(1, Relaxed));
        let place = self.row.get(i as usize).unwrap_or_else(|| {
            let Place { chunk, at } = self.place(i as usize);
            let there = match self.chunks.get(chunk) {
                Some(there) => there,
                None => {
                    let more = &self.more[chunk / Self::CHUNKS - 1];
                    &more.get_or_init(|| places(Self::CHUNKS))[chunk % Self::CHUNKS]
                }
            };
            &there.get_or_init(|| places(Self::size_of(chunk)))[at]
        });
        let is_new = place.there.set(entry).is_ok();
        assert!(is_new, "each number is given out once");
        i
    }

    fn reused(&self) -> Option<u32> {
        if self.free_count.load(Relaxed) == 0 {
            return None;
        }
        let mut free = self.free.lock().unwrap();
        let number = free.numbers.pop()?;
        free.used.push(number);
        self.free_count.store(free.numbers.len() as u32, Relaxed);
        Some(number)
    }

    #[inline(always)]
    fn entry(&self, i: u32) -> Option<&Entry<X>> {
        match self.row.get(i as usize) {
            Some(place) => Some(place),
            None => self.entry_behind(i as usize),
        }
    }
    #[inline(always)]
    pub fn get(&self, i: u32) -> &X {
        self.find(i).expect("an entry that was handed out")
    }
    /// `None`: it was taken out.
    #[inline(always)]
    pub fn find(&self, i: u32) -> Option<&X> {
        self.entry(i)?.there.get()
    }
    /// The entry that had this number in that generation. In test builds it panics if another one has it now.
    #[inline(always)]
    pub fn get_of(&self, i: u32, generation: Generation) -> &X {
        self.generation(i).check(generation);
        self.get(i)
    }
    /// For who keeps it with the number, to say so to `get_of`.
    #[inline(always)]
    pub fn generation(&self, i: u32) -> Generation {
        if Generation::ARE_CHECKED {
            self.entry(i).expect("an entry that was handed out").generation
        } else {
            Generation::default()
        }
    }
    fn place_mut(&mut self, i: u32) -> &mut Entry<X> {
        if (i as usize) < self.row.len() {
            return &mut self.row[i as usize];
        }
        let Place { chunk, at } = self.place(i as usize);
        let chunk = match chunk.checked_sub(Self::CHUNKS) {
            None => &mut self.chunks[chunk],
            Some(behind) => {
                let more = self.more[behind / Self::CHUNKS]
                    .get_mut()
                    .expect("an entry that was handed out");
                &mut more[behind % Self::CHUNKS]
            }
        };
        &mut chunk.get_mut().expect("an entry that was handed out")[at]
    }
    pub fn get_mut(&mut self, i: u32) -> &mut X {
        self.place_mut(i).there.get_mut().expect("an entry that was handed out")
    }
    /// Takes an entry out. Its number will mean another one.
    pub fn take(&mut self, i: u32) -> X {
        let place = self.place_mut(i);
        let entry = place.there.take().expect("an entry that was handed out");
        place.generation.end();
        let free = self.free.get_mut().unwrap();
        free.numbers.push(i);
        *self.free_count.get_mut() = free.numbers.len() as u32;
        entry
    }
    /// The numbers that were given out since this was called last. Some may have been taken out again.
    pub fn take_new(&mut self) -> Vec<u32> {
        let len = self.len();
        let mut new = std::mem::take(&mut self.free.get_mut().unwrap().used);
        new.extend(std::mem::replace(&mut self.known, len)..len);
        new
    }
    pub fn iter(&self) -> impl Iterator<Item = (u32, &X)> {
        (0..self.len()).filter_map(|i| Some((i, self.find(i)?)))
    }
    #[inline(never)]
    fn entry_behind(&self, i: usize) -> Option<&Entry<X>> {
        let Place { chunk, at } = self.place(i);
        let chunk = match self.chunks.get(chunk) {
            Some(chunk) => chunk,
            None => &self.more[chunk / Self::CHUNKS - 1].get()?[chunk % Self::CHUNKS],
        };
        Some(&chunk.get()?[at])
    }

    /// One more than the highest number that was given out.
    pub fn len(&self) -> u32 {
        self.len.load(Relaxed)
    }
    /// How many entries there are.
    pub fn count(&self) -> u32 {
        self.len() - self.free_count.load(Relaxed)
    }
    /// Whether some entries have no room in the row.
    pub fn is_crowded(&self) -> bool {
        self.len() as usize > self.row.len()
    }

    /// Brings all entries into the row and makes room there for `more`.
    pub fn settle(&mut self, more: usize) {
        let len = self.len() as usize;
        if len + more <= self.row.len() {
            return;
        }
        let mut row = std::mem::take(&mut self.row).into_vec();
        let behind = self.more.iter_mut().filter_map(OnceLock::take).flat_map(<[_]>::into_vec);
        let chunks = std::mem::replace(&mut self.chunks, places(Self::CHUNKS)).into_vec();
        chunks
            .into_iter()
            .chain(behind)
            .filter_map(OnceLock::into_inner)
            .for_each(|chunk| row.extend(chunk));
        row.truncate(len);
        row.resize_with(len + more, Entry::default);
        self.row = row.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers in the row, in chunks that grow, in those that no longer do and behind the first table of them all lead
    /// to what was entered, also after some were taken out and after all went into the row.
    #[test]
    fn numbers_lead_to_entries() {
        for room in [0, 1, 300] {
            let mut arena = Arena::new(room);
            let count = (Arena::<u32>::CHUNK * (Arena::<u32>::CHUNKS + 2)) as u32;
            for i in 0..count {
                assert_eq!(arena.push(i * 3), i);
            }
            assert!((0..count).all(|i| *arena.get(i) == i * 3));
            for i in [0, room as u32, 130, 5000, count - 1] {
                assert_eq!(arena.take(i), i * 3);
                assert_eq!(arena.find(i), None);
                assert_eq!(arena.push(i * 3), i);
            }
            arena.settle(10);
            assert!(!arena.is_crowded() && (0..count).all(|i| *arena.get(i) == i * 3));
        }
    }
}
