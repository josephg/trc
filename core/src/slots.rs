//! Lifetimes that are bound within a type: by a fn pointer, `for<'a> fn(&'a T)`, or by `dyn for<'a> Tr<'a>`.
//!
//! The numbers of types know nothing of lifetimes, except for these two kinds of types, which have a **mark**. It says which places for a lifetime, *slots*, hold
//! one that is bound here or further out. Without a mark all of them are free, as in `fn(&'static u8)`, and all free ones are alike, as after rustc's erasure.
//! So an alias, `Self` or a type that stands for a parameter needs no care: what comes from there is free.
//!
//! A mark is a list, interned as a tuple, with one entry for each slot that is bound. It has the place, which is the number of the argument (`RET` for the result)
//! and that of the slot in it, and what binds it: how many binders further out, and which of its lifetimes in the order in which they turn up.
//! Marks are made where the text of a type is read. Types that differ only in marks fit each other in `Fx::unify`: whether that is right is for the borrow checker
//! to say. Where a type is looked up (impls, `TypeId`, instances) they are different types.
use super::*;

/// The result, as the number of an argument.
pub const RET: u32 = 255;
/// The lifetime bound of an object, the same.
pub const OWN: u32 = 254;
/// The lifetime is free.
const FREE: u32 = NONE;
/// A type that binds lifetimes and is being read.
#[derive(Default)]
pub struct Binder {
    /// Those of its `for<..>`, and which number each has: `NONE` before it turns up.
    names: Vec<(u32, u32)>, n: u32,
    /// Does `&T` or `'_` in it mean a lifetime that is bound here? In the parameters of a fn pointer or `Fn(..)`: `ARGS`. Or, in its result, the one that is in them: `OUT`.
    elides: u8,
    /// The lifetimes in the parameters, each once: a number, or `FREE` and the name.
    inputs: Vec<(u32, u32)>,
    /// Where the next slot is.
    arg: u32, off: u32,
    marks: Vec<(u32, u32, u32)>,
    /// Was the reader within another such type, and which is the outermost that can be seen from here?
    was: bool, first: usize,
}
const ARGS: u8 = 1;
const OUT: u8 = 2;
/// The state of the reader; `binders` is empty outside of such types.
#[derive(Default)]
pub struct Slots { binders: Vec<Binder>, /** What `&'a dyn Tr` says of the object: which binder, and which of its lifetimes. */ near: Option<(usize, u32)> }

/// Goes over the slots of a type, to say which are bound.
#[derive(Default)]
pub struct Life { marks: Vec<(u32, u32, u32)>, arg: std::cell::Cell<u32>, off: std::cell::Cell<u32> }
impl Life {
    pub fn new(marks: Vec<(u32, u32, u32)>) -> Life { Life { marks, ..Default::default() } }
    pub fn at(&self) -> u32 { self.off.get() }
    pub fn to(&self, at: u32, n: u32) { self.off.set(at + n); }
    pub fn arg(&self, i: u32) { self.arg.set(i); self.off.set(0); }
    /// Is the next slot bound?
    fn is_bound(&self) -> bool { self.marks.iter().any(|m| (m.0, m.1) == (self.arg.get(), self.off.get())) }
    pub fn next(&self) -> bool { let r = self.is_bound(); self.off.set(self.off.get() + 1); r }
}

