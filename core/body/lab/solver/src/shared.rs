//! A hash table from the hash of something to its number, for tables that all threads share. Finding takes no lock; who
//! enters something new locks one of 64 parts.
use std::sync::{
    atomic::{AtomicU32, AtomicU64, Ordering::*},
    Mutex, OnceLock,
};

/// A slot holds 32 bits of the hash above the number, plus one; 0 is an empty slot. When a part is half full, a table
/// of twice the size takes over. Who still reads the old one may miss what is new, and finds it under the lock.
#[derive(Default)]
struct Part {
    tables: [OnceLock<Box<[AtomicU64]>>; Self::SIZES],
    top: AtomicU32,
    len: Mutex<u32>,
}
pub struct Shared {
    parts: Box<[Part]>,
}

impl Part {
    const SIZES: usize = 24;
    const FIRST: usize = 32;
    fn table(&self, n: u32) -> &[AtomicU64] {
        self.tables[n as usize].get_or_init(|| (0..Self::FIRST << n).map(|_| AtomicU64::new(0)).collect())
    }
    fn find(&self, tag: u32, mut same: impl FnMut(u32) -> bool) -> Option<u32> {
        let t = self.tables[self.top.load(Acquire) as usize].get()?;
        let mask = t.len() - 1;
        let mut at = tag as usize & mask;
        loop {
            let slot = t[at].load(Acquire);
            if slot == 0 {
                return None;
            }
            let i = slot as u32 - 1;
            if (slot >> 32) as u32 == tag && same(i) {
                return Some(i);
            }
            at = (at + 1) & mask;
        }
    }
    fn enter(t: &[AtomicU64], slot: u64) {
        let mask = t.len() - 1;
        let mut at = (slot >> 32) as usize & mask;
        while t[at].load(Relaxed) != 0 {
            at = (at + 1) & mask
        }
        t[at].store(slot, Release);
    }
}

fn split(hash: u64) -> (usize, u32) {
    ((hash >> 58) as usize, (hash >> 26) as u32)
}

impl Shared {
    pub fn new() -> Self {
        Shared { parts: (0..64).map(|_| Part::default()).collect() }
    }
    pub fn find(&self, hash: u64, same: impl FnMut(u32) -> bool) -> Option<u32> {
        let (part, tag) = split(hash);
        self.parts[part].find(tag, same)
    }
    /// The number of what is there already, or else of what `make` makes; and whether it was there.
    pub fn enter(&self, hash: u64, same: impl FnMut(u32) -> bool, make: impl FnOnce() -> u32) -> (u32, bool) {
        let (part, tag) = split(hash);
        let part = &self.parts[part];
        let mut len = part.len.lock().unwrap();
        if let Some(i) = part.find(tag, same) {
            return (i, true);
        }
        let i = make();
        let mut top = part.top.load(Relaxed);
        if (*len as usize + 1) * 2 > Part::FIRST << top {
            let (old, new) = (part.table(top), part.table(top + 1));
            for s in old {
                let s = s.load(Relaxed);
                if s != 0 {
                    Part::enter(new, s)
                }
            }
            top += 1;
            part.top.store(top, Release);
        }
        Part::enter(part.table(top), (tag as u64) << 32 | (i + 1) as u64);
        *len += 1;
        (i, false)
    }
    /// Puts `to` in the place of `from`.
    pub fn replace(&self, hash: u64, from: u32, to: u32) {
        let (part, tag) = split(hash);
        let part = &self.parts[part];
        let _lock = part.len.lock().unwrap();
        for s in part.table(part.top.load(Relaxed)) {
            if s.load(Relaxed) == (tag as u64) << 32 | (from + 1) as u64 {
                s.store((tag as u64) << 32 | (to + 1) as u64, Release)
            }
        }
    }
    pub fn len(&self) -> usize {
        self.parts.iter().map(|p| *p.len.lock().unwrap() as usize).sum()
    }
    pub fn each(&self, mut f: impl FnMut(u32)) {
        for p in &self.parts {
            if let Some(t) = p.tables[p.top.load(Acquire) as usize].get() {
                for s in t {
                    let s = s.load(Acquire);
                    if s != 0 {
                        f(s as u32 - 1)
                    }
                }
            }
        }
    }
    /// Keeps only numbers that `keep` likes.
    pub fn retain(&mut self, keep: impl Fn(u32) -> bool) {
        for p in &mut self.parts {
            let top = *p.top.get_mut() as usize;
            let slots: Vec<u64> = p.tables[top]
                .get()
                .into_iter()
                .flatten()
                .map(|s| s.load(Relaxed))
                .filter(|&s| s != 0 && keep(s as u32 - 1))
                .collect();
            *p = Part::default();
            *p.top.get_mut() = top as u32;
            *p.len.get_mut().unwrap() = slots.len() as u32;
            for s in slots {
                Part::enter(p.table(top as u32), s)
            }
        }
    }
}
