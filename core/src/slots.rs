//! Lifetimes that are bound within a type: by a fn pointer, `for<'a> fn(&'a T)`, or by `dyn for<'a> Tr<'a>`.
//!  The numbers of types know nothing of lifetimes, except for these two kinds of types, which have a **mark**. It says
//! which places for a lifetime, *slots*, hold one that is bound right here. In `for<'a> fn(&'a u8, fn(&u8, &'a u8))`
//! the outer mark has the first slot and the third, the inner one that between them. So what is taken out of such a
//! type is an ordinary type. Without a mark all slots are free, as in `fn(&'static u8)`, and all free ones are alike,
//! as after rustc's erasure. So an alias, `Self` or a type that stands for a parameter needs no care: what comes from
//! there is free.
//!  A mark is a list, interned as a tuple, with one entry for each slot that is bound. It has the place, which is the
//! number of the argument (`RET` for the result) and that of the slot in it, and which of the lifetimes it is, in the
//! order in which they turn up. Marks are made where the text of a type is read. Types that differ only in marks fit
//! each other in `Fx::unify`: whether that is right is for a borrow checker to say. Where a type is looked up (impls,
//! `TypeId`, instances) they are different types.
use super::lifetimes::{Record, Slot};
use super::*;
use std::cell::Cell;

/// The result, as the number of an argument.
pub const RET: u32 = 255;
/// A lifetime in the parameters of a fn, which its result may leave out if it is the only one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Input {
    /// That number of the binder itself.
    Own(u32),
    Static,
    /// That number of a binder around it.
    Around {
        binder: usize,
        number: u32,
    },
    /// Nothing that can be seen from here declares the name.
    Name(u32),
}
impl Input {
    /// `r`: what `Fx::bound_by` says of `name`, which stands in binder `k`.
    pub fn new(r: Option<(usize, u32)>, name: u32, k: usize) -> Self {
        match r {
            Some((i, x)) if i == k => Input::Own(x),
            Some((binder, number)) => Input::Around { binder, number },
            None if name == s::STATIC => Input::Static,
            None => Input::Name(name),
        }
    }
}
/// A type that binds lifetimes and is being read.
#[derive(Default)]
pub struct Binder {
    /// Those of its `for<..>`, and which number each has: `NONE` before it turns up.
    pub names: Vec<(u32, u32)>,
    pub n: u32,
    /// Does `&T` or `'_` in it mean a lifetime that is bound here? In the parameters of a fn pointer or `Fn(..)`:
    /// `ARGS`. Or, in its result, the one that is in them: `OUT`.
    pub elides: u8,
    /// The lifetimes in the parameters, each once.
    pub inputs: Vec<Input>,
    /// Where the next slot is.
    arg: u32,
    off: u32,
    /// How many slots there are before this argument.
    base: u32,
    /// Does the object live as long as the reference to it, as nothing else is said?
    pub near: bool,
    marks: Marks,
    /// Was the reader within another such type, and which is the outermost that can be seen from here?
    was: bool,
    first: usize,
}
impl Binder {
    fn to_arg(&mut self, i: u32) {
        (self.arg, self.base, self.off) = (i, self.base + self.off, 0);
    }
}
pub const ARGS: u8 = 1;
pub const OUT: u8 = 2;
/// The argument, the slot in it, the lifetime.
pub type Marks = Vec<(u32, u32, u32)>;
/// The state of the reader; `binders` is empty outside of such types.
#[derive(Default)]
pub struct Slots {
    /// The associated type that was read last, and the arguments of its trait.
    pub projected: Option<(ATyId, Ty)>,
    /// The list of an associated type that may come next is read with `marking`.
    pub own_args: bool,
    /// Behind the last `+ 'a`.
    bound_at: u32,
    pub binders: Vec<Binder>,
    /// `&'a` stands before the token, where an object may begin, which then lives for `'a`: which binder, and which of
    /// its lifetimes.
    near: Option<(u32, usize, u32)>,
    /// What lifetimes.rs reads.
    pub rec: Option<Box<Record>>,
    /// The alias that the path before the cursor names.
    pub alias: Option<AliasId>,
    /// The types that it is given.
    pub alias_types: Vec<Ty>,
}

