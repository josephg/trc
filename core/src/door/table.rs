//! Rows that are made when they are first asked for, and stay. Readers take no lock.
use super::numbers;
use crate::waits::Once;
use derust_traits::arena::Arena;
use derust_traits::shared::{Entered, SharedIds};
use std::hash::{BuildHasher, BuildHasherDefault, Hash};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;

/// By number. In a project the crates have their numbers far apart, and each asks for few of those of the others, so
/// the rows lie in pages, and these in parts, each made with its first row.
pub struct Table<T> {
    parts: Box<[OnceLock<Part<T>>]>,
}
type Part<T> = Box<[OnceLock<Page<T>>]>;
/// Where a row lies: the part, the page in that, the row in that.
struct Place {
    part: usize,
    page: usize,
    row: usize,
}
type Page<T> = Box<[Once<Box<T>>]>;

fn empty<T>(count: usize) -> Box<[OnceLock<T>]> {
    (0..count).map(|_| OnceLock::new()).collect()
}
impl<T> Table<T> {
    const PAGE: usize = 1 << 6;
    const PART: usize = 1 << 9;
    const PARTS: usize = crate::shared::ITEMS / Self::PAGE / Self::PART;
    pub fn new() -> Self {
        Table { parts: empty(Self::PARTS) }
    }
    #[inline]
    pub fn there(&self, i: u32) -> Option<&T> {
        let Place { part, page, row } = Self::place(i);
        self.parts[part].get()?[page].get()?[row].get().map(|row| &**row)
    }
    /// `make` may ask for other rows, also of this table, but not for this one.
    #[inline]
    pub fn get(&self, i: u32, make: impl FnOnce() -> T) -> &T {
        match self.there(i) {
            Some(row) => row,
            None => self.make(i, make),
        }
    }
    #[cold]
    fn make(&self, i: u32, make: impl FnOnce() -> T) -> &T {
        let Place { part, page, row } = Self::place(i);
        let page = self.parts[part].get_or_init(|| empty(Self::PART))[page].get_or_init(|| (0..Self::PAGE).map(|_| Once::new()).collect());
        page[row].get_or_make(|| Box::new(make()))
    }
    fn place(i: u32) -> Place {
        let page = i as usize / Self::PAGE;
        Place { part: page / Self::PART, page: page % Self::PART, row: i as usize % Self::PAGE }
    }
}

/// In the order in which they come.
pub struct Row<T>(Table<T>, AtomicU32);
impl<T> Row<T> {
    pub fn new() -> Self {
        Row(Table::new(), AtomicU32::new(0))
    }
    /// `make` gets the number, which is given back.
    pub fn add(&self, make: impl FnOnce(u32) -> T) -> u32 {
        let n = self.1.fetch_add(1, Relaxed);
        self.0.get(n, || make(n));
        n
    }
    pub fn get(&self, n: u32) -> &T {
        self.0.there(n).expect("`add` gave this number")
    }
}

/// By a number of `numbers`, whose mark says of which kind it is: a table for each kind that is asked for.
pub struct Marked<T>([OnceLock<Table<T>>; numbers::MARKS]);
impl<T> Marked<T> {
    pub fn new() -> Self {
        Marked([const { OnceLock::new() }; numbers::MARKS])
    }
    #[inline]
    pub fn get(&self, number: u32, make: impl FnOnce() -> T) -> &T {
        let numbers::Marked { mark, row } = numbers::Marked::new(number);
        self.0[mark as usize].get_or_init(Table::new).get(row, make)
    }
}

/// By another key.
pub struct Found<K, T> {
    ids: SharedIds,
    all: Arena<(K, T)>,
}
impl<K: Hash + Eq, T> Found<K, T> {
    pub fn new() -> Self {
        Found { ids: SharedIds::new(), all: Arena::new(0) }
    }
    pub fn there(&self, key: &K) -> Option<&T> {
        let hash = BuildHasherDefault::<rustc_hash::FxHasher>::default().hash_one(key);
        let found = self.ids.find(hash, |i| self.all.get(i).0 == *key)?;
        Some(&self.all.get(found).1)
    }
    pub fn get(&self, key: K, make: impl FnOnce() -> T) -> &T {
        let hash = BuildHasherDefault::<rustc_hash::FxHasher>::default().hash_one(&key);
        let found = self.ids.find(hash, |i| self.all.get(i).0 == key);
        let i = found.unwrap_or_else(|| {
            // Not within `enter`, as it may ask for others. If two threads make the same, one of them is not used.
            let i = self.all.push((key, make()));
            let same = |other| self.all.get(other).0 == self.all.get(i).0;
            match self.ids.enter(hash, same, || i) {
                Entered::New(i) | Entered::There(i) => i,
            }
        });
        &self.all.get(i).1
    }
}
