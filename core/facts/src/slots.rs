//! Slots that many threads fill and read through `&`, and that only `&mut` empties.
use std::sync::{
    atomic::{AtomicU32, Ordering::Relaxed},
    Mutex, OnceLock,
};

/// The first piece has 2^`FIRST` slots, each later one twice as many as the one before.
const FIRST: u32 = 6;
const PIECES: usize = 26;

type Piece<T> = Box<[OnceLock<T>]>;
/// A slot has a number that stays, and is never moved. Numbers of emptied slots are given out again.
pub struct Slots<T> {
    pieces: [OnceLock<Piece<T>>; PIECES],
    next: AtomicU32,
    free: Mutex<Vec<u32>>,
    /// How many are free, so that nobody needs the lock if there is none.
    free_count: AtomicU32,
}

/// Where a slot is.
struct Place {
    piece: usize,
    at: usize,
}
#[inline]
fn place(slot: u32) -> Place {
    let counted = slot + (1 << FIRST);
    let piece = counted.ilog2();
    Place { piece: (piece - FIRST) as usize, at: (counted - (1 << piece)) as usize }
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Slots {
            pieces: [const { OnceLock::new() }; PIECES],
            next: AtomicU32::new(0),
            free: Mutex::default(),
            free_count: AtomicU32::new(0),
        }
    }
}
impl<T> Slots<T> {
    pub fn add(&self, value: T) -> u32 {
        let slot = self.reused().unwrap_or_else(|| self.next.fetch_add(1, Relaxed));
        let Place { piece, at } = place(slot);
        let slots =
            self.pieces[piece].get_or_init(|| (0..1usize << (piece as u32 + FIRST)).map(|_| OnceLock::new()).collect());
        assert!(slots[at].set(value).is_ok(), "slot {slot} was in use");
        slot
    }
    fn reused(&self) -> Option<u32> {
        if self.free_count.load(Relaxed) == 0 {
            return None;
        }
        let mut free = self.free.lock().unwrap();
        let slot = free.pop();
        self.free_count.store(free.len() as u32, Relaxed);
        slot
    }
    #[inline]
    pub fn get(&self, slot: u32) -> Option<&T> {
        let Place { piece, at } = place(slot);
        self.pieces[piece].get()?[at].get()
    }
    #[inline]
    pub fn get_mut(&mut self, slot: u32) -> Option<&mut T> {
        let Place { piece, at } = place(slot);
        self.pieces[piece].get_mut()?[at].get_mut()
    }
    /// Empties a slot.
    pub fn take(&mut self, slot: u32) -> Option<T> {
        let Place { piece, at } = place(slot);
        let value = self.pieces[piece].get_mut()?[at].take()?;
        let free = self.free.get_mut().unwrap();
        free.push(slot);
        *self.free_count.get_mut() = free.len() as u32;
        Some(value)
    }
    /// One more than the highest number ever given out.
    pub fn end(&self) -> u32 {
        self.next.load(Relaxed)
    }
    /// How many are in use.
    pub fn len(&self) -> usize {
        self.end() as usize - self.free.lock().unwrap().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn iter(&self) -> impl Iterator<Item = (u32, &T)> {
        (0..self.end()).filter_map(|slot| Some((slot, self.get(slot)?)))
    }
}
