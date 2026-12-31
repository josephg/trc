//! `Ids`, sets of numbers whose keys are elsewhere, and how they are hashed.
use crate::memory::rows;
use crate::{told::ToldRef, util::{mix, Alone, Phase, Spin}};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};

#[derive(Default, Clone, Copy)]
pub struct Bh;
pub struct Hh(u64);
impl std::hash::BuildHasher for Bh {
    type Hasher = Hh;
    fn build_hasher(&self) -> Hh {
        Hh(0x243f_6a88_85a3_08d3)
    }
}
impl std::hash::Hasher for Hh {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for c in b {
            self.write_u64(*c as u64)
        }
    }
    fn write_u8(&mut self, v: u8) {
        self.write_u64(v as u64)
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(v as u64)
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = mix(self.0 ^ v, 0x9E37_79B9_7F4A_7C15)
    }
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64)
    }
    fn write_isize(&mut self, v: isize) {
        self.write_u64(v as u64)
    }
}

/// Hash set of ids whose keys are stored elsewhere. Lookups take no lock: slots are published once and a table that has
/// been outgrown stays readable, so at worst a reader misses a new entry and looks again under the lock. `P` > 1 (a
/// power of two) splits it by hash, for sets that many threads add to; `new` may then run in several threads at once.
/// Below may lie the tables of images, which nothing changes.
pub struct Ids<const P: usize = 1> {
    old: Phase<Vec<[Slots; P]>>,
    tab: [ToldRef<Slots>; P],
    /// Held by who adds to a part, and how many are in it.
    locks: [Alone<(Spin, AtomicUsize)>; P],
}
/// A table of `Ids`, as many slots as a power of two: 0, or hash (upper half) | id + 1.
/// In a slot whose number was taken out: a search goes on behind it.
const GONE: u32 = u32::MAX;
#[derive(Clone, Copy)]
pub struct Slots(&'static [AtomicU64]);
impl Slots {
    fn new(n: usize) -> Slots {
        Slots(rows(n))
    }
    /// As `Ids::dump` writes it: first the mask.
    pub fn written(l: &'static [AtomicU64]) -> Slots {
        let n = l[0].load(Relaxed) as usize + 1;
        assert!(n.is_power_of_two());
        Slots(&l[1..=n])
    }
    #[inline(always)]
    fn at(self, i: usize) -> &'static AtomicU64 {
        &self.0[i & (self.0.len() - 1)]
    }
    #[inline(always)]
    fn seek(self, h: u64, eq: &impl Fn(u32) -> bool) -> Option<u32> {
        let mut i = (h >> 32) as usize;
        loop {
            let e = self.at(i).load(Acquire);
            if e == 0 {
                return None;
            }
            if e >> 32 == h >> 32 && e as u32 != GONE && eq(e as u32 - 1) {
                return Some(e as u32 - 1);
            }
            i += 1;
        }
    }
    /// One at a time does this.
    fn put(self, e: u64) {
        let mut i = (e >> 32) as usize;
        while self.at(i).load(Relaxed) != 0 {
            i += 1;
        }
        self.at(i).store(e, Release);
    }
    fn all(self) -> impl Iterator<Item = u64> {
        self.0.iter().map(|e| e.load(Relaxed)).filter(|e| *e != 0 && *e as u32 != GONE)
    }
}
impl<const P: usize> Default for Ids<P> {
    fn default() -> Self {
        let (all, n) = (rows(1 << 12), (1 << 12) / P);
        let table = |i: usize| Box::leak(Box::new(Slots(&all[i * n..(i + 1) * n])));
        Ids {
            old: Phase::new(vec![]),
            tab: std::array::from_fn(|i| ToldRef::new(Some(table(i)))),
            locks: std::array::from_fn(|_| Default::default()),
        }
    }
}
impl<const P: usize> Ids<P> {
    #[inline]
    fn part(h: u64) -> usize {
        if P == 1 {
            0
        } else {
            (h >> (64 - P.trailing_zeros())) as usize
        }
    }
    #[inline(always)]
    fn table(&self, part: usize) -> Slots {
        *self.tab[part].get().expect("`default` makes one")
    }
    #[inline]
    pub fn find(&self, h: u64, eq: impl Fn(u32) -> bool) -> Option<u32> {
        let part = Self::part(h);
        self.table(part)
            .seek(h, &eq)
            .or_else(|| self.old.iter().find_map(|t| t[part].seek(h, &eq)))
    }
    /// The id of the key with hash `h`; `new` creates it, one caller at a time in each part.
    #[inline]
    pub fn get(&self, h: u64, eq: impl Fn(u32) -> bool, new: impl FnOnce() -> u32) -> u32 {
        if let Some(i) = self.find(h, &eq) {
            i
        } else {
            self.add(h, eq, new)
        }
    }
    /// What is new in part `i`, and what is in the tables `more`, as one table, for an image.
    pub fn dump(&self, i: usize, more: impl Iterator<Item = Slots>) -> Vec<u64> {
        let l: Vec<u64> = std::iter::once(self.table(i)).chain(more).flat_map(|t| t.all()).collect();
        let m = (l.len() * 2 + 2).next_power_of_two() - 1;
        let mut v = vec![0; m + 2];
        v[0] = m as u64;
        for e in l {
            let mut i = (e >> 32) as usize;
            while v[1 + (i & m)] != 0 {
                i += 1;
            }
            v[1 + (i & m)] = e;
        }
        v
    }
    pub fn below(&self, i: usize) -> impl Iterator<Item = Slots> + '_ {
        self.old.iter().map(move |t| t[i])
    }
    pub fn stand_on(&self, l: impl Iterator<Item = [Slots; P]>) {
        *self.old.get_mut() = l.collect();
    }
    /// Takes `id` out, which has the hash `h` and is in no table of an image.
    pub fn remove(&self, h: u64, id: u32) {
        let part = Self::part(h);
        let _held = self.locks[part].0 .0.lock();
        let table = self.table(part);
        let slots = (0..table.0.len()).map(|i| table.at((h >> 32) as usize + i));
        let mut seen = slots.map(|slot| (slot, slot.load(Relaxed))).take_while(|(_, e)| *e != 0);
        let there = seen.find(|(_, e)| *e == h >> 32 << 32 | (id + 1) as u64);
        there.expect("it is in the table").0.store(h >> 32 << 32 | GONE as u64, Release);
    }
    #[inline(never)]
    pub fn add(&self, h: u64, eq: impl Fn(u32) -> bool, new: impl FnOnce() -> u32) -> u32 {
        let part = Self::part(h);
        let (lock, count) = &self.locks[part].0;
        let _held = lock.lock();
        if let Some(i) = self.find(h, eq) {
            return i;
        }
        let id = new();
        let mut t = self.table(part);
        let n = count.fetch_add(1, Relaxed) + 1;
        if n * 2 > t.0.len() - 1 {
            let larger = Slots::new(t.0.len() * 4);
            t.all().for_each(|e| larger.put(e));
            self.tab[part].set(Box::leak(Box::new(larger)));
            t = larger;
        }
        t.put(h >> 32 << 32 | (id + 1) as u64);
        id
    }
}

