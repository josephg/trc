//! Which types need drop, what drops and clones them, and what is in a box.
use crate::glob::*;
use std::sync::atomic::Ordering::*;

impl G {
    /// Does dropping a value of type `t` do anything? Closures in it must be
    /// finished.
    #[inline]
    pub fn nd(&self, t: Ty) -> Answer {
        if mods(t) != 0 || t.is_prim() {
            return Answer::No;
        }
        match self.nds[t].load(Relaxed) & 3 {
            0 => self.find_nd(t),
            1 => Answer::No,
            2 => Answer::Maybe,
            _ => Answer::Yes,
        }
    }
    #[inline]
    pub fn needs_drop(&self, t: Ty) -> bool {
        self.nd(t) == Answer::Yes
    }
    /// The same while bodies are read: what a closure in `t` returns or holds may be an `impl Trait`, which counts as
    /// if it did something, as in rustc.
    pub fn drops_now(&self, t: Ty) -> bool {
        match self.nd(t) {
            Answer::No => false,
            Answer::Maybe => !self.hasp(t),
            _ => true,
        }
    }
    #[inline(never)]
    fn find_nd(&self, t: Ty) -> Answer {
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        if DEPTH.get() > 200 {
            if let Some(Tk::Closure(..)) = self.itself(t) {
                endless_closure(self, &[t]);
            }
            fail(
                self.adt(t).map_or(0, |a| crate::attr::head_of(self, a.tok - 1)),
                format!("recursive type `{}` has infinite size", self.tyname(t)),
            );
        }
        let level = Nest::on(&DEPTH);
        let r = if !self.dr.peek() {
            Answer::No
        } else {
            match self.tys[t] {
                Tk::Param(_) | Tk::Proj(..) => Answer::Maybe,
                Tk::Dyn(..) => Answer::Yes,
                Tk::Array(e, n) => {
                    if n.is_zero() {
                        Answer::No
                    } else {
                        self.nd(e)
                    }
                }
                Tk::Slice(e) => self.nd(e),
                Tk::App(a, ..) if self.is_lang(a, La::MANUALLY) => Answer::No,
                Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if self.adts[a].drop.is_some() => Answer::Yes,
                Tk::App(a, ..) if self.is_lang(a, La::MAYBE_UNINIT) => Answer::No,
                _ => self.drop_fields(t).iter().map(|x| self.nd(x.2)).max().unwrap_or(Answer::No),
            }
        };
        drop(level);
        // A closure may hold an opaque type, which is known only later.
        if r != Answer::Maybe || self.hasp(t) {
            self.nds[t].fetch_or(r as u8 + 1, Relaxed);
        }
        r
    }
    /// Does it depend on an associated type if dropping a value of the generic type `t` does anything, as that of
    /// `Peekable<I>` with an `I::Item`? What the arguments need does not tell then.
    #[cold]
    pub fn nd_items(&self, t: Ty, seen: &mut Vec<Ty>) -> bool {
        if self.nd(t) != Answer::Maybe || seen.contains(&t) {
            return false;
        }
        seen.push(t);
        match self.tys[t] {
            Tk::Proj(..) => true,
            Tk::Param(_) => false,
            Tk::Array(e, _) | Tk::Slice(e) => self.nd_items(e, seen),
            _ => self.drop_fields(t).iter().any(|x| self.nd_items(x.2, seen)),
        }
    }
    /// `f()`, which says something about type `t`, kept in the two bits of `nds` from `at` on; not while impls are
    /// read, nor what a closure or a parameter may change.
    fn once(&self, t: Ty, at: u8, f: impl FnOnce() -> bool) -> bool {
        let x = &self.nds[t];
        match x.load(Relaxed) >> at & 3 {
            0 => {}
            n => return n == 2,
        }
        let r = f();
        if self.ready.peek() >= 3 && !self.hasp(t) && !self.hasc(t) {
            x.fetch_or((1 + r as u8) << at, Relaxed);
        }
        r
    }
    /// `needs_drop` in a program where no drop does anything, see `drop_impl`.
    #[cold]
    pub fn has_glue(&self, t: Ty) -> bool {
        mods(t) == 0
            && !t.is_prim()
            && match self.tys[t] {
                Tk::Array(e, n) => !n.is_zero() && self.has_glue(e),
                Tk::App(a, ..) if self.is_lang(a, La::MANUALLY) || self.is_lang(a, La::MAYBE_UNINIT) => false,
                _ => {
                    self.adt(t).is_some_and(|a| a.drop.is_some())
                        || self.once(t, 2, || !self.parts(t, |t| self.has_glue(t)).is_empty())
                }
            }
    }
    /// May a value of `t` change behind `&`: is an `UnsafeCell` in it, or a type parameter?
    #[cold]
    pub fn cells(&self, t: Ty) -> bool {
        if mods(t) != 0 || t.is_prim() {
            return false;
        }
        match self.tys[t] {
            Tk::Param(_) | Tk::Proj(..) => true,
            Tk::Array(e, n) => !n.is_zero() && self.cells(e),
            Tk::App(a, ..) if self.is_lang(a, La::UNSAFE_CELL) => true,
            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) | Tk::Tuple(..) | Tk::Closure(..) => {
                self.once(t, 4, || !self.parts(t, |t| self.cells(t)).is_empty())
            }
            _ => false,
        }
    }
    /// The fields of `t` that may need drop, in the order they are dropped: (variant or NONE, field as in `FIELD`,
    /// type).
    pub fn drop_fields(&self, t: Ty) -> Vec<(Option<VariantId>, u32, Ty)> {
        if self.is_union(t) {
            return vec![];
        }
        self.parts(t, |t| self.nd(t) != Answer::No)
    }
    /// The same for a value of which the parts that are `kid`s are taken care of one by one: of an array these and the
    /// runs between them, last first.
    pub fn open_fields(&self, t: Ty, kid: impl Fn(u32) -> bool) -> Vec<(Option<VariantId>, u32, Ty)> {
        let Some(Tk::Array(e, n)) = self.itself(t) else {
            return self.drop_fields(t);
        };
        let (n, mut l, mut a) = (n.or_many(), vec![], 0);
        for i in 0..=n {
            if i == n || kid(i) {
                if i > a {
                    l.push((None, a, self.intern(Tk::Array(e, Len::of(i - a)))));
                }
                if i < n {
                    l.push((None, i, e));
                }
                a = i + 1;
            }
        }
        l.reverse();
        l
    }
    pub fn parts(&self, t: Ty, which: impl Fn(Ty) -> bool) -> Vec<(Option<VariantId>, u32, Ty)> {
        let (a, args): (AdtId, &[Ty]) = match self.tys[t] {
            Tk::Tuple(a) => {
                return self
                    .list(a)
                    .iter()
                    .enumerate()
                    .filter(|x| which(*x.1))
                    .map(|(i, t)| (None, i as u32, *t))
                    .collect()
            }
            Tk::Closure(c, a) => {
                let c = &self.clos[c];
                let a = self.tuple_of(a);
                return self
                    .list(c.caps.peek())
                    .iter()
                    .map(|t| self.subst(*t, a))
                    .chain(if c.lent.peek().is_some() {
                        self.room(t).map(|r| r.0)
                    } else {
                        None
                    })
                    .enumerate()
                    .filter(|x| which(x.1))
                    .map(|(i, t)| (None, i as u32, t))
                    .collect();
            }
            Tk::Struct(a) | Tk::Enum(a) => (a, &[]),
            Tk::App(a, s) => (a, self.list(s)),
            _ => return vec![],
        };
        crate::ceval::fields(self, a);
        let ad = &self.adts[a];
        let mut l = vec![];
        let mut add = |v: Option<VariantId>, f: FieldId, n: u32| {
            for i in f.run(n) {
                let t = self.subst(self.fields[i].ty, args);
                if which(t) {
                    l.push((v, i.bits(), t));
                }
            }
        };
        if !ad.is_enum() {
            add(None, ad.fields, ad.nfields);
        } else {
            for v in ad.variants.run(ad.nvariants) {
                let x = &self.variants[v];
                add(Some(v), x.fields, x.nfields);
            }
        }
        l
    }
    /// Does `clone` just copy the bits of concrete type `t`?
    pub fn flat(&self, t: Ty) -> bool {
        if mods(t) != 0 || t.is_prim() {
            return true;
        }
        match self.tys[t] {
            Tk::Array(e, n) => n.is_zero() || self.flat(e),
            Tk::Struct(a) | Tk::Enum(a) if self.adts[a].derive & 3 == 3 => true, // as rustc's `derive` does it
            Tk::App(..) if self.by_hand(CLONE, t) => false,
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if self.adts[a].derive >> CLONE.bits() & 1 == 0 => {
                self.adts[a].derive >> (HAND + CLONE.bits()) & 1 == 0
            }
            _ => self.once(t, 6, || self.clone_fields(t).is_empty()),
        }
    }
    /// The fields whose `clone` does more, as in `drop_fields`.
    pub fn clone_fields(&self, t: Ty) -> Vec<(Option<VariantId>, u32, Ty)> {
        if self.is_union(t) {
            return vec![];
        }
        self.parts(t, |t| !self.flat(t))
    }
    /// The code of the `drop` that type `t` itself implements.
    pub fn own_drop(&self, a: &Adt, t: Ty, depth: u32) -> CodeRef {
        let f =
            FnId::of(self.iitems[self.timpls[a.drop.get().expect("its own `drop` is asked for")].items as usize].def());
        if self.fns[f].np == 0 {
            return self.plain_fn(f);
        }
        let Some(s) = self.select(DROP, t, 0) else {
            fail(a.tok, "`Drop` is not implemented for all types of this kind")
        };
        self.instance_code(f.into(), s.iargs, depth)
    }
    /// Where in a box of type `t` the pointer is.
    pub fn box_ptr(&self, t: Ty) -> i32 {
        self.field_off(t, self.adts[self.lang_adt(La::BOX)].fields.bits()) as i32
    }
    /// Is struct `a` `#[fundamental]`, that is `Box<T>` or `Pin<T>`? It is as local as `T`.
    pub fn funda(&self, a: AdtId) -> bool {
        a.row() != 0
            && (self.is_lang(a, La::BOX)
                || self.is_lang(a, La::PIN)
                || !self.adts[a].is_enum() && self.adts[a].repr & crate::attr::LIKEREF != 0)
    }
    pub fn is_box(&self, t: Ty) -> bool {
        mods(t) == 0
            && self.lang[La::BOX as usize].peek() != 0
            && matches!(self.itself(t), Some(Tk::App(a, ..)) if self.is_lang(a, La::BOX))
    }
    /// What is in a box of type `t`.
    pub fn boxed(&self, t: Ty) -> Ty {
        let Some(Tk::App(_, s)) = self.itself(t) else {
            unreachable!()
        };
        self.list(s)[0]
    }
    /// The allocator of a box of type `t`, if it must be dropped once the memory is freed: where it is and its type.
    pub fn box_alloc(&self, t: Ty) -> Option<(i32, Ty)> {
        self.drop_fields(t).first().map(|&(_, i, a)| (self.field_off(t, i) as i32, a))
    }
    /// What to call to drop a box with what is in it. Its `drop` only frees the memory.
    pub fn box_drop(&self, t: Ty, depth: u32) -> CodeRef {
        let s = self.select(self.lang_tr(La::BOXDROP), t, 0).unwrap();
        let f = FnId::of(self.iitems[self.timpls[s.im].items as usize].def());
        self.instance_code(f.into(), s.iargs, depth)
    }
    /// What to call, and with what offset into the value, to drop a value of type `t`, which needs it: the one `drop`
    /// that is concerned if there is only one, else the drop glue of the type.
    pub fn drop_target(&self, t: Ty, depth: u32) -> (CodeRef, u32) {
        let other = crate::pre::other();
        // What calls the fns of a crate with other checks for overflow is rare: it finds out each time.
        let known = (!other.overflow).then(|| self.dtarget[other.ub as usize].row(t));
        if let Some(target) = known.and_then(|known| known.get()) {
            return target;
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
                break self.instance_code(FCORO.into(), self.intern_tuple(&[u]), depth);
            }
            if let Some(Tk::Array(e, n)) = self.itself(u) {
                if n == Len::of(1) {
                    u = e;
                    continue;
                }
                break CodeRef::NONE;
            }
            let l = self.drop_fields(u);
            if let Some(a) = self.adt(u).filter(|a| a.drop.is_some()) {
                break if l.is_empty() {
                    self.own_drop(a, u, depth)
                } else {
                    CodeRef::NONE
                };
            }
            if l.len() != 1 || l[0].0.is_some() || self.layout(l[0].2).lg > self.packed_to(u) {
                break CodeRef::NONE;
            }
            off += self.field_off(u, l[0].1) as u32;
            u = l[0].2;
        };
        let r = if r == CodeRef::NONE {
            self.instance_code(FDROP.into(), u, depth)
        } else {
            r
        };
        if let Some(known) = known {
            known.set(Some((r, off)));
        }
        (r, off)
    }
    /// `drop_target` for a value of which it is only known that it is aligned to `1 << al`.
    #[inline]
    pub fn drop_at(&self, t: Ty, al: u8, depth: u32) -> (CodeRef, u32) {
        if self.layout(t).lg <= al {
            self.drop_target(t, depth)
        } else {
            (self.instance_code(FMOVED.into(), t, depth), 0)
        }
    }
}
