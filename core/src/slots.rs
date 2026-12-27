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
//! each other in `Fx::unify`: whether that is right is for the borrow checker to say. Where a type is looked up (impls,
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
    /// Of an object: where `Record::l` has its lifetime.
    pub own: usize,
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
    pub projected: Option<(u32, Ty)>,
    /// The list of an associated type that may come next is read with `marking`.
    pub own_args: bool,
    /// Behind the last `+ 'a`.
    bound_at: u32,
    pub binders: Vec<Binder>,
    /// `&'a` stands before the token, where an object may begin, which then lives for `'a`: which binder, and which of
    /// its lifetimes.
    near: Option<(u32, usize, u32)>,
    /// An object may begin at this token, as argument `.2` of the types of `.1`, which is given the lifetimes `.3`.
    pub owner: Option<(u32, Def, u32, Vec<u32>)>,
    /// What lifetimes.rs reads.
    pub rec: Option<Box<Record>>,
    /// The alias that the path before the cursor names.
    pub alias: Option<usize>,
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
/// The types that one is made of. The borrow checker asks for them all the time, so there is an allocation only where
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
fn mark_parts(l: &[Ty], tr: u32, lifes: u32, list: &dyn Fn(Ty) -> Vec<Ty>) -> Vec<(u32, Ty, u32)> {
    let args = |l: &[Ty], r: Option<&Ty>| {
        l.iter()
            .enumerate()
            .map(|(i, t)| (i as u32, *t, 0))
            .chain(r.map(|t| (RET, *t, 0)))
            .collect()
    };
    if tr == NONE {
        let n = marks(l).0;
        return args(&l[..n], l.get(n));
    }
    if matches!(tr, FN | FNMUT | FNONCE) && !l.is_empty() {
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
            let (d, e, m) = match self.tys[t as usize] {
                Tk::FnPtr(e, m) => (NONE, e, m),
                Tk::Dyn(d, e, m) => (d, e, m),
                _ => (NONE, NONE, 0),
            };
            let of = *types;
            *types += (e != NONE) as u32;
            if m != 0 {
                let (tr, lifes) = if d == NONE {
                    (NONE, 0)
                } else {
                    (self.shape(d).0, self.object_lifes(d))
                };
                let marks = self.mark_of(m);
                // Where each argument begins.
                let (mut from, mut next) = (vec![], *at + o.n - lifes);
                for (i, t, before) in mark_parts(self.tuple_of(e), tr, lifes, &|t| self.tuple_of(t).to_vec()) {
                    if !from.iter().any(|x: &(u32, u32)| x.0 == i) {
                        from.push((i, next));
                        if i == 0 && tr != NONE {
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
        if t == NONE || t & BASE >= LOCAL {
            return open(true);
        }
        if mods(t) != 0 {
            let (k, i) = self.deref(t);
            return Open { n: (k <= MUTREF) as u32, parts: Parts::One([i]), open: false };
        }
        let list = |a: u32, n: u32| Parts::Listed(self.tylist.slice(a as usize, n as usize));
        match self.tys[t as usize] {
            Tk::Struct(a) | Tk::Enum(a) => Open { n: self.adt_lifes(a), parts: Parts::NONE, open: false },
            Tk::App(a, s, n) => Open { n: self.adt_lifes(a), parts: list(s, n), open: false },
            Tk::Tuple(s, n) => Open { n: 0, parts: list(s, n), open: false },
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
    pub fn is_hidden(&self, it: u32) -> bool {
        self.opaque(it) || self.atys[it as usize].name == s::IMPL
    }
    /// How many slots the `impl Trait` numbered `it` has without those of its arguments: what it captures, and what is
    /// in the associated types that it names.
    pub fn hidden_slots(&self, it: u32) -> u32 {
        1 + self.item_types(it).map(|x| self.life_slots(x.1)).sum::<u32>().max(1)
    }
    /// What stands for the parameters of the fn with the `impl Trait` numbered `it`, whose arguments are `a`.
    pub fn hidden_args(&self, it: u32, a: Ty) -> Vec<Ty> {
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
        let x = &self.atys[it as usize];
        if x.np == 0 {
            return self.trargs(x.of.expect_trait(), &a).to_vec();
        }
        let l = self.tuple_of(a);
        [self.trargs(x.of.expect_trait(), &l[0]), &list(l[1])].concat()
    }
    /// The fn in whose result the `impl Trait` numbered `it` is.
    pub fn fn_that_hides(&self, it: u32) -> Option<u32> {
        let x = &self.atys[it as usize];
        let t = match x.of.get() {
            Giver::Fn(f) => return Some(f),
            Giver::Alias => return None,
            Giver::Trait(tr) => &self.traits[tr as usize],
        };
        (t.f0..t.f0 + t.nf)
            .filter(|i| self.fns[*i as usize].sig < x.tok)
            .max_by_key(|i| self.fns[*i as usize].sig)
    }
    /// How many slots the arguments `a` of the trait have, for its associated type `it` that is not known, if `Self`
    /// has some: that of an `impl Trait` may hold what this captures, and `<&'a F as IntoIterator>::IntoIter` holds
    /// `'a`. An impl for a struct says itself what it is.
    pub fn captured_in(&self, it: u32, a: Ty) -> u32 {
        // With types of its own `a` has these beside those of the trait.
        if self.atys[it as usize].np != 0 && !self.is_hidden(it) {
            return 0;
        }
        let l = self.trargs(self.trait_of(it), &a);
        let holds = l[0] & BASE < LOCAL
            && match (self.deref(l[0]), self.tys[(l[0] & BASE) as usize]) {
                (_, Tk::Proj(it, a)) if mods(l[0]) == 0 => {
                    self.is_hidden(it) || self.captured_in(it, a) != 0 || self.own_life_count(it) != 0
                }
                ((REF | MUTREF, to), Tk::Param(_)) if mods(l[0]) != 0 => mods(to) == 0,
                // `<T as Tr<&'a u8>>::Item`
                (_, Tk::Param(_)) => mods(l[0]) == 0,
                _ => false,
            };
        if holds {
            l.iter().map(|t| self.life_slots(*t)).sum()
        } else {
            0
        }
    }
    /// What the `impl Trait` numbered `it` says that associated types are, as `impl Iterator<Item = T>`.
    pub fn item_types(&self, it: u32) -> impl Iterator<Item = (u32, Ty)> + '_ {
        let x = &self.atys[it as usize];
        self.bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .filter(|b| b.tr & BIND != 0)
            .map(|b| (b.tr & !BIND, self.tuple_of(b.args)[1]))
    }
    /// How many lifetimes the associated type `it` has as parameters.
    pub fn own_life_count(&self, it: u32) -> u32 {
        let lt = self.own_life_list(it);
        if lt == 0 {
            0
        } else {
            self.lifes_of(lt).len() as u32
        }
    }
    /// How many lifetimes the trait of the associated type `it` has as parameters.
    pub fn trait_life_count(&self, it: u32) -> u32 {
        if self.is_hidden(it) {
            return 0;
        }
        self.lifes_of(self.traits[self.trait_of(it) as usize].lt).len() as u32
    }
    /// Where the `<` of its list is, or 0: `AType::gt` tells only of one with types in it.
    pub fn own_life_list(&self, it: u32) -> u32 {
        let x = &self.atys[it as usize];
        if self.is_hidden(it) || x.tok == 0 {
            0
        } else {
            super::lifetimes::own_list(self, x.tok)
        }
    }
    fn adt_lifes(&self, a: u32) -> u32 {
        let lt = self.adts[a as usize].lt;
        if lt == 0 {
            0
        } else {
            self.lifes_of(lt).len() as u32
        }
    }
    fn object_lifes(&self, d: u32) -> u32 {
        let tr = self.shape(d).0;
        if tr == NONE {
            0
        } else {
            self.lifes_of(self.traits[tr as usize].lt).len() as u32
        }
    }
    /// The mark `m` of a pointer or an object with the content `old`, for `new` where types have come in for
    /// parameters: what is behind them has other places now. `tr`: the trait of the object, `list`: the types in a
    /// tuple.
    fn mark_moved(&self, m: Ty, old: Ty, new: Ty, d: u32, of: Opens, list: &dyn Fn(Ty) -> Vec<Ty>) -> Ty {
        let (tr, lifes) = if d == NONE {
            (NONE, 0)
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
        if m == 0 {
            return vec![];
        }
        self.tuple_of(m)
            .iter()
            .map(|x| {
                let Tk::Val(_, at, by) = self.tys[*x as usize] else {
                    unreachable!()
                };
                (at >> 24, at & 0xff_ffff, by)
            })
            .collect()
    }
    pub(super) fn mkmark(&self, l: &mut Vec<(u32, u32, u32)>) -> Ty {
        if l.is_empty() {
            return 0;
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
        matches!(self.tys[t as usize], Tk::FnPtr(_, m) | Tk::Dyn(_, _, m) if m != 0)
            || self.opened(t).parts.iter().any(|t| self.marked(*t))
    }
    /// Are two known types that are not the same equal but for their marks?
    #[cold]
    pub fn but_marks(&self, a: Ty, b: Ty) -> bool {
        if a == b {
            return true;
        }
        if a == NONE || b == NONE || (mods(a) != 0) != (mods(b) != 0) {
            return false;
        }
        if mods(a) != 0 {
            let ((j, a), (k, b)) = (self.deref(a), self.deref(b));
            return j == k && self.but_marks(a, b);
        }
        let list = |a: u32, b: u32, n: u32| {
            (0..n).all(|i| self.but_marks(self.tylist[(a + i) as usize], self.tylist[(b + i) as usize]))
        };
        match (self.tys[a as usize], self.tys[b as usize]) {
            (Tk::FnPtr(a, _), Tk::FnPtr(b, _)) | (Tk::Slice(a), Tk::Slice(b)) | (Tk::Ptr(a), Tk::Ptr(b)) => {
                self.but_marks(a, b)
            }
            (Tk::Array(a, n), Tk::Array(b, m)) => n == m && self.but_marks(a, b),
            (Tk::Dyn(d, a, _), Tk::Dyn(e, b, _))
            | (Tk::Proj(d, a), Tk::Proj(e, b))
            | (Tk::FnDef(d, a), Tk::FnDef(e, b))
            | (Tk::Closure(d, a), Tk::Closure(e, b)) => d == e && self.but_marks(a, b),
            (Tk::App(d, a, n), Tk::App(e, b, _)) => d == e && list(a, b, n),
            (Tk::Tuple(a, n), Tk::Tuple(b, m)) => n == m && list(a, b, n),
            _ => false,
        }
    }
}

impl<'g> Fx<'g> {
    /// `G::life_slots`, also of what is not known yet.
    pub(super) fn life_slots(&self, t: Ty) -> u32 {
        let t = self.sh(t);
        if t & LOCAL == 0 || t == NONE {
            return self.tl_slots(t);
        }
        count(t, &|t| self.opened(t))
    }
    pub(super) fn opened(&self, t: Ty) -> Open<'g> {
        let t = self.sh(t);
        if t & LOCAL == 0 || t == NONE {
            return self.g.opened(t);
        }
        if mods(t) != 0 {
            let (k, i) = self.der(t);
            return Open { n: (k <= MUTREF) as u32, parts: Parts::One([i]), open: false };
        }
        let list = |s: u32, n: u32| Parts::Made((0..n).map(|i| self.telem(t, s, i)).collect());
        match self.lk(t) {
            Lt::Array(e, _) | Lt::Slice(e) | Lt::FnPtr(e, _) => Open { n: 0, parts: Parts::One([e]), open: false },
            Lt::App(a, s, n) => Open { n: self.g.adt_lifes(a), parts: list(s, n), open: false },
            Lt::Tuple(s, n) => Open { n: 0, parts: list(s, n), open: false },
            Lt::Dyn(d, e, _) => Open { n: 1 + self.g.object_lifes(d), parts: Parts::One([e]), open: false },
            _ => Open { n: 0, parts: Parts::NONE, open: true },
        }
    }
    /// See `G::mark_with`.
    #[cold]
    #[inline(never)]
    pub(super) fn mark_with(&self, m: Ty, old: Ty, new: Ty, d: u32) -> Ty {
        self.g.mark_moved(m, old, new, d, &|t| self.opened(t), &|t| self.elems(t))
    }
    /// The fn pointer or object `t` was made of one with the mark `m` and the content `of`, where types came in for
    /// parameters. Some of them may not be known yet: then its mark is made again when they are.
    #[cold]
    #[inline(never)]
    pub(super) fn marks_later(&mut self, t: Ty, m: Ty, of: Ty) -> Ty {
        if t & LOCAL != 0 {
            self.moving.push((t, m, of));
        }
        t
    }
    /// The mark of `t`, which had `m` when it was made and has the content `e` now. `d`: the shape of an object.
    #[inline]
    pub(super) fn mark_now(&self, t: Ty, e: Ty, m: Ty, d: u32) -> Ty {
        if m == 0 {
            0
        } else {
            self.mark_again(t, e, m, d)
        }
    }
    #[cold]
    #[inline(never)]
    fn mark_again(&self, t: Ty, e: Ty, m: Ty, d: u32) -> Ty {
        let made = self.moving.binary_search_by_key(&t, |x| x.0);
        made.map_or(m, |i| self.mark_with(self.moving[i].1, self.moving[i].2, e, d))
    }
    /// May the marks of two fn pointers become the same? Each with its content. What is not known yet counts for no
    /// slot, so what stands behind that has a later place in the other one: `fn((_, &u8))` and `fn((&'a u8, &u8))`.
    #[cold]
    #[inline(never)]
    pub(super) fn marks_agree(&self, (a, x, m): (Ty, Ty, Ty), (b, y, n): (Ty, Ty, Ty)) -> bool {
        let (m, n) = (self.mark_now(a, x, m, NONE), self.mark_now(b, y, n, NONE));
        if m == n {
            return true;
        }
        let moved = |l: &[(u32, u32, u32)], r: &[(u32, u32, u32)]| {
            l.len() == r.len() && l.iter().zip(r).all(|(a, b)| (a.0, a.2) == (b.0, b.2) && a.1 <= b.1)
        };
        let (l, r) = (self.g.mark_of(m), self.g.mark_of(n));
        x & LOCAL != 0 && moved(&l, &r) || y & LOCAL != 0 && moved(&r, &l)
    }
    /// A fn pointer or, at the cursor, a `dyn` begins.
    #[cold]
    #[inline(never)]
    pub(super) fn binder(&mut self, object: bool) {
        let first = if self.marking {
            self.slo.binders.last().unwrap().first
        } else {
            self.slo.binders.len()
        };
        // Only for an object is the cursor somewhere in a type.
        let start = if object {
            self.p - (self.g.tok(self.p - 1) == kw(s::DYN)) as u32
        } else {
            0
        };
        let near = self.slo.near.take().filter(|n| self.marking && object && n.0 == start);
        // The lifetime of an object comes before all else in it.
        self.slo
            .binders
            .push(Binder { was: self.marking, first, base: object as u32, ..Default::default() });
        self.marking = true;
        if object && self.slo.rec.is_some() {
            self.record_own(near.map(|(_, k, i)| (k, i)), start);
        }
        if let Some((_, k, i)) = near {
            self.mark_own(Some((k, i)));
            self.slo.binders.last_mut().unwrap().near = true;
        }
    }
    /// The object that is being read lives as long as this lifetime.
    fn mark_own(&mut self, by: Option<(usize, u32)>) {
        self.mark_object(self.slo.binders.len() - 1, by)
    }
    /// The same for one that begins at the cursor of binder `d - 1`.
    fn mark_object(&mut self, d: usize, by: Option<(usize, u32)>) {
        let first = self.slo.binders[d.min(self.slo.binders.len() - 1)].first;
        for k in first..d {
            let at = self.slot_in(k, d);
            self.slo.binders[k].marks.retain(|m| (m.0, m.1) != at);
            if let Some((_, i)) = by.filter(|b| b.0 == k) {
                self.slo.binders[k].marks.push((at.0, at.1, i));
            }
        }
    }
    /// The next slot of type `d` that is being read, or for `d` the first of all in the next type, as one of type `k`
    /// around it.
    fn slot_in(&self, k: usize, d: usize) -> (u32, u32) {
        let l = &self.slo.binders;
        (l[k].arg, l[k].off + l[k + 1..d].iter().map(|b| b.base + b.off).sum::<u32>())
    }
    /// It ends: its mark.
    #[cold]
    #[inline(never)]
    pub(super) fn binder_end(&mut self) -> Ty {
        let mut b = self.slo.binders.pop().unwrap();
        self.marking = b.was;
        self.g.mkmark(&mut b.marks)
    }
    /// The names in the `for<..>` before the cursor, whose `<` is at `q`.
    #[cold]
    pub(super) fn bind_names(&mut self, q: u32) {
        // In the order in which they are declared: in `<'a: 'd, 'o, 'd>` the bound does not count.
        let l = super::lifetimes::own_lifes(self.g, q);
        // The trait or impl around may have declared them.
        let names = &mut self.slo.binders.last_mut().unwrap().names;
        for n in l {
            if !names.iter().any(|x| x.0 == n) {
                names.push((n, NONE));
            }
        }
    }
    /// The next argument, or the result, of a fn pointer or `Fn(..)` begins.
    #[cold]
    pub(super) fn slot_arg(&mut self, i: u32) {
        self.slo.binders.last_mut().unwrap().to_arg(i.min(RET - 1));
    }
    #[cold]
    pub(super) fn slot_args(&mut self) {
        self.slo.binders.last_mut().unwrap().elides = ARGS;
    }
    #[cold]
    pub(super) fn slot_out(&mut self) {
        let b = self.slo.binders.last_mut().unwrap();
        b.elides = OUT;
        b.to_arg(RET);
    }
    #[cold]
    pub(super) fn slot_done(&mut self) {
        self.slo.binders.last_mut().unwrap().elides = 0;
    }
    /// What `name`, or one that is left out (`UNDERSCORE`), means: the binder and which of its lifetimes.
    pub(super) fn bound_by(&mut self, name: u32) -> Option<(usize, u32)> {
        let l = &mut self.slo.binders;
        let first = l.last().unwrap().first;
        let near = l[first..].iter().rposition(|b| b.elides != 0).map(|i| first + i);
        let r = if name == s::UNDERSCORE {
            let i = near?;
            let b = &mut l[i];
            if b.elides == OUT {
                return match b.inputs[..] {
                    [Input::Own(x)] => Some((i, x)),
                    [Input::Around { binder, number }] => Some((binder, number)),
                    _ => None,
                };
            }
            b.n += 1;
            Some((i, b.n - 1))
        } else {
            l[first..].iter().rposition(|b| b.names.iter().any(|n| n.0 == name)).map(|i| {
                let i = first + i;
                let b = &mut l[i];
                let at = b.names.iter().rposition(|n| n.0 == name).unwrap();
                if b.names[at].1 == NONE {
                    b.names[at].1 = b.n;
                    b.n += 1;
                }
                (i, b.names[at].1)
            })
        };
        // One that a `for<..>` within the parameter binds is none that a result may have.
        if let Some(k) = near.filter(|k| l[*k].elides == ARGS && r.is_none_or(|r| r.0 <= *k)) {
            let x = Input::new(r, name, k);
            if !l[k].inputs.contains(&x) {
                l[k].inputs.push(x);
            }
        }
        r
    }
    /// The next slot has this lifetime.
    #[cold]
    #[inline(never)]
    pub(super) fn slot(&mut self, name: u32) -> Option<(usize, u32)> {
        let r = self.bound_by(name);
        let d = self.slo.binders.len() - 1;
        if self.slo.rec.is_some() {
            // `fn f(x: &'static u8) -> &u8`
            let near = || self.slo.binders.iter().rev().find(|b| b.elides != 0);
            let forever = r.is_none()
                && name == s::UNDERSCORE
                && near().is_some_and(|b| b.elides == OUT && b.inputs[..] == [Input::Static]);
            self.record(r, if forever { s::STATIC } else { name });
        }
        if let Some((k, i)) = r {
            let at = self.slot_in(k, d + 1);
            self.slo.binders[k].marks.push((at.0, at.1, i));
        }
        self.slo.binders[d].off += 1;
        r
    }
    /// `&` and perhaps a lifetime, of which the cursor is behind.
    #[cold]
    pub(super) fn slot_ref(&mut self, named: bool) {
        let r = self.slot(if named {
            self.g.tok(self.p - 1).payload()
        } else {
            s::UNDERSCORE
        });
        let mut q = self.p + (self.t() == kw(s::MUT)) as u32;
        while self.g.tok(q).kind() == k::LP {
            q += 1;
        }
        self.slo.near = r.map(|(k, i)| (q, k, i));
    }
    /// `+ 'a` of an object: before the cursor.
    #[cold]
    pub(super) fn slot_bound(&mut self) {
        let name = self.g.tok(self.p - 1).payload();
        let r = self.bound_by(name);
        if self.slo.rec.is_some() {
            self.record_bound(r, name);
        }
        self.slo.bound_at = self.p;
        self.mark_own(r);
        self.slo.binders.last_mut().unwrap().near = false;
    }
    /// The object that ends at the cursor is of trait `tr`. What this asks of all its types comes before what is around
    /// the object: a `&'a dyn Any` is to one that lives for ever.
    #[cold]
    pub(super) fn object_lives(&mut self, tr: u32) {
        if !self.slo.binders.last().unwrap().near {
            return;
        }
        if self.g.traits[tr as usize].state == 0 {
            crate::decls::trait_bounds(self.g, tr as usize);
        }
        if self.trait_lives(tr, 0) != 0 {
            self.mark_own(None);
        }
    }
    /// Lifetimes that a path leaves out, of a type or trait with the parameters `lt`.
    #[cold]
    pub(super) fn slots_left_out(&mut self, lt: u32) {
        if lt != 0 {
            for _ in self.g.lifes_of(lt) {
                self.slot(s::UNDERSCORE);
            }
        }
    }
    /// The associated type that `t` is, if it has lifetimes of its own and is not known here.
    pub(super) fn gat(&self, t: Ty) -> Option<u32> {
        if t >= LOCAL || mods(t) != 0 {
            return None;
        }
        let Tk::Proj(it, _) = self.g.tys[t as usize] else {
            return None;
        };
        (self.g.own_life_count(it) != 0).then_some(it)
    }
    /// Where the type at the cursor begins, for `slot_type`.
    #[cold]
    pub(super) fn slot_here(&mut self) -> (u32, Vec<usize>) {
        if self.slo.rec.is_some() {
            self.record_here();
        }
        (self.slo.binders.last().unwrap().off, self.slo.binders.iter().map(|b| b.marks.len()).collect())
    }
    /// The type that began at `at` is `t`. What the text says of its lifetimes counts only if `plain`: not in the
    /// arguments of an alias or of an associated type.
    #[cold]
    pub(super) fn slot_type(&mut self, at: (u32, Vec<usize>), t: Ty, plain: bool) {
        let n = self.life_slots(t);
        let own = if n != 0 && !plain { self.gat(t) } else { None };
        if let Some(it) = own {
            // Behind its own there may be what it captures, which the text does not say.
            if self.slo.binders.last().unwrap().off < at.0 + n.min(self.g.own_life_count(it)) {
                self.slots_left_out(self.g.own_life_list(it));
            }
        }
        let whole = own.is_some() && self.slo.binders.last().unwrap().off == at.0 + n;
        let alias = self.slo.alias.filter(|_| !plain && !whole);
        if self.slo.rec.is_some() {
            self.record_type(t, n, plain);
        }
        self.slo.alias = None;
        if !plain && !whole {
            let marks = alias.and_then(|a| self.marks_by_alias(a, n, &at)).unwrap_or_default();
            for (b, n) in self.slo.binders.iter_mut().zip(at.1) {
                b.marks.truncate(n);
            }
            for (k, m) in marks {
                self.slo.binders[k].marks.push(m);
            }
        }
        self.slo.binders.last_mut().unwrap().off = at.0;
        // What the trait asks of all its types comes before what is around the object: in `Fn(&dyn Any)` it lives for
        // ever.
        if let Some(tr) = self.object_of(t) {
            if self.slo.bound_at != self.p && self.trait_lives(tr, 0) != 0 {
                self.mark_object(self.slo.binders.len(), None);
            }
        }
        self.slo.binders.last_mut().unwrap().off = at.0 + n;
    }
    /// The marks that the type of alias `a` has, which has `n` slots and whose arguments began at `at`: those of the
    /// arguments are where these stand in it. With the binder of each.
    fn marks_by_alias(&mut self, a: usize, n: u32, at: &(u32, Vec<usize>)) -> Option<Vec<(usize, (u32, u32, u32))>> {
        let d = self.slo.binders.len();
        if n == 0 || self.slo.binders.iter().zip(&at.1).all(|(b, n)| b.marks.len() <= *n) {
            return None;
        }
        let g = self.g;
        // Where the slots of the lifetimes and the types that it is given begin.
        let names = super::lifetimes::own_lifes(g, g.aliases[a].lt);
        let mut from = vec![names.len() as u32];
        for t in &self.slo.alias_types {
            from.push(from.last().unwrap() + self.life_slots(*t));
        }
        if self.slo.binders[d - 1].off != at.0 + from.last()? {
            return None;
        }
        let known = self.known_alias(a)?;
        let text = self.with_defaults(a, self.slo.alias_types.len() as u32, &known.0);
        let mut of = vec![];
        for x in &text.l {
            match super::lifetimes::slot(*x) {
                Slot::Region(x) => {
                    let name = known.1.iter().find(|y| y.1 != NONE && y.1 + 1 == x);
                    of.push(name.and_then(|y| names.iter().position(|z| *z == y.0)).map(|i| i as u32));
                }
                Slot::Param(i) => of.extend((*from.get(i as usize)?..*from.get(i as usize + 1)?).map(Some)),
                // `T::Of<'a>`: its own lifetimes stand behind it.
                Slot::Proj(_) => {}
            }
        }
        if of.len() as u32 != n {
            return None;
        }
        self.slo.binders[d - 1].off = at.0;
        let mut l = vec![];
        for (k, (b, old)) in self.slo.binders.iter().zip(&at.1).enumerate() {
            let (arg, start) = self.slot_in(k, d);
            for (to, i) in of.iter().enumerate().filter_map(|(to, i)| Some((to as u32, (*i)?))) {
                let same = b.marks[*old..].iter().filter(|m| (m.0, m.1) == (arg, start + i));
                l.extend(same.map(|m| (k, (arg, start + to, m.2))));
            }
        }
        Some(l)
    }
    /// The mark of a pointer to fn `f`, where the text does not give a type for it: the lifetimes of its signature that
    /// its own `<..>` has, or that are left out.
    #[cold]
    #[inline(never)]
    pub(super) fn sig_mark(&self, f: u32) -> Ty {
        let fun = &self.g.fns[f as usize];
        if fun.sig == 0
            || fun.derived()
            || fun.import != 0
            || self.g.life_slots(
                self.g
                    .intern_tuple(self.g.tylist.slice(fun.params as usize, fun.nparams as usize)),
            ) == 0
        {
            return 0;
        }
        guard(|| Fx::new(self.g).read_sig(fun)).ok().flatten().unwrap_or(0)
    }
    fn read_sig(&mut self, fun: &Func) -> Option<Ty> {
        let g = self.g;
        (self.p, self.module, self.self_ty) = (fun.sig, fun.module, fun.self_ty);
        let end = self.p + self.t().payload();
        // Those that stand for parameters would have to be made again.
        if (self.p..end).any(|q| g.tok(q) == kw(s::IMPL)) {
            return None;
        }
        let tr = fun.of_trait().is_some();
        if fun.igt | fun.gt != 0 || tr {
            self.generics(fun.igt, fun.gt, tr);
        }
        if fun.igt | fun.gt != 0 || !fun.home.is_own() {
            self.scope_item(fun.home);
            (self.kb, self.pl) = ((fun.b0, fun.nb as u32), fun.gt);
        }
        self.wh = fun.sig;
        self.p += 1;
        self.binder(false);
        let list = match fun.gt & !GC {
            0 => super::lifetimes::own_list(g, fun.sig),
            q => q,
        };
        if list != 0 {
            self.bind_names(list);
            // One that a bound names belongs to the fn, not to the pointer.
            let late = self.late_names(list, g.find_where(end + 1));
            self.slo.binders.last_mut().unwrap().names.retain(|n| late.contains(&n.0));
        }
        self.slot_args();
        let (mut n, mut own) = (0, None);
        while self.p < end {
            if self.t() == k::HASH {
                self.param_attrs(end);
                continue;
            }
            self.slot_arg(n);
            let q = self.p;
            if n == 0 && fun.has_self {
                let amp = self.eat(k::AND);
                let named = amp && self.t().kind() == k::LIFE;
                self.p += named as u32;
                if amp {
                    let name = if named {
                        g.tok(self.p - 1).payload()
                    } else {
                        s::UNDERSCORE
                    };
                    let r = self.slot(name);
                    own = Some(Input::new(r, name, self.slo.binders.len() - 1));
                }
                self.eat(kw(s::MUT));
                if !self.eat(kw(s::SELF)) {
                    return None;
                }
                if self.eat(k::COLON) {
                    self.ty_unsized();
                }
            } else {
                if !g.colon(self.p, end) {
                    return None;
                }
                self.skip_to(k::COLON);
                self.p += 1;
                if self.t() == k::DOT2 {
                    break;
                }
                self.ty_unsized();
            }
            n += 1;
            if !self.eat(k::COMMA) && self.p != end || self.p == q {
                return None;
            }
        }
        self.p = end + 1;
        let known = self.slo.binders.last().unwrap().n;
        if self.t() == k::ARROW && !fun.asyn && !(end..fun.body.max(end)).any(|q| g.tok(q) == kw(s::IMPL)) {
            self.p += 1;
            self.slot_out();
            // In a method it is the one of `&self`.
            if let Some(x) = own {
                self.slo.binders.last_mut().unwrap().inputs = vec![x];
            }
            self.ty_unsized();
        }
        // A lifetime that is only in the result belongs to the fn, not to the pointer.
        self.slo.binders.last_mut().unwrap().marks.retain(|m| m.2 < known);
        Some(self.binder_end())
    }
}
