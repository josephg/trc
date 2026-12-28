//! A hash table from the hash of something to its number, for tables that all threads share. Finding takes no lock; who
//! enters something new locks one of 64 parts.
use std::sync::{
    atomic::{
        AtomicU32, AtomicU64,
        Ordering::{Acquire, Relaxed, Release},
    },
    Mutex, OnceLock,
};

pub(crate) struct SharedIds {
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

    fn slots(table: &[AtomicU64]) -> impl Iterator<Item = Slot> + '_ {
        table.iter().map(|s| Slot(s.load(Acquire))).filter(|s| !s.is_empty())
    }
}

/// Which part, and the bits of the hash that are kept.
fn split(hash: u64) -> (usize, u32) {
    ((hash >> 58) as usize, (hash >> 26) as u32)
}

/// What came of `SharedIds::enter`.
pub(crate) enum Entered {
    New(u32),
    There(u32),
}

impl SharedIds {
    pub fn new() -> Self {
        SharedIds { parts: (0..64).map(|_| Part::default()).collect() }
    }

    pub fn find(&self, hash: u64, same: impl FnMut(u32) -> bool) -> Option<u32> {
        let (part, tag) = split(hash);
        self.parts[part].find(tag, same)
    }

    /// The number of what is there already, or else of what `make` makes.
    pub fn enter(&self, hash: u64, same: impl FnMut(u32) -> bool, make: impl FnOnce() -> u32) -> Entered {
        let (part, tag) = split(hash);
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
        let (part, tag) = split(hash);
        let part = &self.parts[part];
        let _lock = part.len.lock().unwrap();
        for place in part.table(part.top.load(Relaxed)) {
            if place.load(Relaxed) == Slot::new(tag, from).0 {
                place.store(Slot::new(tag, to).0, Release);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.parts.iter().map(|p| *p.len.lock().unwrap() as usize).sum()
    }

    pub fn each(&self, mut f: impl FnMut(u32)) {
        for part in &self.parts {
            let table = part.tables[part.top.load(Acquire) as usize].get();
            table.into_iter().flat_map(|t| Part::slots(t)).for_each(|s| f(s.number()));
        }
    }
}