impl G {
    /// In how many places of `t` a lifetime can stand.
    #[cold]
    pub fn life_slots(&self, t: Ty) -> u32 {
        if t == NONE || t & LOCAL != 0 && mods(t) >> 3 == 0 && t & BASE >= LOCAL { return 0; }
        if mods(t) != 0 { let (k, i) = self.deref(t); return (k <= MUTREF) as u32 + self.life_slots(i); }
        let list = |a: u32, n: u32| self.tylist.slice(a as usize, n as usize).iter().map(|t| self.life_slots(*t)).sum::<u32>();
        match self.tys[t as usize] {
            Tk::Struct(a) | Tk::Enum(a) => self.adt_lifes(a),
            Tk::App(a, s, n) => self.adt_lifes(a) + list(s, n),
            Tk::Tuple(s, n) => list(s, n),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) => self.life_slots(e),
            Tk::Dyn(d, e, _) => { let tr = self.shape(d).0; 1 + self.life_slots(e) + if tr == NONE { 0 } else { self.lifes_of(self.traits[tr as usize].lt).len() as u32 } }
            _ => 0,
        }
    }
    fn adt_lifes(&self, a: u32) -> u32 { let lt = self.adts[a as usize].lt; if lt == 0 { 0 } else { self.lifes_of(lt).len() as u32 } }
    /// Is the slot of a mark's list bound? For the names of types: the entries of `m`.
    #[cold]
    pub fn mark_of(&self, m: Ty) -> Vec<(u32, u32, u32)> {
        if m == 0 { return vec![]; }
        self.tuple_of(m).iter().map(|x| { let Tk::Val(_, at, by) = self.tys[*x as usize] else { unreachable!() }; (at >> 24, at & 0xff_ffff, by) }).collect()
    }
    fn mkmark(&self, l: &mut Vec<(u32, u32, u32)>) -> Ty {
        if l.is_empty() { return 0; }
        l.sort_unstable();
        let l: Vec<Ty> = l.iter().map(|x| self.intern(Tk::Val(t::U32, x.0 << 24 | x.1, x.2))).collect();
        self.intern_tuple(&l)
    }
    /// Are two known types that are not the same equal but for their marks?
    #[cold]
    pub fn but_marks(&self, a: Ty, b: Ty) -> bool {
        if a == b { return true; }
        if a == NONE || b == NONE || (mods(a) != 0) != (mods(b) != 0) { return false; }
        if mods(a) != 0 { let ((j, a), (k, b)) = (self.deref(a), self.deref(b)); return j == k && self.but_marks(a, b); }
        let list = |a: u32, b: u32, n: u32| (0..n).all(|i| self.but_marks(self.tylist[(a + i) as usize], self.tylist[(b + i) as usize]));
        match (self.tys[a as usize], self.tys[b as usize]) {
            (Tk::FnPtr(a, _), Tk::FnPtr(b, _)) | (Tk::Slice(a), Tk::Slice(b)) | (Tk::Ptr(a), Tk::Ptr(b)) => self.but_marks(a, b),
            (Tk::Array(a, n), Tk::Array(b, m)) => n == m && self.but_marks(a, b),
            (Tk::Dyn(d, a, _), Tk::Dyn(e, b, _)) | (Tk::Proj(d, a), Tk::Proj(e, b)) | (Tk::FnDef(d, a), Tk::FnDef(e, b)) | (Tk::Closure(d, a), Tk::Closure(e, b)) => d == e && self.but_marks(a, b),
            (Tk::App(d, a, n), Tk::App(e, b, _)) => d == e && list(a, b, n),
            (Tk::Tuple(a, n), Tk::Tuple(b, m)) => n == m && list(a, b, n),
            _ => false,
        }
    }
}

