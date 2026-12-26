//! Which types need drop, what drops and clones them, and what is in a box.
use crate::glob::*;
use std::sync::atomic::{AtomicU8, Ordering::*};

impl G {
    /// Does dropping a value of type `t` do anything? 0 no, 1 that depends on parameters, 2 yes. Closures in it must be
    /// finished.
    #[inline]
    pub fn nd(&self, t: Ty) -> u8 {
        if mods(t) != 0 || t < t::NPRIM {
            return 0;
        }
        match unsafe { AtomicU8::from_ptr(self.nds.spot(t as usize)).load(Relaxed) } & 3 {
            0 => self.find_nd(t),
            x => x - 1,
        }
    }
    #[inline]
    pub fn needs_drop(&self, t: Ty) -> bool {
        self.nd(t) == 2
    }
    /// The same while bodies are read: what a closure in `t` returns or holds may be an `impl Trait`, which counts as
    /// if it did something, as in rustc.
    pub fn drops_now(&self, t: Ty) -> bool {
        match self.nd(t) {
            0 => false,
            1 => !self.hasp(t),
            _ => true,
        }
    }
    #[inline(never)]
    fn find_nd(&self, t: Ty) -> u8 {
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        if DEPTH.get() > 200 {
            if let Tk::Closure(..) = self.tys[t as usize] {
                endless_closure(self, &[t]);
            }
            fail(
                self.adt(t).map_or(0, |a| crate::attr::head_of(self, a.tok - 1)),
                format!("recursive type `{}` has infinite size", self.tyname(t)),
            );
        }
        let level = Nest::on(&DEPTH);
        let r = if !*self.dr {
            0
        } else {
            match self.tys[t as usize] {
                Tk::Param(_) | Tk::Proj(..) => 1,
                Tk::Dyn(..) => 2,
                Tk::Array(e, n) => {
                    if n == 0 {
                        0
                    } else {
                        self.nd(e)
                    }
                }
                Tk::Slice(e) => self.nd(e),
                Tk::App(a, ..) if a == self.lang[La::MANUALLY as usize] => 0,
                Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if self.adts[a as usize].drop != 0 => 2,
                Tk::App(a, ..) if a == self.lang[La::MAYBE_UNINIT as usize] => 0,
                _ => self.drop_fields(t).iter().map(|x| self.nd(x.2)).max().unwrap_or(0),
            }
        };
        drop(level);
        // A closure may hold an opaque type, which is known only later.
        if r != 1 || self.hasp(t) {
            unsafe {
                AtomicU8::from_ptr(self.nds.spot(t as usize)).fetch_or(r + 1, Relaxed);
            }
        }
        r
    }
    /// Does it depend on an associated type if dropping a value of the generic type `t` does anything, as that of
    /// `Peekable<I>` with an `I::Item`? What the arguments need does not tell then.
    #[cold]
    pub fn nd_items(&self, t: Ty, seen: &mut Vec<Ty>) -> bool {
        if self.nd(t) != 1 || seen.contains(&t) {
            return false;
        }
        seen.push(t);
        match self.tys[t as usize] {
            Tk::Proj(..) => true,
            Tk::Param(_) => false,
            Tk::Array(e, _) | Tk::Slice(e) => self.nd_items(e, seen),
            _ => self.drop_fields(t).iter().any(|x| self.nd_items(x.2, seen)),
        }
    }
    /// `f()`, which says something about type `t`, kept in the two bits of `nds` from `at` on; not while impls are
    /// read, nor what a closure or a parameter may change.
    fn once(&self, t: Ty, at: u8, f: impl FnOnce() -> bool) -> bool {
        let x = unsafe { AtomicU8::from_ptr(self.nds.spot(t as usize)) };
        match x.load(Relaxed) >> at & 3 {
            0 => {}
            n => return n == 2,
        }
        let r = f();
        if *self.ready >= 3 && !self.hasp(t) && !self.hasc(t) {
            x.fetch_or((1 + r as u8) << at, Relaxed);
        }
        r
    }
    /// `needs_drop` in a program where no drop does anything, see `drop_impl`.
    #[cold]
    pub fn has_glue(&self, t: Ty) -> bool {
        mods(t) == 0
            && t >= t::NPRIM
            && match self.tys[t as usize] {
                Tk::Array(e, n) => n != 0 && self.has_glue(e),
                Tk::App(a, ..)
                    if a == self.lang[La::MANUALLY as usize] || a == self.lang[La::MAYBE_UNINIT as usize] =>
                {
                    false
                }
                _ => {
                    self.adt(t).is_some_and(|a| a.drop != 0)
                        || self.once(t, 2, || !self.parts(t, |t| self.has_glue(t)).is_empty())
                }
            }
    }
    /// May a value of `t` change behind `&`: is an `UnsafeCell` in it, or a type parameter?
    #[cold]
    pub fn cells(&self, t: Ty) -> bool {
        if mods(t) != 0 || t < t::NPRIM {
            return false;
        }
        match self.tys[t as usize] {
            Tk::Param(_) | Tk::Proj(..) => true,
            Tk::Array(e, n) => n != 0 && self.cells(e),
            Tk::App(a, ..) if a == self.lang[La::UNSAFE_CELL as usize] => true,
            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) | Tk::Tuple(..) | Tk::Closure(..) => {
                self.once(t, 4, || !self.parts(t, |t| self.cells(t)).is_empty())
            }
            _ => false,
        }
    }
    /// The fields of `t` that may need drop, in the order they are dropped: (variant or NONE, field as in `FIELD`,
    /// type).
    pub fn drop_fields(&self, t: Ty) -> Vec<(u32, u32, Ty)> {
        if self.is_union(t) {
            return vec![];
        }
        self.parts(t, |t| self.nd(t) != 0)
    }
    /// The same for a value of which the parts that are `kid`s are taken care of one by one: of an array these and the
    /// runs between them, last first.
    pub fn open_fields(&self, t: Ty, kid: impl Fn(u32) -> bool) -> Vec<(u32, u32, Ty)> {
        let Tk::Array(e, n) = self.tys[t as usize] else {
            return self.drop_fields(t);
        };
        let (mut l, mut a) = (vec![], 0);
        for i in 0..=n {
            if i == n || kid(i) {
                if i > a {
                    l.push((NONE, a, self.intern(Tk::Array(e, i - a))));
                }
                if i < n {
                    l.push((NONE, i, e));
                }
                a = i + 1;
            }
        }
        l.reverse();
        l
    }
    pub fn parts(&self, t: Ty, which: impl Fn(Ty) -> bool) -> Vec<(u32, u32, Ty)> {
        let (a, args): (u32, &[Ty]) = match self.tys[t as usize] {
            Tk::Tuple(a, n) => {
                return self
                    .tylist
                    .slice(a as usize, n as usize)
                    .iter()
                    .enumerate()
                    .filter(|x| which(*x.1))
                    .map(|(i, t)| (NONE, i as u32, *t))
                    .collect()
            }
            Tk::Closure(c, a) => {
                let c = &self.clos[c as usize];
                let a = self.tuple_of(a);
                return self
                    .tylist
                    .slice(c.caps as usize, c.ncaps as usize)
                    .iter()
                    .map(|t| self.subst(*t, a))
                    .chain(if c.lends != 0 && c.kind >= CORO {
                        self.room(t).map(|r| r.0)
                    } else {
                        None
                    })
                    .enumerate()
                    .filter(|x| which(x.1))
                    .map(|(i, t)| (NONE, i as u32, t))
                    .collect();
            }
            Tk::Struct(a) | Tk::Enum(a) => (a, &[]),
            Tk::App(a, s, n) => (a, self.tylist.slice(s as usize, n as usize)),
            _ => return vec![],
        };
        crate::ceval::fields(self, a);
        let ad = &self.adts[a as usize];
        let mut l = vec![];
        let mut add = |v: u32, f: u32, n: u32| {
            for i in f..f + n {
                let t = self.subst(self.fields[i as usize].ty, args);
                if which(t) {
                    l.push((v, i, t));
                }
            }
        };
        if !ad.is_enum() {
            add(NONE, ad.fields, ad.nfields);
        } else {
            for v in ad.variants..ad.variants + ad.nvariants {
                let x = &self.variants[v as usize];
                add(v, x.fields, x.nfields);
            }
        }
        l
    }
    /// Does `clone` just copy the bits of concrete type `t`?
    pub fn flat(&self, t: Ty) -> bool {
        if mods(t) != 0 || t < t::NPRIM {
            return true;
        }
        match self.tys[t as usize] {
            Tk::Array(e, n) => n == 0 || self.flat(e),
            Tk::Struct(a) | Tk::Enum(a) if self.adts[a as usize].derive & 3 == 3 => true, // as rustc's `derive` does it
            Tk::App(..) if self.by_hand(CLONE, t) => false,
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if self.adts[a as usize].derive >> CLONE & 1 == 0 => {
                self.adts[a as usize].derive >> (HAND + CLONE) & 1 == 0
            }
            _ => self.clone_fields(t).is_empty(),
        }
    }
    /// The fields whose `clone` does more, as in `drop_fields`.
    pub fn clone_fields(&self, t: Ty) -> Vec<(u32, u32, Ty)> {
        if self.is_union(t) {
            return vec![];
        }
        self.parts(t, |t| !self.flat(t))
    }
    /// The code of the `drop` that type `t` itself implements.
    pub fn own_drop(&self, a: &Adt, t: Ty, depth: u32) -> CodeRef {
        let f = di(self.iitems[self.timpls[a.drop as usize - 1].items as usize]) as u32;
        if self.fns[f as usize].np == 0 {
            return self.plain_fn(f);
        }
        let Some(s) = self.select(DROP, t, 0) else {
            fail(a.tok, "`Drop` is not implemented for all types of this kind")
        };
        CodeRef::of_instance(self.instance(f, s.iargs, depth))
    }
    /// Where in a box of type `t` the pointer is.
    pub fn box_ptr(&self, t: Ty) -> i32 {
        self.field_off(t, self.adts[self.lang[La::BOX as usize] as usize].fields) as i32
    }
    /// Is struct `a` `#[fundamental]`, that is `Box<T>` or `Pin<T>`? It is as local as `T`.
    pub fn funda(&self, a: u32) -> bool {
        a != 0
            && (a == self.lang[La::BOX as usize]
                || a == self.lang[La::PIN as usize]
                || !self.adts[a as usize].is_enum() && self.adts[a as usize].repr & crate::attr::LIKEREF != 0)
    }
    pub fn is_box(&self, t: Ty) -> bool {
        mods(t) == 0
            && self.lang[La::BOX as usize] != 0
            && matches!(self.tys[t as usize], Tk::App(a, ..) if a == self.lang[La::BOX as usize])
    }
    /// What is in a box of type `t`.
    pub fn boxed(&self, t: Ty) -> Ty {
        let Tk::App(_, s, _) = self.tys[t as usize] else {
            unreachable!()
        };
        self.tylist[s as usize]
    }
    /// The allocator of a box of type `t`, if it must be dropped once the memory is freed: where it is and its type.
    pub fn box_alloc(&self, t: Ty) -> Option<(i32, Ty)> {
        self.drop_fields(t).first().map(|&(_, i, a)| (self.field_off(t, i) as i32, a))
    }
    /// What to call to drop a box with what is in it. Its `drop` only frees the memory.
    pub fn box_drop(&self, t: Ty, depth: u32) -> CodeRef {
        let s = self.select(self.lang[La::BOXDROP as usize], t, 0).unwrap();
        let f = di(self.iitems[self.timpls[s.im as usize - 1].items as usize]) as u32;
        CodeRef::of_instance(self.instance(f, s.iargs, depth))
    }
    /// What to call, and with what offset into the value, to drop a value of type `t`, which needs it: the one `drop`
    /// that is concerned if there is only one, else the drop glue of the type.
    pub fn drop_target(&self, t: Ty, depth: u32) -> (CodeRef, u32) {
        let known = &self.dtarget[crate::pre::quiet() as usize];
        let w = known.read(t);
        if w != 0 {
            return (CodeRef::from_bits((w >> 32) as u32), w as u32 - 1);
        }
        if self.no_size(t) {
            fail(0, format!("unsupported: dropping a value of type `{}` in place", self.tyname(t)));
        }
        let (mut u, mut off) = (t, 0);
        let r = loop {
            if self.is_box(u) {
                break self.box_drop(u, depth);
            }
            if self.coro(u).is_some() {
                break CodeRef::of_instance(self.instance(FCORO, self.intern_tuple(&[u]), depth));
            }
            if let Tk::Array(e, n) = self.tys[u as usize] {
                if n == 1 {
                    u = e;
                    continue;
                }
                break CodeRef::NONE;
            }
            let l = self.drop_fields(u);
            if let Some(a) = self.adt(u).filter(|a| a.drop != 0) {
                break if l.is_empty() {
                    self.own_drop(a, u, depth)
                } else {
                    CodeRef::NONE
                };
            }
            if l.len() != 1 || l[0].0 != NONE || self.layout(l[0].2).lg > self.packed_to(u) {
                break CodeRef::NONE;
            }
            off += self.field_off(u, l[0].1) as u32;
            u = l[0].2;
        };
        let r = if r == CodeRef::NONE {
            CodeRef::of_instance(self.instance(FDROP, u, depth))
        } else {
            r
        };
        known.publish(t as usize, (r.bits() as u64) << 32 | (off + 1) as u64);
        (r, off)
    }
    /// `drop_target` for a value of which it is only known that it is aligned to `1 << al`.
    #[inline]
    pub fn drop_at(&self, t: Ty, al: u8, depth: u32) -> (CodeRef, u32) {
        if self.layout(t).lg <= al {
            self.drop_target(t, depth)
        } else {
            (CodeRef::of_instance(self.instance(FMOVED, t, depth)), 0)
        }
    }
}
