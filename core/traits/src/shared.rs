//! A hash table from the hash of something to its number, for tables that all threads share. Finding takes no lock; who
//! enters something new locks one of 64 parts.
use std::sync::{
    atomic::{
        AtomicU32, AtomicU64,
        Ordering::{Acquire, Relaxed, Release},
    },
    Mutex, OnceLock,
};

pub struct SharedIds {
    parts: Box<[Part]>,
}

/// When a part is half full, a table of twice the size takes over. Who still reads the old one may miss what is new,
/// and finds it under the lock.
#[derive(Default)]
struct Part {
    tables: [OnceLock<Box<[AtomicU64]>>; Part::SIZES],
    /// Which of the tables is in use.
    top: AtomicU32,
    len: Mutex<u32>,
}

/// What a place in a table holds: 32 bits of the hash, and below them the number plus one. 0 is an empty place.
#[derive(Clone, Copy, PartialEq)]
struct Slot(u64);

impl Slot {
    fn new(tag: u32, number: u32) -> Self {
        Slot(u64::from(tag) << 32 | u64::from(number + 1))
    }
    fn is_empty(self) -> bool {
        self.0 == 0
    }
    fn tag(self) -> u32 {
        (self.0 >> 32) as u32
    }
    fn number(self) -> u32 {
        self.0 as u32 - 1
    }
}

impl Part {
    const SIZES: usize = 24;
    const FIRST: usize = 32;

    fn table(&self, n: u32) -> &[AtomicU64] {
        self.tables[n as usize].get_or_init(|| (0..Self::FIRST << n).map(|_| AtomicU64::new(0)).collect())
    }

    fn find(&self, tag: u32, mut same: impl FnMut(u32) -> bool) -> Option<u32> {
        let table = self.tables[self.top.load(Acquire) as usize].get()?;
        let mask = table.len() - 1;
        let mut at = tag as usize & mask;
        loop {
            let slot = Slot(table[at].load(Acquire));
            if slot.is_empty() {
                return None;
            }
            if slot.tag() == tag && same(slot.number()) {
                return Some(slot.number());
            }
            at = (at + 1) & mask;
        }
    }

    fn enter(table: &[AtomicU64], slot: Slot) {
        let mask = table.len() - 1;
        let mut at = slot.tag() as usize & mask;
        while table[at].load(Relaxed) != 0 {
            at = (at + 1) & mask;
        }
        table[at].store(slot.0, Release);
    }

    /// Those behind it that were pushed on by it move up, so that no search ends too early.
    fn remove(&mut self, slot: Slot) -> bool {
        let top = *self.top.get_mut() as usize;
        let Some(table) = self.tables[top].get_mut() else {
            return false;
        };
        let mask = table.len() - 1;
        let mut hole = slot.tag() as usize & mask;
        loop {
            let there = Slot(*table[hole].get_mut());
            if there == slot {
                break;
            }
            if there.is_empty() {
                return false;
            }
            hole = (hole + 1) & mask;
        }
        let mut at = hole;
        loop {
            at = (at + 1) & mask;
            let there = Slot(*table[at].get_mut());
            if there.is_empty() {
                break;
            }
            // It may stand anywhere from its first place on.
            let first = there.tag() as usize & mask;
            if at.wrapping_sub(first) & mask >= at.wrapping_sub(hole) & mask {
                *table[hole].get_mut() = there.0;
                hole = at;
            }
        }
        *table[hole].get_mut() = 0;
        *self.len.get_mut().unwrap() -= 1;
        true
    }

    fn slots(table: &[AtomicU64]) -> impl Iterator<Item = Slot> + '_ {
        table.iter().map(|s| Slot(s.load(Acquire))).filter(|s| !s.is_empty())
    }
}


/// What came of `SharedIds::enter`.
pub enum Entered {
    New(u32),
    There(u32),
}

impl Default for SharedIds {
    fn default() -> Self {
        Self::new()
    }
}

impl SharedIds {
    /// Of a table that may become large; a small one has fewer, as each takes memory of its own.
    const PARTS: usize = 64;
    const FEW: usize = 8;

    pub fn new() -> Self {
        Self::with_room(0)
    }
    /// Tables that need not grow before so many have come.
    pub fn with_room(count: usize) -> Self {
        let parts = if count < 1 << 14 { Self::FEW } else { Self::PARTS };
        // A part is at most half full, and some get more than others.
        let places = (count / parts * 5 / 2).max(Part::FIRST).next_power_of_two();
        let top = (places / Part::FIRST).ilog2();
        let part = || Part { top: AtomicU32::new(top), ..Part::default() };
        SharedIds { parts: (0..parts).map(|_| part()).collect() }
    }

    /// Which part, and the bits of the hash that are kept.
    #[inline]
    fn split(&self, hash: u64) -> (usize, u32) {
        ((hash >> 58) as usize & (self.parts.len() - 1), (hash >> 26) as u32)
    }

    pub fn find(&self, hash: u64, same: impl FnMut(u32) -> bool) -> Option<u32> {
        let (part, tag) = self.split(hash);
        self.parts[part].find(tag, same)
    }

