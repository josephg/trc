//! Entries that are found by number, for all threads: readers take no lock.
//!  Most lie in one row, so that reading one takes a single step. A row that others read cannot grow, so what finds no
//! room goes into chunks, until nobody else has the arena and `settle` makes the row longer.
use std::sync::{
    atomic::{AtomicU32, Ordering::Relaxed},
    OnceLock,
};

pub(crate) struct Arena<X> {
    row: Box<[OnceLock<X>]>,
    /// For the numbers behind the row. All have one size: with chunks that double, the entry that opens a new one waits
    /// for the making of as many as there are already, which is milliseconds in a large project.
    chunks: Box<[OnceLock<Chunk<X>>]>,
    len: AtomicU32,
}
type Chunk<X> = Box<[OnceLock<X>]>;

/// Where an entry is that has no room in the row.
struct Place {
    chunk: usize,
    at: usize,
}

fn places<X>(count: usize) -> Chunk<X> {
    (0..count).map(|_| OnceLock::new()).collect()
}

impl<X> Arena<X> {
    const CHUNK: usize = 1 << 12;
    /// Room for 67 million entries.
    const CHUNKS: usize = 1 << 14;

    pub fn new() -> Self {
        Arena {
            row: places(Self::CHUNK),
            chunks: (0..Self::CHUNKS).map(|_| OnceLock::new()).collect(),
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
            &self.chunks[chunk].get_or_init(|| places(Self::CHUNK))[at]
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
        self.chunks[chunk].get()?[at].get()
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
        for chunk in &mut self.chunks {
            let Some(chunk) = chunk.take() else { break };
            row.extend(chunk);
        }
        row.truncate(len);
        row.resize_with(len + more, OnceLock::new);
        self.row = row.into();
    }
}
