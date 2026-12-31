//! The hash tables: `Ids`, sets of numbers whose keys are elsewhere, and `Names`, what each name stands for in a
//! module.
use crate::limits;
use derust_traits::term::Kind;
use crate::memory::rows;
use crate::{glob::*, util::*};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};

/// What a name stands for, and the modules in which that is visible. Each namespace is one word (`Names::word`).
#[derive(Clone, Copy)]
#[repr(C, align(8))]
pub struct NameSlot {
    pub key: u64,
    pub ty: Def,
    pub tvis: ModId,
    pub val: Def,
    pub vvis: ModId,
}

pub use derust_rows::hash::{Bh, Hh, Ids, Slots};

/// Whose a name in `Names` is: that of a module or block, 0 for what stands above all crates, or of a type or trait.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub struct Owner(u32);
impl Owner {
    const TYPE: u32 = 1 << 31;
    const TRAIT: u32 = 1 << 30;
    const FAR: u32 = 1 << 29;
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
    /// For `Fx::cached` alone: what every module can see of this one.
    #[inline(always)]
    pub const fn from_afar(module: ModId) -> Owner {
        Owner(Self::FAR | module.bits())
    }
    /// For `Fx::cached` alone, with a `sym` that no name has: any item.
    #[inline(always)]
    pub const fn of_item(x: Def) -> Owner {
        Owner(x.bits())
    }
    #[inline(always)]
    pub const fn is_type(self) -> bool {
        self.0 & Self::TYPE != 0
    }
    #[inline(always)]
    pub fn as_module(self) -> Option<ModId> {
        (self.0 < Self::TRAIT).then_some(ModId::at(self.0))
    }
    /// With a name the key of an entry, here and in `Fx::cached`. Never 0.
    #[inline(always)]
    pub fn key(self, sym: u32) -> u64 {
        (self.0 as u64) << 32 | (sym as u64 + 1)
    }
}
impl From<ModId> for Owner {
    #[inline(always)]
    fn from(module: ModId) -> Owner {
        Owner(module.bits())
    }
}
crate::plain! {
    NameSlot { key ty tvis val vvis }
    Entry { words }
}
impl NameSlot {
    pub const NONE: NameSlot = NameSlot { key: 0, ty: Def::NONE, tvis: ModId::TOP, val: Def::NONE, vvis: ModId::TOP };
    #[inline(always)]
    pub fn owner(&self) -> Owner {
        Owner((self.key >> 32) as u32)
    }
    #[inline(always)]
    pub fn sym(&self) -> u32 {
        self.key as u32 - 1
    }
}

