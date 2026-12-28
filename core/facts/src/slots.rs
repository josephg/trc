//! Slots that many threads fill and read through `&`, and that only `&mut` empties.
use derust_holding::Generation;
use std::sync::{
    atomic::{AtomicU32, Ordering::Relaxed},
    Mutex, OnceLock,
};

/// The first piece has 2^`FIRST` slots, each later one twice as many as the one before.
const FIRST: u32 = 6;
const PIECES: usize = 26;

/// Which slot, and in test builds which of those that were in it one after the other.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Number {
    pub(crate) slot: u32,
    pub(crate) generation: Generation,
}
impl Number {
    /// For those who have no room for more. Then nobody sees that it was kept too long.
    pub fn slot(self) -> u32 {
        self.slot
    }
}

struct Slot<T> {
    generation: Generation,
    value: OnceLock<T>,
}
impl<T> Default for Slot<T> {
    fn default() -> Self {
        Slot { generation: Generation::default(), value: OnceLock::new() }
    }
}
type Piece<T> = Box<[Slot<T>]>;
/// A slot has a number that stays, and is never moved. Emptied slots are filled again; then the old number means
/// something else, and in test builds who still uses it panics.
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
    pub fn add(&self, value: T) -> Number {
        let slot = self.reused().unwrap_or_else(|| self.next.fetch_add(1, Relaxed));
        let Place { piece, at } = place(slot);
        let slots =
            self.pieces[piece].get_or_init(|| (0..1usize << (piece as u32 + FIRST)).map(|_| Slot::default()).collect());
        assert!(slots[at].value.set(value).is_ok(), "slot {slot} was in use");
        Number { slot, generation: slots[at].generation }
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
    fn slot(&self, slot: u32) -> Option<&Slot<T>> {
        let Place { piece, at } = place(slot);
        Some(&self.pieces[piece].get()?[at])
    }
    /// The number of what is in a slot now, for those who keep only the slot.
    #[inline]
    pub fn number_at(&self, slot: u32) -> Option<Number> {
        let there = self.slot(slot)?;
        there.value.get()?;
        Some(Number { slot, generation: there.generation })
    }
    /// `None`: the slot is empty.
    #[inline]
    pub fn get(&self, number: Number) -> Option<&T> {
        let slot = self.slot(number.slot)?;
        let value = slot.value.get()?;
        slot.generation.check(number.generation);
        Some(value)
    }
    #[inline]
    pub fn get_mut(&mut self, number: Number) -> Option<&mut T> {
        let Place { piece, at } = place(number.slot);
        let slot = &mut self.pieces[piece].get_mut()?[at];
        let value = slot.value.get_mut()?;
        slot.generation.check(number.generation);
        Some(value)
    }
    /// Empties a slot.
    pub fn take(&mut self, number: Number) -> Option<T> {
        let Place { piece, at } = place(number.slot);
        let slot = &mut self.pieces[piece].get_mut()?[at];
        let value = slot.value.take()?;
        slot.generation.check(number.generation);
        slot.generation.end();
        let free = self.free.get_mut().unwrap();
        free.push(number.slot);
        *self.free_count.get_mut() = free.len() as u32;
        Some(value)
    }
    /// One more than the highest slot ever filled.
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
    pub fn iter(&self) -> impl Iterator<Item = (Number, &T)> {
        (0..self.end()).filter_map(|slot| {
            let number = self.number_at(slot)?;
            Some((number, self.get(number)?))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_is_filled_again() {
        let mut slots = Slots::default();
        let (one, two) = (slots.add("one"), slots.add("two"));
        assert_eq!(slots.take(one), Some("one"));
        assert_eq!((slots.get(one), slots.get(two)), (None, Some(&"two")));
        let three = slots.add("three");
        assert_eq!((three.slot, slots.len()), (one.slot, 2));
        assert_eq!(slots.get(three), Some(&"three"));
        assert_eq!(slots.number_at(one.slot), Some(three));
    }
    #[test]
    #[should_panic(expected = "a number that means something else by now")]
    fn an_old_number_is_found() {
        assert!(Generation::ARE_CHECKED);
        let mut slots = Slots::default();
        let old = slots.add("one");
        slots.take(old);
        slots.add("two");
        slots.get(old);
    }
}
