//! Entries that never move, found by number, for all threads: readers take no lock.
use std::sync::{
    atomic::{AtomicU32, Ordering::Relaxed},
    OnceLock,
};

/// All chunks have one size. With chunks that double, the entry that opens a new one waits for the making of as many as
/// there are already, which is milliseconds in a large project.
pub(crate) struct Arena<X> {
    chunks: Box<[OnceLock<Chunk<X>>]>,
    len: AtomicU32,
}
type Chunk<X> = Box<[OnceLock<X>]>;

impl<X> Arena<X> {
    const CHUNK: usize = 1 << 12;
    /// Room for 67 million entries.
    const CHUNKS: usize = 1 << 14;

    pub fn new() -> Self {
        Arena {
            chunks: (0..Self::CHUNKS).map(|_| OnceLock::new()).collect(),
            len: AtomicU32::new(0),
        }
    }

    #[inline]
    fn place(i: u32) -> (usize, usize) {
        (i as usize / Self::CHUNK, i as usize % Self::CHUNK)
    }

    pub fn push(&self, entry: X) -> u32 {
        let i = self.len.fetch_add(1, Relaxed);
        let (chunk, at) = Self::place(i);
        let chunk = self.chunks[chunk].get_or_init(|| (0..Self::CHUNK).map(|_| OnceLock::new()).collect());
        let is_new = chunk[at].set(entry).is_ok();
        assert!(is_new, "each number is given out once");
        i
    }

    #[inline]
    pub fn get(&self, i: u32) -> &X {
        let (chunk, at) = Self::place(i);
        self.chunks[chunk]
            .get()
            .and_then(|c| c[at].get())
            .expect("an entry that was handed out")
    }

    pub fn len(&self) -> u32 {
        self.len.load(Relaxed)
    }
}