impl Fx<'_> {
    /// `G::life_slots`, also of what is not known yet.
    fn life_slots(&self, t: Ty) -> u32 {
        let t = self.sh(t);
        if t & LOCAL == 0 || t == NONE { return self.g.life_slots(t); }
        if mods(t) != 0 { let (k, i) = self.der(t); return (k <= MUTREF) as u32 + self.life_slots(i); }
        let list = |s: u32, n: u32| (0..n).map(|i| self.life_slots(self.telem(t, s, i))).sum::<u32>();
        match self.lk(t) {
            Lt::Array(e, _) | Lt::Slice(e) | Lt::FnPtr(e, _) => self.life_slots(e),
            Lt::App(a, s, n) => self.g.adt_lifes(a) + list(s, n),
            Lt::Tuple(s, n) => list(s, n),
            Lt::Dyn(_, e, _) => 1 + self.life_slots(e),
            _ => 0,
        }
    }
    /// A fn pointer or `dyn` begins. `list`: its `for<..>`, if it is known by now.
    #[cold]
    #[inline(never)]
    pub(super) fn binder(&mut self, object: bool) {
        let first = if self.marking { self.slo.binders.last().unwrap().first } else { self.slo.binders.len() };
        let near = self.slo.near.take().filter(|_| self.marking && object);
        self.slo.binders.push(Binder { was: self.marking, first, ..Default::default() });
        if let Some((k, i)) = near { let d = (self.slo.binders.len() - 1 - k) as u32; self.slo.binders.last_mut().unwrap().marks.push((OWN, 0, d << 16 | i)); }
        self.marking = true;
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
        let end = self.g.skip_angles(q);
        let l: Vec<u32> = (q + 1..end).map(|i| self.g.tok(i)).filter(|t| t & 63 == k::LIFE).map(|t| t >> 6).collect();
        self.slo.binders.last_mut().unwrap().names.extend(l.iter().map(|n| (*n, NONE)));
    }
    /// The next argument, or the result, of a fn pointer or `Fn(..)` begins.
    #[cold]
    pub(super) fn slot_arg(&mut self, i: u32) { let b = self.slo.binders.last_mut().unwrap(); (b.arg, b.off) = (i.min(RET - 2), 0); }
    #[cold]
    pub(super) fn slot_args(&mut self) { self.slo.binders.last_mut().unwrap().elides = ARGS; }
    #[cold]
    pub(super) fn slot_out(&mut self) { self.slo.binders.last_mut().unwrap().elides = OUT; let b = self.slo.binders.last_mut().unwrap(); (b.arg, b.off) = (RET, 0); }
    #[cold]
    pub(super) fn slot_done(&mut self) { self.slo.binders.last_mut().unwrap().elides = 0; }
    /// What `name`, or one that is left out (`UNDERSCORE`), means: the binder and which of its lifetimes.
    fn bound_by(&mut self, name: u32) -> Option<(usize, u32)> {
        let l = &mut self.slo.binders;
        let first = l.last().unwrap().first;
        let near = l[first..].iter().rposition(|b| b.elides != 0).map(|i| first + i);
        let r = if name == s::UNDERSCORE {
            let i = near?;
            let b = &mut l[i];
            if b.elides == OUT { return match b.inputs[..] { [(x, _)] if x != FREE => Some((i, x)), _ => None }; }
            b.n += 1;
            Some((i, b.n - 1))
        } else {
            l[first..].iter().rposition(|b| b.names.iter().any(|n| n.0 == name)).map(|i| {
                let i = first + i;
                let b = &mut l[i];
                let at = b.names.iter().rposition(|n| n.0 == name).unwrap();
                if b.names[at].1 == NONE { b.names[at].1 = b.n; b.n += 1; }
                (i, b.names[at].1)
            })
        };
        if let Some(k) = near.filter(|k| l[*k].elides == ARGS) {
            let x = match r { Some((i, x)) if i == k => (x, 0), Some((i, x)) => (FREE, 1 << 31 | (i as u32) << 16 | x), None => (FREE, name) };
            if !l[k].inputs.contains(&x) { l[k].inputs.push(x); }
        }
        r
    }
    /// The next slot has this lifetime.
    #[cold]
    #[inline(never)]
    pub(super) fn slot(&mut self, name: u32) -> Option<(usize, u32)> {
        let r = self.bound_by(name);
        let l = &mut self.slo.binders;
        let d = l.len() - 1;
        let b = &mut l[d];
        if let Some((k, i)) = r { b.marks.push((b.arg, b.off, ((d - k) as u32) << 16 | i)); }
        b.off += 1;
        r
    }
    /// `&` and perhaps a lifetime, of which the cursor is behind.
    #[cold]
    pub(super) fn slot_ref(&mut self, named: bool, object: bool) {
        let r = self.slot(if named { self.g.tok(self.p - 1) >> 6 } else { s::UNDERSCORE });
        self.slo.near = r.filter(|_| object);
    }
    /// `+ 'a` of an object: before the cursor.
    #[cold]
    pub(super) fn slot_bound(&mut self) {
        let r = self.bound_by(self.g.tok(self.p - 1) >> 6);
        let l = &mut self.slo.binders;
        let d = l.len() - 1;
        l[d].marks.retain(|m| m.0 != OWN);
        if let Some((k, i)) = r { l[d].marks.push((OWN, 0, ((d - k) as u32) << 16 | i)); }
    }
    /// Lifetimes that a path leaves out, of a type or trait with the parameters `lt`.
    #[cold]
    pub(super) fn slots_left_out(&mut self, lt: u32) { if lt != 0 { for _ in self.g.lifes_of(lt) { self.slot(s::UNDERSCORE); } } }
    /// Where the type at the cursor begins, for `slot_type`.
    #[cold]
    pub(super) fn slot_here(&mut self) -> (u32, usize) { let b = self.slo.binders.last().unwrap(); (b.off, b.marks.len()) }
    /// The type that began at `at` is `t`. What the text says of its lifetimes counts only if `plain`: not in the arguments of an alias or of an associated type.
    #[cold]
    pub(super) fn slot_type(&mut self, at: (u32, usize), t: Ty, plain: bool) {
        let n = self.life_slots(t);
        let b = self.slo.binders.last_mut().unwrap();
        if !plain { b.marks.truncate(at.1); }
        b.off = at.0 + n;
    }
    /// The mark of a pointer to fn `f`, where the text does not give a type for it: the lifetimes of its signature that its own `<..>` has, or that are left out.
    /// And those of its parameters, or `RET`, whose type is another one within the pointer: `&dyn Tr` is an object that lives as long as a lifetime that is bound there.
    #[cold]
    #[inline(never)]
    pub(super) fn sig_mark(&self, f: u32) -> (Ty, Vec<(u32, Ty)>) {
        let fun = &self.g.fns[f as usize];
        if fun.sig == 0 || fun.derived() || fun.import != 0 || self.g.life_slots(self.g.intern_tuple(self.g.tylist.slice(fun.params as usize, fun.nparams as usize))) == 0 { return (0, vec![]); }
        guard(|| Fx::new(self.g).read_sig(fun)).ok().flatten().unwrap_or((0, vec![]))
    }
    fn read_sig(&mut self, fun: &Func) -> Option<(Ty, Vec<(u32, Ty)>)> {
        let g = self.g;
        (self.p, self.module, self.self_ty) = (fun.sig, fun.module, fun.self_ty);
        let end = self.p + (self.t() >> 6);
        // Those that stand for parameters would have to be made again.
        if (self.p..end).any(|q| g.tok(q) == kw(s::IMPL)) { return None; }
        let tr = fun.of_trait().is_some();
        if fun.igt | fun.gt != 0 || tr { self.generics(fun.igt, fun.gt, tr); }
        if fun.igt | fun.gt | fun.tr != 0 { self.scope_item(fun.tr); (self.kb, self.pl) = ((fun.b0, fun.nb as u32), fun.gt); }
        self.wh = fun.sig;
        self.p += 1;
        self.binder(false);
        if fun.gt != 0 { self.bind_names(fun.gt & !GC); }
        self.slot_args();
        let (mut n, mut own, mut odd) = (0, None, vec![]);
        while self.p < end {
            if self.t() == k::HASH { self.param_attrs(end); continue; }
            self.slot_arg(n);
            let q = self.p;
            if n == 0 && fun.has_self {
                let amp = self.eat(k::AND);
                let named = amp && self.t() & 63 == k::LIFE;
                self.p += named as u32;
                if amp { own = self.slot(if named { g.tok(self.p - 1) >> 6 } else { s::UNDERSCORE }); }
                self.eat(kw(s::MUT));
                if !self.eat(kw(s::SELF)) { return None; }
                if self.eat(k::COLON) { self.ty_unsized(); }
            } else {
                if !g.colon(self.p, end) { return None; }
                self.skip_to(k::COLON);
                self.p += 1;
                if self.t() == k::DOT2 { break; }
                let t = self.ty_unsized();
                if t != g.tylist[(fun.params + n) as usize] { odd.push((n, t)); }
            }
            n += 1;
            if !self.eat(k::COMMA) && self.p != end || self.p == q { return None; }
        }
        self.p = end + 1;
        let known = self.slo.binders.last().unwrap().n;
        if self.t() == k::ARROW && !fun.asyn && !(end..fun.body.max(end)).any(|q| g.tok(q) == kw(s::IMPL)) {
            self.p += 1;
            self.slot_out();
            // In a method it is the one of `&self`.
            if let Some((_, i)) = own { self.slo.binders.last_mut().unwrap().inputs = vec![(i, 0)]; }
            let t = self.ty_unsized();
            if t != fun.ret { odd.push((RET, t)); }
        }
        // A lifetime that is only in the result belongs to the fn, not to the pointer.
        self.slo.binders.last_mut().unwrap().marks.retain(|m| m.2 < known || m.2 >> 16 != 0);
        // Types that differ in more than marks are not the text's doing.
        odd.retain(|(i, t)| g.but_marks(*t, if *i == RET { fun.ret } else { g.tylist[(fun.params + i) as usize] }));
        Some((self.binder_end(), odd))
    }
}
