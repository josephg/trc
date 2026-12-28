//! Entries that are found by number, for all threads: readers take no lock.
//!  Most lie in one row, so that reading one takes a single step. A row that others read cannot grow, so what finds no
//! room goes into chunks, until nobody else has the arena and `settle` makes the row longer.
use std::sync::{
    atomic::{AtomicU32, Ordering::Relaxed},
    OnceLock,
};

pub struct Arena<X> {
    row: Box<[OnceLock<X>]>,
    /// For the numbers behind the row. All have one size: with chunks that double, the entry that opens a new one waits
    /// for the making of as many as there are already, which is milliseconds in a large project.
    chunks: Chunks<X>,
    /// Behind those, for large projects: `CHUNKS` more for each entry.
    more: Box<[OnceLock<Chunks<X>>]>,
    len: AtomicU32,
}
type Chunk<X> = Box<[OnceLock<X>]>;
type Chunks<X> = Box<[OnceLock<Chunk<X>>]>;

/// Where an entry is that has no room in the row.
struct Place {
    chunk: usize,
    at: usize,
}

fn places<X>(count: usize) -> Chunk<X> {
    (0..count).map(|_| OnceLock::new()).collect()
}

impl<X> Arena<X> {
    /// Not many: making them writes to each, and a project has some ten arenas.
    const FIRST: usize = 1 << 8;
    const CHUNK: usize = 1 << 10;
    const CHUNKS: usize = 1 << 8;
    /// Room for 67 million entries, without touching memory for them now: a process may see a single small crate.
    const MORE: usize = 1 << 8;

    pub fn new() -> Self {
        Arena {
            row: places(Self::FIRST),
            chunks: places(Self::CHUNKS),
            more: places(Self::MORE - 1),
            len: AtomicU32::new(0),
        }
    }

    fn place(&self, i: usize) -> Place {
        let i = i - self.row.len();
        Place { chunk: i / Self::CHUNK, at: i % Self::CHUNK }
    }

    pub fn push(&self, entry: X) -> u32 {
        let i = self.len.fetch_add(1, Relaxed);
        let place = self.row.get(i as usize).unwrap_or_else(|| {
            let Place { chunk, at } = self.place(i as usize);
            let chunk = match self.chunks.get(chunk) {
                Some(chunk) => chunk,
                None => {
                    let more = &self.more[chunk / Self::CHUNKS - 1];
                    &more.get_or_init(|| places(Self::CHUNKS))[chunk % Self::CHUNKS]
                }
            };
            &chunk.get_or_init(|| places(Self::CHUNK))[at]
        });
        let is_new = place.set(entry).is_ok();
        assert!(is_new, "each number is given out once");
        i
    }

    #[inline]
    pub fn get(&self, i: u32) -> &X {
        match self.row.get(i as usize) {
            Some(place) => place.get(),
            None => self.get_behind(i as usize),
        }
        .expect("an entry that was handed out")
    }
    fn get_behind(&self, i: usize) -> Option<&X> {
        let Place { chunk, at } = self.place(i);
        let chunk = match self.chunks.get(chunk) {
            Some(chunk) => chunk,
            None => &self.more[chunk / Self::CHUNKS - 1].get()?[chunk % Self::CHUNKS],
        };
        chunk.get()?[at].get()
    }

    pub fn len(&self) -> u32 {
        self.len.load(Relaxed)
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
        chunks.into_iter().chain(behind).filter_map(OnceLock::into_inner).for_each(|chunk| row.extend(chunk));
        row.truncate(len);
        row.resize_with(len + more, OnceLock::new);
        self.row = row.into();
    }
}
