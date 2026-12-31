//! Rows that are made when they are first asked for, and stay. Readers take no lock.
use super::numbers;
use crate::waits::Once;
use derust_traits::arena::Arena;
use derust_traits::shared::{Entered, SharedIds};
use std::hash::{BuildHasher, BuildHasherDefault, Hash};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;

/// By number. In a project the crates have their numbers far apart, and each asks for few of those of the others: so the
/// rows lie in pages, these in parts and these in regions, each made with its first row. A process may compile one small
/// crate and use few tables, so an empty one takes next to no memory.
pub struct Table<T> {
    regions: OnceLock<Slots<Slots<Slots<Page<T>>>>>,
}
type Slots<T> = Box<[OnceLock<T>]>;
type Page<T> = Box<[Once<Box<T>>]>;
/// Where a row lies: the region, the part in that, the page in that, the row in that.
struct Place {
    region: usize,
    part: usize,
    page: usize,
    row: usize,
}

fn empty<T>(count: usize) -> Slots<T> {
    (0..count).map(|_| OnceLock::new()).collect()
}
impl<T> Table<T> {
    /// How many there are of each in the next larger one.
    const ROWS: usize = 1 << 6;
    const PAGES: usize = 1 << 6;
    const PARTS: usize = 1 << 6;
    const REGIONS: usize = crate::shared::ITEMS / Self::ROWS / Self::PAGES / Self::PARTS;
    pub const fn new() -> Self {
        Table { regions: OnceLock::new() }
    }
    #[inline]
    pub fn there(&self, i: u32) -> Option<&T> {
        let Place { region, part, page, row } = Self::place(i);
        self.regions.get()?[region].get()?[part].get()?[page].get()?[row].get().map(|row| &**row)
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
        let Place { region, part, page, row } = Self::place(i);
        let region = &self.regions.get_or_init(|| empty(Self::REGIONS))[region];
        let part = &region.get_or_init(|| empty(Self::PARTS))[part];
        let page = &part.get_or_init(|| empty(Self::PAGES))[page];
        let page = page.get_or_init(|| (0..Self::ROWS).map(|_| Once::new()).collect());
        page[row].get_or_make(|| Box::new(make()))
    }
    #[inline]
    fn place(i: u32) -> Place {
        let i = i as usize;
        let (page, row) = (i / Self::ROWS, i % Self::ROWS);
        let (part, page) = (page / Self::PAGES, page % Self::PAGES);
        Place { region: part / Self::PARTS, part: part % Self::PARTS, page, row }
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
pub struct Marked<T>([Table<T>; numbers::MARKS]);
impl<T> Marked<T> {
    pub fn new() -> Self {
        Marked([const { Table::new() }; numbers::MARKS])
    }
    #[inline]
    pub fn get(&self, number: u32, make: impl FnOnce() -> T) -> &T {
        let numbers::Marked { mark, row } = numbers::Marked::new(number);
        self.0[mark as usize].get(row, make)
    }
}

/// By another key. Nothing is laid out before the first one comes.
pub struct Found<K, T>(OnceLock<Box<Rows<K, T>>>);
struct Rows<K, T> {
    ids: SharedIds,
    all: Arena<(K, T)>,
}
impl<K: Hash + Eq, T> Found<K, T> {
    pub const fn new() -> Self {
        Found(OnceLock::new())
    }
    pub fn there(&self, key: &K) -> Option<&T> {
        self.0.get()?.find(Self::hash(key), key)
    }
    pub fn get(&self, key: K, make: impl FnOnce() -> T) -> &T {
        let rows = self.0.get_or_init(|| Box::new(Rows { ids: SharedIds::new(), all: Arena::new(0) }));
        let hash = Self::hash(&key);
        if let Some(there) = rows.find(hash, &key) {
            return there;
        }
        // Not within `enter`, as it may ask for others. If two threads make the same, one of them is not used.
        let i = rows.all.push((key, make()));
        let same = |other| rows.all.get(other).0 == rows.all.get(i).0;
        let i = match rows.ids.enter(hash, same, || i) {
            Entered::New(i) | Entered::There(i) => i,
        };
        &rows.all.get(i).1
    }
    fn hash(key: &K) -> u64 {
        BuildHasherDefault::<rustc_hash::FxHasher>::default().hash_one(key)
    }
}
impl<K: Eq, T> Rows<K, T> {
    fn find(&self, hash: u64, key: &K) -> Option<&T> {
        let found = self.ids.find(hash, |i| self.all.get(i).0 == *key)?;
        Some(&self.all.get(found).1)
    }
}