/// A `NameSlot` in a table, where several threads may write it: key, then what the name stands for as type (`ns` 0) and
/// value (1). These are a definition, and above it its visibility or, for `IMPORT`, how many imports may still define
/// the name.
#[repr(transparent)]
pub struct Entry {
    words: [AtomicU64; 3],
}
crate::zeroed! {
    Entry { words }
}
/// Slots for names, as many as a power of two. Where the key is 0 there is none. It is one that is filled, or one of an
/// image, which nothing changes.
#[derive(Clone, Copy)]
pub struct Table(&'static [Entry]);
impl Table {
    pub fn over(slots: &'static [Entry]) -> Table {
        assert!(slots.len().is_power_of_two());
        Table(slots)
    }
    /// The entry of the name with `key`, or the free one where the search for it ends, and whether that is its own.
    /// `home`: `Names::home` of it.
    #[inline]
    fn find(self, key: u64, home: usize) -> (&'static Entry, bool) {
        for i in 0..self.0.len() {
            let e = &self.0[home.wrapping_add(i) & (self.0.len() - 1)];
            match e.words[0].load(Relaxed) {
                0 => return (e, false),
                k if k == key => return (e, true),
                _ => {}
            }
        }
        // Nobody lets it come to that: `reserve` makes room, and `at` counts.
        limits::is_full("the program is too big: a table of names is full")
    }
    #[inline]
    fn seek(self, key: u64, home: usize) -> Option<&'static Entry> {
        let (e, is_there) = self.find(key, home);
        is_there.then_some(e)
    }
    fn all(self) -> impl Iterator<Item = NameSlot> {
        self.0.iter().filter(|e| e.words[0].load(Relaxed) != 0).map(|e| e.read())
    }
}
/// Open-addressed (owner, symbol) -> definitions table. Several threads may
/// enter names at once, which are to be read when they are done; `reserve` has made room before, so the table never
/// grows meanwhile. Below it may lie the tables of images, the last one first, which nothing changes. They are asked
/// about names in modules, types and traits that their images know.
pub struct Names {
    table: Table,
    n: usize,
    old: Vec<OldNames>,
    /// In a project: where the names of other crates are.
    route: Option<Route>,
    /// Of one that never grows: how many names are there, and how many there may be.
    most: Option<(AtomicUsize, usize)>,
}
/// Names of other crates of a project. Each crate has a table of its own; what is asked about says whose it is.
pub struct Route {
    pub own: u16,
    pub lists: crate::shared::One<crate::shared::Lists>,
    /// To find the crate of a struct or enum.
    pub terms: derust_traits::term::Global,
    /// `$crate` of each crate, a name in module 0.
    pub roots: Vec<NameSlot>,
    pub sees: crate::shared::Sees,
    /// The names of each crate below, in the order of `sees`.
    pub tables: Vec<Table>,
}
impl Route {
    /// The entry of a name that is not of this crate, or whether the library has to be asked.
    #[inline]
    fn find(&self, of: Owner, sym: u32) -> Result<Option<NameSlot>, ()> {
        let owner = of.0;
        let in_crate = |c: u16| {
            Some(
                self.tables
                    .get(self.sees.place(c)?)?
                    .seek(of.key(sym), Names::home(of.key(sym), sym))?
                    .read(),
            )
        };
        let row = match owner >> 30 {
            // A block with items: whose it is says its token.
            0 if owner == 0 && sym & BLOCK != 0 => {
                return match crate::shared::crate_of_piece(sym & !BLOCK) {
                    0 => Err(()),
                    c if c == self.own => Ok(None),
                    c => Ok(in_crate(c)),
                };
            }
            0 if owner == 0 => return self.roots.iter().find(|r| r.key as u32 == sym + 1).map(|r| Some(*r)).ok_or(()),
            0 => owner,
            // One that another crate is just entering has no impl yet: then there are only those of the library.
            1 if sym & HEAD != 0 && sym < 2 * HEAD => {
                return self.lists.impls.here(of, sym).filter(|e| e.val.is_some()).map(Some).ok_or(())
            }
            1 => owner & !Owner::TRAIT,
            _ => match self.terms.kind(Ty::of_bits(owner & !Owner::TYPE).term()) {
                Kind::Adt(a) => a.0,
                // Items of `dyn Trait`, by the crate of the trait: few ask for these.
                Kind::Dyn => return self.sees.list.iter().find_map(|c| in_crate(*c)).map(Some).ok_or(()),
                _ => return Err(()),
            },
        };
        match crate::shared::crate_of_row(row) {
            0 => Err(()),
            c if c == self.own => Ok(None),
            c => Ok(in_crate(c)),
        }
    }
}
/// A table of an image, and the numbers of modules, traits and types that it knows.
pub type OldNames = (Table, [u32; 3]);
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
    pub alloc: Option<ModId>,
    pub std: Option<ModId>,
}
/// `G::head` of a type parameter: impls for every type.
pub const ANY: u32 = 1 << 25 | 8;
impl Names {
    pub fn new() -> Self {
        let c = 1024;
        Names { table: Table::over(rows(c)), n: 0, old: vec![], route: None, most: None }
    }
    /// One that never grows, for `most` names: many crates write to it.
    pub fn fixed(most: usize) -> Self {
        let slots = (most + most / 4 + 1).next_power_of_two();
        Names { table: Table::over(rows(slots)), most: Some((0.into(), most)), ..Names::new() }
    }
    /// The first `old` are those of the library.
    pub fn stand_among(&mut self, library: &Names, route: Route) {
        self.old = library.old.clone();
        self.route = Some(route);
    }
    /// The names that are new here, for the crates above.
    pub fn own(&self) -> Table {
        self.table
    }
    /// Only in this table.
    #[inline]
    pub fn here(&self, owner: Owner, sym: u32) -> Option<NameSlot> {
        let key = owner.key(sym);
        self.table.seek(key, Self::home(key, sym)).map(|e| e.read())
    }
    pub fn stand_on(&mut self, l: Vec<OldNames>) {
        self.old = l;
    }
    /// The entries that are new here.
    pub fn new_ones(&self) -> impl Iterator<Item = NameSlot> {
        self.table.all()
    }
    /// All entries; one that comes later replaces an earlier one with the same key.
    pub fn each(&self, f: impl FnMut(&NameSlot)) {
        self.each_above(ModId::TOP, f);
    }
    /// The same, but without tables that have only what is in modules before `root`.
    pub fn each_above(&self, root: ModId, mut f: impl FnMut(&NameSlot)) {
        let of_others = self.route.iter().flat_map(|r| &r.tables).copied();
        let of_images = self.old.iter().rev().filter(|o| o.1[0] > root.bits()).map(|o| o.0);
        for t in of_others.chain(of_images).chain([self.table]) {
            t.all().for_each(|e| f(&e));
        }
    }
    #[cold]
    fn older(&self, owner: Owner, sym: u32) -> Option<NameSlot> {
        if let Some(r) = &self.route {
            if let Ok(e) = r.find(owner, sym) {
                return e;
            }
        }
        let key = owner.key(sym);
        let home = Self::home(key, sym);
        self.old
            .iter()
            .take_while(|(_, bound)| owner.0 & 0xfff_ffff < bound[(owner.0 >> 30) as usize])
            .find_map(|(t, _)| t.seek(key, home))
            .map(|e| e.read())
    }
    /// Makes room for `more` names. A new table is at most half full: bodies look up names all the time, and at 70%
    /// that takes four probes more.
    pub fn reserve(&mut self, more: usize) {
        self.n += more;
        let old = self.table;
        let room = old.0.len();
        if self.n * 3 <= room * 2 {
            return;
        }
        self.table = Table::over(rows((self.n * 2).next_power_of_two()));
        for e in old.all() {
            let (new, _) = self.table.find(e.key, Self::home(e.key, e.sym()));
            new.write(e);
        }
    }
    #[inline]
    pub fn home(key: u64, sym: u32) -> usize {
        (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 24) as usize ^ sym as usize
    }
    /// What the name stands for: nothing if it is not there.
    #[inline]
    pub fn get(&self, owner: impl Into<Owner>, sym: u32) -> NameSlot {
        let owner = owner.into();
        let key = owner.key(sym);
        match self.table.seek(key, Self::home(key, sym)) {
            Some(e) => e.read(),
            None if self.old.is_empty() && self.route.is_none() => NameSlot::NONE,
            None => self.older(owner, sym).unwrap_or(NameSlot::NONE),
        }
    }
    /// How many impls there are under this name, see `G::list_impl`, and the first one + 1. Others may be entering
    /// more.
    #[inline]
    pub fn listed(&self, of: TraitId, head: u32) -> (u32, u32) {
        let e = self.get(Owner::of_trait(of), head);
        (e.ty.bits(), e.val.bits())
    }
    /// The entry of a name, to change it. Adds the name if it is new.
    #[inline]
    pub fn at(&self, owner: impl Into<Owner>, sym: u32) -> &'static Entry {
        let key = owner.into().key(sym);
        let home = Self::home(key, sym);
        loop {
            let (e, is_there) = self.table.find(key, home);
            if is_there {
                return e;
            }
            if self.most.as_ref().is_some_and(|(n, most)| n.load(Relaxed) >= *most) {
                limits::is_full("the project is too big: too many impls");
            }
            if e.words[0].compare_exchange(0, key, Relaxed, Relaxed).is_ok() {
                if let Some((n, _)) = &self.most {
                    n.fetch_add(1, Relaxed);
                }
                return e;
            }
        }
    }
    /// The two numbers that `listed` gives, in serial code.
    pub fn list(&self, of: TraitId, head: u32, n: u32, first: u32) {
        let e = self.at(Owner::of_trait(of), head);
        e.words[1].store(n as u64, Relaxed);
        e.words[2].store(first as u64, Relaxed);
    }
    pub fn set(&self, owner: impl Into<Owner>, sym: u32, ns: usize, x: Def) {
        self.at(owner, sym).words[1 + ns].store(x.bits() as u64, Relaxed);
    }
}
/// The definition in a word of an `Entry`.
#[inline(always)]
fn def_of(w: u64) -> Def {
    Def::of_bits(w as u32)
}
impl Entry {
    /// What is there now. What was `put` is seen with all that was written before it.
    #[inline(always)]
    fn read(&self) -> NameSlot {
        let (ty, val) = (self.words[1].load(Acquire), self.words[2].load(Acquire));
        NameSlot {
            key: self.words[0].load(Relaxed),
            ty: def_of(ty),
            tvis: ModId::at((ty >> 32) as u32),
            val: def_of(val),
            vvis: ModId::at((val >> 32) as u32),
        }
    }
    fn write(&self, e: NameSlot) {
        self.words[0].store(e.key, Relaxed);
        self.words[1].store(e.ty.bits() as u64 | (e.tvis.bits() as u64) << 32, Relaxed);
        self.words[2].store(e.val.bits() as u64 | (e.vvis.bits() as u64) << 32, Relaxed);
    }
    pub fn put(&self, ns: usize, x: u32) {
        self.words[1 + ns].store(x as u64, Release);
    }
    /// Replaces the word `w` by `f(w)`, or leaves it: false.
    #[inline]
    fn update(&self, ns: usize, f: impl Fn(u64) -> Option<u64>) -> bool {
        let e = &self.words[1 + ns];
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
    pub fn define(&self, ns: usize, x: Def, vis: ModId) -> bool {
        self.update(ns, |w| {
            if w == 0 || dk(def_of(w)) == d::IMPORT {
                Some(x.bits() as u64 | (vis.bits() as u64) << 32)
            } else {
                None
            }
        })
    }
    /// Enters `x`, or makes it visible within `vis` too if it is there.
    pub fn widen(&self, g: &G, ns: usize, x: Def, vis: ModId) {
        self.update(ns, |w| {
            if w == 0 || g.is_visible(vis, ModId::at((w >> 32) as u32)) {
                Some(x.bits() as u64 | (vis.bits() as u64) << 32)
            } else {
                None
            }
        });
    }
    /// Another definition for the same name.
    pub fn mean(&self, ns: usize, x: Def) {
        self.update(ns, |w| Some(w >> 32 << 32 | x.bits() as u64));
    }
    /// Notes that an import may define the name.
    #[inline]
    pub fn hold(&self, ns: usize) {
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
    pub fn release(&self, ns: usize) {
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

#[test]
fn a_full_table_of_names_ends_the_search() {
    let names = Names::fixed(4);
    let of = |i: u32| Owner::from(ModId::at(i));
    let enter = |i: u32| guard(|| names.set(of(i), 7, 0, ModId::at(i).def()));
    assert!((1..5).all(|i| enter(i).is_ok()) && enter(3).is_ok());
    assert!(enter(5).is_err_and(|e| e.msg.contains("too many impls")));
    assert!((1..5).all(|i| names.here(of(i), 7).is_some()) && names.here(of(5), 7).is_none());
    // Not even one place is free, to which nobody lets it come.
    let table = Table::over(rows(4));
    (1..5).for_each(|i| {
        let key = of(i).key(7);
        table.find(key, Names::home(key, 7)).0.words[0].store(key, Relaxed);
    });
    let key = of(5).key(7);
    assert!(guard(|| table.seek(key, Names::home(key, 7)).is_some()).is_err());
}
