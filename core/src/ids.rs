//! The hash tables: `Ids`, sets of numbers whose keys are elsewhere, and `Names`, what each name stands for in a
//! module.
use crate::{glob::*, util::*};
use std::sync::atomic::{AtomicPtr, AtomicU64, Ordering::*};

/// What a name stands for, and the modules in which that is visible. Each namespace is one word (`Names::word`).
#[derive(Clone, Copy)]
#[repr(C, align(8))]
pub struct NameSlot {
    pub key: u64,
    pub ty: Def,
    pub tvis: u32,
    pub val: Def,
    pub vvis: u32,
}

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
    old: Phase<Vec<[*const AtomicU64; P]>>,
    tab: [AtomicPtr<AtomicU64>; P],
    n: [Alone<Spin<usize>>; P],
} // word 0 of a table: mask; then hash (upper half) | id + 1
impl<const P: usize> Default for Ids<P> {
    fn default() -> Self {
        Ids {
            old: Phase::new(vec![]),
            tab: Self::fresh(),
            n: std::array::from_fn(|_| Default::default()),
        }
    }
}
impl<const P: usize> Ids<P> {
    fn fresh() -> [AtomicPtr<AtomicU64>; P] {
        let (c, p) = ((1 << 12) / P, reserve(((1 << 12) + P) * 8) as *mut AtomicU64);
        std::array::from_fn(|i| AtomicPtr::new(Self::table(unsafe { p.add(i * (c + 1)) }, c)))
    }
    fn table(p: *mut AtomicU64, cap: usize) -> *mut AtomicU64 {
        unsafe {
            (*p).store(cap as u64 - 1, Relaxed);
        }
        p
    }
    #[inline]
    fn part(h: u64) -> usize {
        if P == 1 {
            0
        } else {
            (h >> (64 - P.trailing_zeros())) as usize
        }
    }
    #[inline]
    pub fn find(&self, h: u64, eq: impl Fn(u32) -> bool) -> Option<u32> {
        let t = self.tab[Self::part(h)].load(Acquire);
        Self::seek(t, h, &eq).or_else(|| self.old.iter().find_map(|t| Self::seek(t[Self::part(h)], h, &eq)))
    }
    #[inline(always)]
    fn seek(t: *const AtomicU64, h: u64, eq: &impl Fn(u32) -> bool) -> Option<u32> {
        unsafe {
            let m = (*t).load(Relaxed) as usize;
            let mut i = (h >> 32) as usize;
            loop {
                let e = (*t.add(1 + (i & m))).load(Acquire);
                if e == 0 {
                    return None;
                }
                if e >> 32 == h >> 32 && eq(e as u32 - 1) {
                    return Some(e as u32 - 1);
                }
                i += 1;
            }
        }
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
    pub fn dump(&self, i: usize, more: impl Iterator<Item = *const u64>) -> Vec<u64> {
        let mut l: Vec<u64> = vec![];
        for t in std::iter::once(self.tab[i].load(Relaxed) as *const u64).chain(more) {
            unsafe {
                l.extend((0..=*t as usize).map(|i| *t.add(1 + i)).filter(|e| *e != 0));
            }
        }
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
    pub fn below(&self, i: usize) -> impl Iterator<Item = *const u64> + '_ {
        self.old.iter().map(move |t| t[i] as *const u64)
    }
    pub fn stand_on(&self, l: impl Iterator<Item = [*const u64; P]>) {
        *self.old.get_mut() = l.map(|t| t.map(|t| t as *const AtomicU64)).collect();
    }
    #[inline(never)]
    pub fn add(&self, h: u64, eq: impl Fn(u32) -> bool, new: impl FnOnce() -> u32) -> u32 {
        let tab = &self.tab[Self::part(h)];
        let mut n = self.n[Self::part(h)].0.lock();
        if let Some(i) = self.find(h, eq) {
            return i;
        }
        let id = new();
        let put = |t: *mut AtomicU64, e: u64| unsafe {
            let m = (*t).load(Relaxed) as usize;
            let mut i = (e >> 32) as usize;
            while (*t.add(1 + (i & m))).load(Relaxed) != 0 {
                i += 1;
            }
            (*t.add(1 + (i & m))).store(e, Release);
        };
        let mut t = tab.load(Relaxed);
        *n += 1;
        unsafe {
            let m = (*t).load(Relaxed) as usize;
            if *n * 2 > m {
                let u = Self::table(reserve((m + 1) * 32 + 8) as *mut AtomicU64, (m + 1) * 4);
                for i in 0..=m {
                    let e = (*t.add(1 + i)).load(Relaxed);
                    if e != 0 {
                        put(u, e);
                    }
                }
                tab.store(u, Release);
                t = u;
            }
        }
        put(t, h >> 32 << 32 | (id + 1) as u64);
        id
    }
}

/// Whose a name in `Names` is: that of a module or block, 0 for what stands above all crates, or of a type or trait.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub struct Owner(u32);
impl Owner {
    const TYPE: u32 = 1 << 31;
    const TRAIT: u32 = 1 << 30;
    /// Associated items and variants of a struct, an enum, a primitive type or a `dyn Trait`: a global type without
    /// pointers.
    #[inline(always)]
    pub const fn of_type(t: Ty) -> Owner {
        Owner(Self::TYPE | t.bits())
    }
    /// The items of a trait and, under `HEAD | G::head`, its impls (index + 1).
    #[inline(always)]
    pub const fn of_trait(tr: TraitId) -> Owner {
        Owner(Self::TRAIT | tr.bits())
    }
    #[inline(always)]
    pub const fn is_type(self) -> bool {
        self.0 & Self::TYPE != 0
    }
    #[inline(always)]
    pub fn as_module(self) -> Option<u32> {
        (self.0 < Self::TRAIT).then_some(self.0)
    }
    /// With a name the key of an entry, here and in `Fx::cached`. Never 0.
    #[inline(always)]
    pub fn key(self, sym: u32) -> u64 {
        (self.0 as u64) << 32 | (sym as u64 + 1)
    }
}
/// A module: they have no type of key yet.
impl From<u32> for Owner {
    #[inline(always)]
    fn from(module: u32) -> Owner {
        Owner(module)
    }
}
impl NameSlot {
    #[inline(always)]
    pub fn owner(&self) -> Owner {
        Owner((self.key >> 32) as u32)
    }
    #[inline(always)]
    pub fn sym(&self) -> u32 {
        self.key as u32 - 1
    }
}

/// Open-addressed (owner, symbol) -> definitions table. Several threads may
/// enter names at once, which are to be read when they are done; `reserve` has made room before, so the table never
/// grows meanwhile. Below it may lie the tables of images, the last one first, which nothing changes. They are asked
/// about names in modules, types and traits that their images know.
pub struct Names {
    slots: *mut NameSlot,
    mask: usize,
    n: usize,
    old: Vec<OldNames>,
    /// In a project: where the names of other crates are.
    route: Option<Route>,
}
/// Names of other crates of a project. Each crate has a table of its own; what is asked about says whose it is.
pub struct Route {
    pub own: u16,
    pub lists: crate::shared::One<crate::shared::Lists>,
    /// To find the crate of a struct or enum.
    pub tys: Hot<Tk, Ty>,
    /// `$crate` of each crate, a name in module 0.
    pub roots: Vec<NameSlot>,
    pub sees: Vec<u16>,
}
impl Route {
    /// The entry of a name that is not of this crate, or whether the library has to be asked.
    #[inline]
    fn find(&self, of: Owner, sym: u32) -> Result<Option<&NameSlot>, ()> {
        let owner = of.0;
        let row = match owner >> 30 {
            // A block with items: whose it is says its token.
            0 if owner == 0 && sym & BLOCK != 0 => {
                return match crate::shared::crate_of_piece(sym & !BLOCK) {
                    0 => Err(()),
                    c if c == self.own => Ok(None),
                    c => {
                        let (p, mask) = crate::shared::names_of(c);
                        Ok(if p.is_null() {
                            None
                        } else {
                            Names::seek(p, mask, of, sym)
                        })
                    }
                };
            }
            0 if owner == 0 => return self.roots.iter().find(|r| r.key as u32 == sym + 1).map(Some).ok_or(()),
            0 => owner,
            1 if sym & HEAD != 0 && sym < 2 * HEAD => return self.lists.impls.here(of, sym).map(Some).ok_or(()),
            1 => owner & !Owner::TRAIT,
            _ => match self.tys[Ty::at(owner & !Owner::TYPE)] {
                Tk::Struct(a) | Tk::Enum(a) => a.bits(),
                // Items of `dyn Trait`, by the crate of the trait: few ask for these.
                Tk::Dyn(..) => {
                    return self
                        .sees
                        .iter()
                        .map(|c| crate::shared::names_of(*c))
                        .find_map(|(p, mask)| {
                            if p.is_null() {
                                None
                            } else {
                                Names::seek(p, mask, of, sym)
                            }
                        })
                        .map(Some)
                        .ok_or(())
                }
                _ => return Err(()),
            },
        };
        match crate::shared::crate_of_row(row) {
            0 => Err(()),
            c if c == self.own => Ok(None),
            c => {
                let (p, mask) = crate::shared::names_of(c);
                if p.is_null() {
                    return Ok(None);
                }
                Ok(Names::seek(p, mask, of, sym))
            }
        }
    }
}
/// Table, mask, and the numbers of modules, traits and types.
pub type OldNames = (*const NameSlot, usize, [u32; 3]);
/// With a token `{` as names of owner 0: the module of this block.
pub const BLOCK: u32 = 1 << 31;
/// With `G::head`, as names of a trait: its impls for this kind of type.
pub const HEAD: u32 = 1 << 28;
/// `SCOPE | trait` is defined in the modules where the trait is in scope.
pub const SCOPE: u32 = 1 << 29;
/// `EXT | name` in the root of a crate: what the crate calls another one. `$crate` has a symbol of its own for each
/// crate, defined in module 0.
pub const EXT: u32 = 1 << 30;
/// What a crate with `#![no_std]` does not see: the name `std`, and the inherent methods in crates with these roots.
#[derive(Clone, Copy)]
pub struct Unseen {
    pub name: bool,
    pub alloc: u32,
    pub std: u32,
}
/// `G::head` of a type parameter: impls for every type.
pub const ANY: u32 = 1 << 25 | 8;
impl Names {
    pub fn new() -> Self {
        let c = 1024;
        Names {
            slots: reserve(c * std::mem::size_of::<NameSlot>()) as *mut NameSlot,
            mask: c - 1,
            n: 0,
            old: vec![],
            route: None,
        }
    }
    /// One that never grows, for `slots` names at most, a power of two: many crates write to it.
    pub fn fixed(slots: usize) -> Self {
        Names {
            slots: reserve(slots * std::mem::size_of::<NameSlot>()) as *mut NameSlot,
            mask: slots - 1,
            ..Names::new()
        }
    }
    /// The first `old` are those of the library.
    pub fn stand_among(&mut self, library: &Names, route: Route) {
        self.old = library.old.clone();
        self.route = Some(route);
    }
    pub fn memory(&self) -> (*const NameSlot, usize) {
        (self.slots, self.mask + 1)
    }
    #[inline]
    fn seek(t: *const NameSlot, mask: usize, owner: Owner, sym: u32) -> Option<&'static NameSlot> {
        let key = owner.key(sym);
        let mut i = Self::home(key, sym);
        loop {
            let e = unsafe { &*t.add(i & mask) };
            if e.key == key {
                return Some(e);
            }
            if e.key == 0 {
                return None;
            }
            i += 1;
        }
    }
    /// Only in this table.
    #[inline]
    pub fn here(&self, owner: Owner, sym: u32) -> Option<&NameSlot> {
        let i = self.find(owner, sym);
        (self.key(i).load(Acquire) == owner.key(sym)).then(|| unsafe { &*self.slots.add(i) })
    }
    pub fn stand_on(&mut self, l: Vec<OldNames>) {
        self.old = l;
    }
    /// The entries that are new here.
    pub fn new_ones(&self) -> impl Iterator<Item = &NameSlot> {
        (0..=self.mask).map(|i| unsafe { &*self.slots.add(i) }).filter(|e| e.key != 0)
    }
    /// All entries; one that comes later replaces an earlier one with the same key.
    pub fn each(&self, f: impl FnMut(&NameSlot)) {
        self.each_above(0, f);
    }
    /// The same, but without tables that have only what is in modules before `root`.
    pub fn each_above(&self, root: u32, mut f: impl FnMut(&NameSlot)) {
        for c in self.route.iter().flat_map(|r| &r.sees) {
            let (p, mask) = crate::shared::names_of(*c);
            for i in 0..if p.is_null() { 0 } else { mask + 1 } {
                let e = unsafe { &*p.add(i) };
                if e.key != 0 {
                    f(e);
                }
            }
        }
        for o in self.old.iter().rev().filter(|o| o.2[0] > root) {
            for i in 0..=o.1 {
                let e = unsafe { &*o.0.add(i) };
                if e.key != 0 {
                    f(e);
                }
            }
        }
        self.new_ones().for_each(f);
    }
    #[cold]
    fn older(&self, owner: Owner, sym: u32) -> Option<&NameSlot> {
        if let Some(r) = &self.route {
            if let Ok(e) = r.find(owner, sym) {
                return e;
            }
        }
        let key = owner.key(sym);
        let home = Self::home(key, sym);
        for (t, mask, bound) in &self.old {
            if owner.0 & 0xfff_ffff >= bound[(owner.0 >> 30) as usize] {
                break;
            }
            let mut i = home;
            loop {
                let e = unsafe { &*t.add(i & mask) };
                if e.key == key {
                    return Some(e);
                }
                if e.key == 0 {
                    break;
                }
                i += 1;
            }
        }
        None
    }
    /// Makes room for `more` names. A new table is at most half full: bodies look up names all the time, and at 70%
    /// that takes four probes more.
    pub fn reserve(&mut self, more: usize) {
        self.n += more;
        let old = (self.slots, self.mask);
        if self.n * 3 <= (self.mask + 1) * 2 {
            return;
        }
        let c = (self.n * 2).next_power_of_two();
        (self.slots, self.mask) = (reserve(c * std::mem::size_of::<NameSlot>()) as *mut NameSlot, c - 1);
        for i in 0..=old.1 {
            let e = unsafe { *old.0.add(i) };
            if e.key != 0 {
                unsafe {
                    *self.slots.add(self.find(e.owner(), e.sym())) = e;
                }
            }
        }
    }
    #[inline]
    pub fn home(key: u64, sym: u32) -> usize {
        (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 24) as usize ^ sym as usize
    }
    #[inline]
    fn key(&self, i: usize) -> &AtomicU64 {
        unsafe { AtomicU64::from_ptr(&raw mut (*self.slots.add(i)).key) }
    }
    #[inline]
    fn find(&self, owner: Owner, sym: u32) -> usize {
        let key = owner.key(sym);
        let mut i = Self::home(key, sym);
        loop {
            let e = self.key(i & self.mask).load(Relaxed);
            if e == key || e == 0 {
                return i & self.mask;
            }
            i += 1;
        }
    }
    /// What is not there has an entry of its own, not the free slot where the search ended: another thread may just be
    /// entering another name there.
    #[inline]
    pub fn get(&self, owner: impl Into<Owner>, sym: u32) -> &NameSlot {
        let owner = owner.into();
        static NONE: NameSlot = NameSlot { key: 0, ty: Def::NONE, tvis: 0, val: Def::NONE, vvis: 0 };
        let i = self.find(owner, sym);
        if self.key(i).load(Relaxed) == owner.key(sym) {
            return unsafe { &*self.slots.add(i) };
        }
        if self.old.is_empty() && self.route.is_none() {
            &NONE
        } else {
            self.older(owner, sym).unwrap_or(&NONE)
        }
    }
    /// How many impls there are under this name, see `G::list_impl`, and the first one + 1. Others may be entering
    /// more.
    #[inline]
    pub fn listed(&self, of: TraitId, head: u32) -> (u32, u32) {
        let e = std::ptr::from_ref(self.get(Owner::of_trait(of), head)) as *const [AtomicU64; 3];
        // SAFETY: a `NameSlot` is three such words. Nobody writes to `get`'s own slot for what is not there.
        let e = Entry(unsafe { &*e });
        (e.0[1].load(Relaxed) as u32, e.0[2].load(Acquire) as u32)
    }
    /// The entry of a name, to change it. Adds the name if it is new.
    #[inline]
    pub fn at(&self, owner: impl Into<Owner>, sym: u32) -> Entry<'_> {
        let owner = owner.into();
        let key = owner.key(sym);
        loop {
            let i = self.find(owner, sym);
            if self.key(i).load(Relaxed) == key || self.key(i).compare_exchange(0, key, Relaxed, Relaxed).is_ok() {
                return Entry(unsafe { &*(self.slots.add(i) as *const [AtomicU64; 3]) });
            }
        }
    }
    /// The two numbers that `listed` gives, in serial code.
    pub fn list(&self, of: TraitId, head: u32, n: u32, first: u32) {
        let e = self.at(Owner::of_trait(of), head);
        e.0[1].store(n as u64, Relaxed);
        e.0[2].store(first as u64, Relaxed);
    }
    pub fn set(&self, owner: impl Into<Owner>, sym: u32, ns: usize, x: Def) {
        self.at(owner, sym).0[1 + ns].store(x.bits() as u64, Relaxed);
    }
}
/// A `NameSlot` that several threads may write: key, then what the name stands for as type (`ns` 0) and value (1).
/// These are a definition, and above it its visibility or, for `IMPORT`, how many imports may still define the name.
#[derive(Clone, Copy)]
pub struct Entry<'a>(&'a [AtomicU64; 3]);
/// The definition in a word of an `Entry`.
#[inline(always)]
fn def_of(w: u64) -> Def {
    Def::of_bits(w as u32)
}
impl Entry<'_> {
    #[inline]
    pub fn get(self, ns: usize) -> Def {
        def_of(self.0[1 + ns].load(Relaxed))
    }
    pub fn put(self, ns: usize, x: u32) {
        self.0[1 + ns].store(x as u64, Release);
    }
    /// Replaces the word `w` by `f(w)`, or leaves it: false.
    #[inline]
    fn update(self, ns: usize, f: impl Fn(u64) -> Option<u64>) -> bool {
        let e = &self.0[1 + ns];
        let mut w = e.load(Relaxed);
        loop {
            let Some(new) = f(w) else { return false };
            match e.compare_exchange(w, new, Relaxed, Relaxed) {
                Ok(_) => return true,
                Err(x) => w = x,
            }
        }
    }
    /// Enters a definition; false if there is one already.
    #[inline]
    pub fn define(self, ns: usize, x: Def, vis: u32) -> bool {
        self.update(ns, |w| {
            if w == 0 || dk(def_of(w)) == d::IMPORT {
                Some(x.bits() as u64 | (vis as u64) << 32)
            } else {
                None
            }
        })
    }
    /// Enters `x`, or makes it visible within `vis` too if it is there.
    pub fn widen(self, g: &G, ns: usize, x: Def, vis: u32) {
        self.update(ns, |w| {
            if w == 0 || g.is_visible(vis, (w >> 32) as u32) {
                Some(x.bits() as u64 | (vis as u64) << 32)
            } else {
                None
            }
        });
    }
    /// Another definition for the same name.
    pub fn mean(self, ns: usize, x: Def) {
        self.update(ns, |w| Some(w >> 32 << 32 | x.bits() as u64));
    }
    /// Notes that an import may define the name.
    #[inline]
    pub fn hold(self, ns: usize) {
        self.update(ns, |w| {
            if w == 0 || dk(def_of(w)) == d::IMPORT {
                Some((w | mkdef(d::IMPORT, 0).bits() as u64) + (1 << 32))
            } else {
                None
            }
        });
    }
    /// One of them does not.
    #[inline]
    pub fn release(self, ns: usize) {
        self.update(ns, |w| {
            if dk(def_of(w)) != d::IMPORT {
                None
            } else if w >> 32 == 1 {
                Some(0)
            } else {
                Some(w - (1 << 32))
            }
        });
    }
}