    /// The number of what is there already, or else of what `make` makes.
    pub fn enter(&self, hash: u64, same: impl FnMut(u32) -> bool, make: impl FnOnce() -> u32) -> Entered {
        let (part, tag) = self.split(hash);
        let part = &self.parts[part];
        let mut len = part.len.lock().unwrap();
        if let Some(number) = part.find(tag, same) {
            return Entered::There(number);
        }
        let number = make();
        let mut top = part.top.load(Relaxed);
        if (*len as usize + 1) * 2 > Part::FIRST << top {
            let (old, new) = (part.table(top), part.table(top + 1));
            for slot in Part::slots(old) {
                Part::enter(new, slot);
            }
            top += 1;
            part.top.store(top, Release);
        }
        Part::enter(part.table(top), Slot::new(tag, number));
        *len += 1;
        Entered::New(number)
    }

    /// Puts the number `to` in the place of `from`.
    pub fn replace(&self, hash: u64, from: u32, to: u32) {
        let (part, tag) = self.split(hash);
        let part = &self.parts[part];
        let _lock = part.len.lock().unwrap();
        for place in part.table(part.top.load(Relaxed)) {
            if place.load(Relaxed) == Slot::new(tag, from).0 {
                place.store(Slot::new(tag, to).0, Release);
            }
        }
    }

    /// Takes a number out, if it is there.
    pub fn remove(&mut self, hash: u64, number: u32) -> bool {
        let (part, tag) = self.split(hash);
        self.parts[part].remove(Slot::new(tag, number))
    }

    pub fn len(&self) -> usize {
        self.parts.iter().map(|p| *p.len.lock().unwrap() as usize).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn each(&self, mut f: impl FnMut(u32)) {
        for part in &self.parts {
            let table = part.tables[part.top.load(Acquire) as usize].get();
            table.into_iter().flat_map(|t| Part::slots(t)).for_each(|s| f(s.number()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::AtomicUsize, Barrier};

    fn hash(value: u32) -> u64 {
        // Few parts and many equal tags, so that threads meet.
        u64::from(value % 4) << 58 | u64::from(value / 2) << 26
    }

    /// Threads enter the same values in different orders while the tables grow: each gets one number, and who has seen
    /// it once finds it from then on.
    #[test]
    fn threads_that_enter_and_find() {
        const VALUES: u32 = 20_000;
        const THREADS: u32 = 8;
        let ids = SharedIds::new();
        let values = Mutex::new(vec![]);
        let start = Barrier::new(THREADS as usize);
        let made = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for thread in 0..THREADS {
                let (ids, values, start, made) = (&ids, &values, &start, &made);
                scope.spawn(move || {
                    start.wait();
                    for i in 0..VALUES {
                        let value = (i * 7 + thread * 1111) % VALUES;
                        let is_same = |number: u32| values.lock().unwrap()[number as usize] == value;
                        let make = || {
                            made.fetch_add(1, Relaxed);
                            let mut values = values.lock().unwrap();
                            values.push(value);
                            values.len() as u32 - 1
                        };
                        let (Entered::New(number) | Entered::There(number)) = ids.enter(hash(value), is_same, make);
                        assert_eq!(ids.find(hash(value), is_same), Some(number));
                    }
                });
            }
        });
        assert_eq!(made.load(Relaxed), VALUES as usize);
        assert_eq!(ids.len(), VALUES as usize);
        let mut seen = vec![false; VALUES as usize];
        ids.each(|number| assert!(!std::mem::replace(&mut seen[number as usize], true)));
        assert!(seen.into_iter().all(|x| x));
    }

    /// Against a plain table: numbers are entered and taken out at random, many with places next to each other.
    #[test]
    fn numbers_taken_out() {
        let mut ids = SharedIds::new();
        let mut there: Vec<u32> = vec![];
        let mut random = 1u64;
        let mut below = |n: usize| {
            random = random.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(1);
            (random >> 33) as usize % n
        };
        for step in 0..60_000 {
            // It grows and shrinks.
            let wanted = if step / 5_000 % 2 == 0 { 700 } else { 20 };
            if there.len() < wanted || below(3) == 0 {
                let value = below(4_000) as u32;
                let is_new = matches!(ids.enter(hash(value), |n| n == value, || value), Entered::New(_));
                assert_eq!(is_new, !there.contains(&value));
                there.extend(is_new.then_some(value));
            } else {
                let value = there.swap_remove(below(there.len()));
                assert!(ids.remove(hash(value), value));
                assert!(!ids.remove(hash(value), value));
            }
            if step % 16 == 0 {
                assert_eq!(ids.len(), there.len());
                assert!(there.iter().all(|&v| ids.find(hash(v), |n| n == v) == Some(v)));
            }
        }
    }

    #[test]
    fn replaced_numbers() {
        let ids = SharedIds::new();
        ids.enter(hash(5), |_| false, || 1);
        ids.replace(hash(5), 1, 2);
        assert_eq!(ids.find(hash(5), |number| number == 1), None);
        assert_eq!(ids.find(hash(5), |number| number == 2), Some(2));
        assert_eq!(ids.len(), 1);
    }
}