/// Goes over the slots of a type, to say which are bound. `up`: the same for what it is in; `base`: how many slots came
/// before this argument.
#[derive(Default)]
pub struct Life<'a> {
    marks: Marks,
    up: Option<&'a Life<'a>>,
    arg: Cell<u32>,
    off: Cell<u32>,
    base: Cell<u32>,
}
impl<'a> Life<'a> {
    pub fn new(marks: Marks, up: &'a Life<'a>) -> Life<'a> {
        Life { marks, up: Some(up), ..Default::default() }
    }
    pub fn at(&self) -> u32 {
        self.off.get()
    }
    pub fn to(&self, at: u32, n: u32) {
        self.off.set(at + n);
    }
    pub fn arg(&self, i: u32) {
        self.base.set(self.base.get() + self.off.get());
        (self.arg.set(i), self.off.set(0));
    }
    /// The lifetime of an object, before all else in it: only what is around it can bind that.
    pub fn own(&self) -> bool {
        let r = self.up.is_some_and(|u| u.is_bound(0));
        self.base.set(self.base.get() + 1);
        r
    }
    pub fn bound(&self) -> bool {
        self.is_bound(0)
    }
    /// Is the slot bound that is the `n`th from here?
    fn is_bound(&self, n: u32) -> bool {
        let n = n + self.off.get();
        self.marks.iter().any(|m| (m.0, m.1) == (self.arg.get(), n))
            || self.up.is_some_and(|u| u.is_bound(self.base.get() + n))
    }
    pub fn next(&self) -> bool {
        let r = self.is_bound(0);
        self.off.set(self.off.get() + 1);
        r
    }
}
/// A type taken apart: how many slots it has before those of its parts; `open`: it is not known how many it has.
pub struct Open<'g> {
    pub n: u32,
    pub parts: Parts<'g>,
    pub open: bool,
}
type Opens<'a, 'g> = &'a dyn Fn(Ty) -> Open<'g>;
/// The types that one is made of. There is an allocation only where
/// they stand nowhere yet.
pub enum Parts<'g> {
    One([Ty; 1]),
    Listed(&'g [Ty]),
    Made(Vec<Ty>),
}
impl Parts<'_> {
    const NONE: Self = Parts::Listed(&[]);
}
impl std::ops::Deref for Parts<'_> {
    type Target = [Ty];
    #[inline]
    fn deref(&self) -> &[Ty] {
        match self {
            Parts::One(t) => t,
            Parts::Listed(l) => l,
            Parts::Made(l) => l,
        }
    }
}
impl<'g> IntoIterator for Parts<'g> {
    type Item = Ty;
    type IntoIter = PartsIter<'g>;
    #[inline]
    fn into_iter(self) -> PartsIter<'g> {
        PartsIter { parts: self, at: 0 }
    }
}
pub struct PartsIter<'g> {
    parts: Parts<'g>,
    at: usize,
}
impl Iterator for PartsIter<'_> {
    type Item = Ty;
    #[inline]
    fn next(&mut self) -> Option<Ty> {
        let t = self.parts.get(self.at).copied();
        self.at += 1;
        t
    }
}
fn count(t: Ty, of: Opens) -> u32 {
    let o = of(t);
    o.n + o.parts.iter().map(|t| count(*t, of)).sum::<u32>()
}
/// `new` is `old` with types for some that were not known: from which slot to which each one comes that was there.
/// `at`: the next ones in both.
fn moved(old: Ty, new: Ty, of: Opens, at: &mut (u32, u32), out: &mut Vec<(u32, u32)>) {
    let (a, b) = (of(old), of(new));
    if a.open || a.parts.len() != b.parts.len() || a.n != b.n {
        at.1 += count(new, of);
        at.0 += count(old, of);
        return;
    }
    for i in 0..a.n {
        out.push((at.0 + i, at.1 + i));
    }
    (at.0, at.1) = (at.0 + a.n, at.1 + a.n);
    for (x, y) in a.parts.iter().zip(b.parts.iter()) {
        moved(*x, *y, of, at, out);
    }
}
/// The parts of a pointer or, of trait `tr`, an object with the content `l`: what a mark calls each, its type, and how
/// many slots come before that.
fn mark_parts(l: &[Ty], tr: Option<TraitId>, lifes: u32, list: &dyn Fn(Ty) -> Vec<Ty>) -> Vec<(u32, Ty, u32)> {
    let args = |l: &[Ty], r: Option<&Ty>| {
        l.iter()
            .enumerate()
            .map(|(i, t)| (i as u32, *t, 0))
            .chain(r.map(|t| (RET, *t, 0)))
            .collect()
    };
    if tr.is_none() {
        let n = marks(l).0;
        return args(&l[..n], l.get(n));
    }
    if tr.is_some_and(is_fn_trait) && !l.is_empty() {
        return args(&list(l[0]), l.get(1));
    }
    // They stand one behind the other.
    l.iter().map(|t| (0, *t, lifes)).collect()
}

impl G {
    /// In how many places of `t` a lifetime can stand.
    #[cold]
    pub fn life_slots(&self, t: Ty) -> u32 {
        count(t, &|t| self.opened(t))
    }
    /// The slots of `t` that hold a lifetime that a type in it binds: which slot; which of these types, by their number
    /// from the outside; which of its lifetimes. `at`: the next slot.
    #[cold]
    pub fn bound_slots(&self, t: Ty, at: &mut u32, out: &mut Vec<(u32, u32, u32)>) {
        self.bound_slots_in(t, at, &mut 0, out)
    }
    fn bound_slots_in(&self, t: Ty, at: &mut u32, types: &mut u32, out: &mut Vec<(u32, u32, u32)>) {
        let o = self.opened(t);
        if mods(t) == 0 {
            let (d, e, m) = match self.tys[t] {
                Tk::FnPtr(e, m) => (NONE, e, m),
                Tk::Dyn(d, e, m) => (d, e, m),
                _ => (NONE, Ty::NONE, t::UNMARKED),
            };
            let of = *types;
            *types += (e != Ty::NONE) as u32;
            if m != t::UNMARKED {
                let (tr, lifes) = if d == NONE {
                    (None, 0)
                } else {
                    (self.shape(d).0, self.object_lifes(d))
                };
                let marks = self.mark_of(m);
                // Where each argument begins.
                let (mut from, mut next) = (vec![], *at + o.n - lifes);
                for (i, t, before) in mark_parts(self.tuple_of(e), tr, lifes, &|t| self.tuple_of(t).to_vec()) {
                    if !from.iter().any(|x: &(u32, u32)| x.0 == i) {
                        from.push((i, next));
                        if i == 0 && tr.is_some() {
                            next += before;
                        }
                    }
                    next += self.life_slots(t);
                }
                if from.is_empty() {
                    from.push((0, next));
                }
                for (arg, slot, life) in marks {
                    if let Some(x) = from.iter().find(|x| x.0 == arg) {
                        out.push((x.1 + slot, of, life));
                    }
                }
            }
        }
        *at += o.n;
        for t in o.parts {
            self.bound_slots_in(t, at, types, out);
        }
    }
    pub fn opened(&self, t: Ty) -> Open<'_> {
        let open = |open| Open { n: 0, parts: Parts::NONE, open };
        if t == Ty::NONE || !t.base().is_row() {
            return open(true);
        }
        if mods(t) != 0 {
            let (k, i) = self.deref(t);
            return Open { n: (k <= MUTREF) as u32, parts: Parts::One([i]), open: false };
        }
        let list = |a: List| Parts::Listed(self.list(a));
        match self.tys[t] {
            Tk::Struct(a) | Tk::Enum(a) => Open { n: self.adt_lifes(a), parts: Parts::NONE, open: false },
            Tk::App(a, s) => Open { n: self.adt_lifes(a), parts: list(s), open: false },
            Tk::Tuple(s) => Open { n: 0, parts: list(s), open: false },
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) => {
                Open { n: 0, parts: Parts::One([e]), open: false }
            }
            Tk::Dyn(d, e, _) => Open { n: 1 + self.object_lifes(d), parts: Parts::One([e]), open: false },
            // `impl Trait`: one for all that it captures, and those in its associated types, or one if there are none.
            Tk::Proj(it, a) if self.is_hidden(it) => {
                let parts = match a {
                    t::UNIT if self.opaque(it) => Parts::NONE,
                    _ if self.opaque(it) => Parts::Listed(self.tuple_of(a)),
                    _ => Parts::Made(self.hidden_args(it, a)),
                };
                Open { n: self.hidden_slots(it), parts, open: false }
            }
            // `<T as Tr<'b>>::Item<'a>` holds what its own lifetimes say, whatever it is, and then what those of its
            // trait do. That of an `impl Trait` may hold what this captures.
            Tk::Proj(it, a) => Open {
                n: self.own_life_count(it) + self.trait_life_count(it) + self.captured_in(it, a),
                parts: Parts::NONE,
                open: true,
            },
            Tk::Param(_) => open(true),
            _ => open(false),
        }
    }
    /// Is it an `impl Trait` in a result, also in that of a fn of a trait?
    pub fn is_hidden(&self, it: ATyId) -> bool {
        self.opaque(it) || self.atys[it].name == s::IMPL
    }
    /// How many slots the `impl Trait` numbered `it` has without those of its arguments: what it captures, and what is
    /// in the associated types that it names.
    pub fn hidden_slots(&self, it: ATyId) -> u32 {
        1 + self.item_types(it).map(|x| self.life_slots(x.1)).sum::<u32>().max(1)
    }
    /// What stands for the parameters of the fn with the `impl Trait` numbered `it`, whose arguments are `a`.
    pub fn hidden_args(&self, it: ATyId, a: Ty) -> Vec<Ty> {
        let list = |t: Ty| {
            if t == t::UNIT {
                vec![]
            } else {
                self.tuple_of(t).to_vec()
            }
        };
        if self.opaque(it) {
            return list(a);
        }
        // Those of the trait come first, and then as one tuple those of the fn itself.
        let x = &self.atys[it];
        if x.np == 0 {
            return self.trargs(x.of.peek().expect_trait(), &a).to_vec();
        }
        let l = self.tuple_of(a);
        [self.trargs(x.of.peek().expect_trait(), &l[0]), &list(l[1])].concat()
    }
    /// How many slots the arguments `a` of the trait have, for its associated type `it` that is not known, if `Self`
    /// has some: that of an `impl Trait` may hold what this captures, and `<&'a F as IntoIterator>::IntoIter` holds
    /// `'a`. An impl for a struct says itself what it is.
    pub fn captured_in(&self, it: ATyId, a: Ty) -> u32 {
        if self.is_hidden(it) {
            return 0;
        }
        // One with types of its own has these beside those of the trait.
        let (of, more) = match self.atys[it].np {
            0 => (a, &[][..]),
            _ => (self.tuple_of(a)[0], self.tuple_of(self.tuple_of(a)[1])),
        };
        let of = self.trargs(self.trait_of(it), &of);
        of.iter().chain(more).map(|t| self.life_slots(*t)).sum()
    }
    /// What the `impl Trait` numbered `it` says that associated types are, as `impl Iterator<Item = T>`.
    pub fn item_types(&self, it: ATyId) -> impl Iterator<Item = (ATyId, Ty)> + '_ {
        let x = &self.atys[it];
        self.bounds
            .slice(x.b0, x.nb as usize)
            .iter()
            .filter(|b| !b.tr.is_trait())
            .map(|b| (b.tr.expect_item(), self.tuple_of(b.args)[1]))
    }
    /// How many lifetimes the associated type `it` has as parameters.
    pub fn own_life_count(&self, it: ATyId) -> u32 {
        let lt = self.own_life_list(it);
        if lt == 0 {
            0
        } else {
            self.lifes_of(lt).len() as u32
        }
    }
    /// How many lifetimes the trait of the associated type `it` has as parameters.
    pub fn trait_life_count(&self, it: ATyId) -> u32 {
        if self.is_hidden(it) {
            return 0;
        }
        self.lifes_of(self.traits[self.trait_of(it)].lt).len() as u32
    }
    /// Where the `<` of its list is, or 0: `AType::gt` tells only of one with types in it.
    pub fn own_life_list(&self, it: ATyId) -> u32 {
        let x = &self.atys[it];
        if self.is_hidden(it) || x.tok == 0 {
            0
        } else {
            super::lifetimes::own_list(self, x.tok)
        }
    }
    pub fn adt_lifes(&self, a: AdtId) -> u32 {
        let lt = self.adts[a].lt;
        if lt == 0 {
            0
        } else {
            self.lifes_of(lt).len() as u32
        }
    }
    fn object_lifes(&self, d: u32) -> u32 {
        self.shape(d).0.map_or(0, |tr| self.lifes_of(self.traits[tr].lt).len() as u32)
    }
    /// The mark `m` of a pointer or an object with the content `old`, for `new` where types have come in for
    /// parameters: what is behind them has other places now. `tr`: the trait of the object, `list`: the types in a
    /// tuple.
    fn mark_moved(&self, m: Ty, old: Ty, new: Ty, d: u32, of: Opens, list: &dyn Fn(Ty) -> Vec<Ty>) -> Ty {
        let (tr, lifes) = if d == NONE {
            (None, 0)
        } else {
            (self.shape(d).0, self.object_lifes(d))
        };
        let (old, new) = (mark_parts(&list(old), tr, lifes, list), mark_parts(&list(new), tr, lifes, list));
        let mut l = self.mark_of(m);
        let (mut to, mut at, mut arg) = (vec![], (0, 0), NONE);
        for (x, y) in old.iter().zip(&new) {
            if arg != x.0 {
                (arg, at) = (x.0, (x.2, y.2));
            }
            let mut out = vec![];
            moved(x.1, y.1, of, &mut at, &mut out);
            to.extend(out.into_iter().filter(|x| x.0 != x.1).map(|x| ((arg, x.0), x.1)));
        }
        for m in &mut l {
            if let Some(x) = to.iter().find(|x| x.0 == (m.0, m.1)) {
                m.1 = x.1;
            }
        }
        self.mkmark(&mut l)
    }
    /// `mark_moved` for types that are known. `d`: the shape of an object.
    #[cold]
    #[inline(never)]
    pub fn mark_with(&self, m: Ty, old: Ty, new: Ty, d: u32) -> Ty {
        self.mark_moved(m, old, new, d, &|t| self.opened(t), &|t| self.tuple_of(t).to_vec())
    }
    /// Is the slot of a mark's list bound? For the names of types: the entries of `m`.
    #[cold]
    pub fn mark_of(&self, m: Ty) -> Vec<(u32, u32, u32)> {
        if m == t::UNMARKED {
            return vec![];
        }
        self.tuple_of(m)
            .iter()
            .map(|x| {
                let Some(Tk::Val(_, at, by)) = self.itself(*x) else {
                    unreachable!()
                };
                (at >> 24, at & 0xff_ffff, by)
            })
            .collect()
    }
    pub fn mkmark(&self, l: &mut Vec<(u32, u32, u32)>) -> Ty {
        if l.is_empty() {
            return t::UNMARKED;
        }
        l.sort_unstable();
        let l: Vec<Ty> = l.iter().map(|x| self.intern(Tk::Val(t::U32, x.0 << 24 | x.1, x.2))).collect();
        self.intern_tuple(&l)
    }
    /// Does a pointer to a fn or an object in the type bind lifetimes?
    #[cold]
    pub fn marked(&self, t: Ty) -> bool {
        if mods(t) != 0 {
            return self.marked(self.deref(t).1);
        }
        matches!(self.itself(t), Some(Tk::FnPtr(_, m) | Tk::Dyn(_, _, m)) if m != t::UNMARKED)
            || self.opened(t).parts.iter().any(|t| self.marked(*t))
    }
    /// Are two known types that are not the same equal but for their marks?
    #[cold]
    pub fn but_marks(&self, a: Ty, b: Ty) -> bool {
        if a == b {
            return true;
        }
        if a == Ty::NONE || b == Ty::NONE || (mods(a) != 0) != (mods(b) != 0) {
            return false;
        }
        if mods(a) != 0 {
            let ((j, a), (k, b)) = (self.deref(a), self.deref(b));
            return j == k && self.but_marks(a, b);
        }
        let list = |a: List, b: List| {
            a.len() == b.len() && self.list(a).iter().zip(self.list(b)).all(|(a, b)| self.but_marks(*a, *b))
        };
        match (self.tys[a], self.tys[b]) {
            (Tk::FnPtr(a, _), Tk::FnPtr(b, _)) | (Tk::Slice(a), Tk::Slice(b)) | (Tk::Ptr(a), Tk::Ptr(b)) => {
                self.but_marks(a, b)
            }
            (Tk::Array(a, n), Tk::Array(b, m)) => n == m && self.but_marks(a, b),
            (Tk::Dyn(d, a, _), Tk::Dyn(e, b, _)) => d == e && self.but_marks(a, b),
            (Tk::Proj(d, a), Tk::Proj(e, b)) => d == e && self.but_marks(a, b),
            (Tk::Closure(d, a), Tk::Closure(e, b)) => d == e && self.but_marks(a, b),
            (Tk::FnDef(d, a), Tk::FnDef(e, b)) => d == e && self.but_marks(a, b),
            (Tk::App(d, a), Tk::App(e, b)) => d == e && list(a, b),
            (Tk::Tuple(a), Tk::Tuple(b)) => list(a, b),
            _ => false,
        }
    }
}

