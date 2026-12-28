//! Types that become others unseen: coercions, dereferences on the way, and which method a name means.
//! Like all of `Solver`, it says what is to be done; the code is written elsewhere.

use crate::code::Coercion;
use crate::solve::{Solver, Tri};
use crate::token::Symbol;
use crate::types::{Ty, TyKind, Tys, D};
use crate::world::{Container, FnId, Member, Question, Receiver, ScopeId, TraitId};
use traits::solve::Fit;
use traits::term::K;
use traits::world::head;

/// What is done to a value: so many dereferences, then a borrow, then a coercion.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Adj {
    pub never: bool,
    pub derefs: u32,
    pub auto: Option<bool>,
    pub last: Option<Coercion>,
    /// The borrow gives a raw pointer.
    pub raw: bool,
}

impl Adj {
    /// It changes nothing that a later change of the type could not take back.
    pub fn is_plain(&self) -> bool {
        self.last.is_none() && self.derefs <= 1
    }
}

pub enum NoMethod {
    None,
    Open,
    OpenInt,
    Two,
}

#[derive(Clone, Copy, Debug)]
pub struct Method {
    pub id: FnId,
    pub derefs: u32,
    pub auto: Option<bool>,
    pub unsize: bool,
    pub of: Source,
    /// its receiver has just the type that is wanted, once dereferenced and borrowed
    pub exact: bool,
}

/// Where a method comes from, and with it what its first type arguments are.
#[derive(Clone, Copy, Debug)]
pub enum Source {
    Impl,
    /// Of a trait in scope.
    Trait,
    /// Of a trait that a bound or `dyn` names, with these arguments.
    Known(Tys),
}

pub struct Candidate {
    id: FnId,
    of: Source,
    inherent: bool,
}

/// The types that a receiver becomes by dereferences, and an array at the end by becoming a slice.
struct Way {
    steps: Vec<Step>,
    ended: bool,
}
#[derive(Clone, Copy)]
pub struct Step {
    ty: Ty,
    derefs: u32,
    unsize: bool,
}

impl Solver<'_> {
    /// `*` of a value of this type; `true` if that is a call of `Deref::deref`.
    pub fn deref(&mut self, ty: Ty) -> Option<(Ty, bool)> {
        let ty = self.ty.shallow(ty);
        match self.ty.raw(ty) {
            TyKind::Ref { to, .. } | TyKind::Ptr { to, .. } => Some((to, false)),
            TyKind::Adt(adt, tys) if adt == self.world.lang.box_ => Some((self.ty.item(tys, 0), false)),
            TyKind::Adt(..) | TyKind::Param(_) | TyKind::Assoc(..) | TyKind::Opaque(..) => {
                let of = self.world.lang.deref;
                if let TyKind::Adt(adt, _) = self.ty.raw(ty) {
                    self.ask(Question::Impls(of));
                    // Most types have no impl at all, and none is for every type.
                    if !self.world.index.by.contains_key(&(D(of.0), K::Adt(D(adt.0)))) {
                        return None;
                    }
                } else if self.bounds_on(ty).iter().all(|b| b.0 != of) {
                    return None;
                }
                if self.has(ty, of) == Tri::No {
                    return None;
                }
                let target = self.trait_assoc(of, 0);
                let args = self.ty.make_list(&[ty]);
                Some((self.norm(target, args), true))
            }
            _ => None,
        }
    }

    /// Makes a value of type `from` one of type `to`, if Rust does that unseen.
    pub fn coerce(&mut self, from: Ty, to: Ty) -> Option<Adj> {
        let (a, b) = (self.ty.shallow(from), self.ty.shallow(to));
        // A reference is borrowed anew also if nothing changes: of `&mut`, only so it can be used again.
        let behind = matches!(self.ty.raw(a), TyKind::Ref { .. })
            || matches!(self.ty.raw(a), TyKind::Adt(adt, _) if adt == self.world.lang.box_);
        if a == b && !behind {
            return Some(Adj::default());
        }
        let (ka, kb) = (self.ty.raw(a), self.ty.raw(b));
        if ka == TyKind::Never {
            self.ty.mark_never(b);
            return Some(Adj { never: true, ..Adj::default() });
        }
        if ka == TyKind::Error || kb == TyKind::Error {
            return Some(Adj::default());
        }
        if self.ty.is_open(a) {
            return self.ty.try_unify(a, b).then(Adj::default);
        }
        if !self.ty.is_open(b) {
            if let Some(adj) = self.unsize(ka, kb) {
                return Some(adj);
            }
            if let TyKind::Ref { mutable, to } = kb {
                return self.reborrow(a, ka, b, mutable, to);
            }
            if let TyKind::Ptr { mutable, to } = kb {
                return self.to_pointer(a, ka, b, mutable, to);
            }
            if let TyKind::FnPtr(sig) = kb {
                match ka {
                    TyKind::FnDef(id, tys) => {
                        let all = self.sig_of(id, tys);
                        return self.fits_sig(&all, sig, Coercion::FnPointer);
                    }
                    TyKind::Closure(d, _)
                        if let Some(c) = self.closure(d)
                            && !c.mentions =>
                    {
                        let (params, ret) = (c.params, c.ret);
                        let TyKind::Tuple(params) = self.ty.kind(params) else {
                            return None;
                        };
                        let mut all = self.ty.list(params).to_vec();
                        all.push(ret);
                        return self.fits_sig(&all, sig, Coercion::ClosurePointer);
                    }
                    TyKind::FnPtr(own) if self.ty.a.ts.k(a) != self.ty.a.ts.k(b) => {
                        let all = self.ty.list(own).to_vec();
                        return self.fits_sig(&all, sig, Coercion::UnsafePointer);
                    }
                    _ => {}
                }
            }
        }
        self.ty.try_unify(a, b).then(Adj::default)
    }

    /// Parameters, then the result.
    pub fn sig_of(&mut self, id: FnId, args: Tys) -> Vec<Ty> {
        let func = self.func(id);
        let mut all: Vec<Ty> = func.params.iter().map(|param| self.inst(*param, args)).collect();
        all.push(self.inst(func.ret, args));
        all
    }
    /// To a raw pointer: from a reference by a borrow of what it leads to, from `*mut` as it is.
    fn to_pointer(&mut self, a: Ty, ka: TyKind, b: Ty, mutable: bool, to: Ty) -> Option<Adj> {
        match ka {
            TyKind::Ref { mutable: from, to: inner } if from || !mutable => self
                .ty
                .try_unify(inner, to)
                .then_some(Adj { derefs: 1, auto: Some(mutable), raw: true, ..Adj::default() }),
            TyKind::Ptr { mutable: true, to: inner } if !mutable => self
                .ty
                .try_unify(inner, to)
                .then_some(Adj { last: Some(Coercion::ConstPointer), ..Adj::default() }),
            _ => self.ty.try_unify(a, b).then(Adj::default),
        }
    }

    fn fits_sig(&mut self, all: &[Ty], sig: Tys, last: Coercion) -> Option<Adj> {
        let trial = self.trial();
        // Lifetimes that the pointer's own `for` binds equal any.
        let erased = vec![self.ty.plain.erased; 64];
        let sig: Vec<Ty> = self
            .ty
            .list(sig)
            .to_vec()
            .into_iter()
            .map(|ty| self.ty.a.ts.open(ty, &erased))
            .collect();
        if sig.len() != all.len()
            || !sig.iter().zip(all).all(|(a, b)| {
                let b = self.ty.a.ts.open(*b, &erased);
                self.ty.unify(*a, b)
            })
        {
            self.undo(trial);
            return None;
        }
        self.keep(trial);
        Some(Adj { last: Some(last), ..Adj::default() })
    }

    /// `&[T; n]` to `&[T]`, `&T` to `&dyn Trait`, the same for `&mut`, raw pointers, `Box` and whatever else has
    /// `CoerceUnsized`.
    fn unsize(&mut self, a: TyKind, b: TyKind) -> Option<Adj> {
        let last = Some(Coercion::Unsize);
        match (a, b) {
            (TyKind::Ref { mutable: from, to: x }, TyKind::Ref { mutable: to, to: y }) => ((from || !to)
                && self.unsizes(x, y))
            .then_some(Adj { derefs: 1, auto: Some(to), last, never: false, raw: false }),
            (TyKind::Ref { mutable: from, to: x }, TyKind::Ptr { mutable: to, to: y }) => ((from || !to)
                && self.unsizes(x, y))
            .then_some(Adj { derefs: 1, auto: Some(to), last, never: false, raw: true }),
            (TyKind::Ptr { mutable: from, to: x }, TyKind::Ptr { mutable: to, to: y }) => {
                ((from || !to) && self.unsizes(x, y)).then_some(Adj { last, ..Adj::default() })
            }
            (TyKind::Adt(p, x), TyKind::Adt(q, y)) if p == q && x.len > 0 && self.unsizes_some(x, y) => {
                if p == self.world.lang.box_ {
                    return self
                        .unsizes(self.ty.item(x, 0), self.ty.item(y, 0))
                        .then_some(Adj { last, ..Adj::default() });
                }
                // `Rc`, `Pin` and the like say so by an impl.
                let of = self.world.lang.coerce_unsized;
                if !self.world.index.by.contains_key(&(D(of.0), K::Adt(D(p.0)))) {
                    return None;
                }
                let (from, to) = (self.ty.make(a), self.ty.make(b));
                let args = self.ty.make_list(&[from, to]);
                (self.holds(of, args) != Tri::No).then_some(Adj { last, ..Adj::default() })
            }
            _ => None,
        }
    }
    /// Quick: is there an argument that is a slice or `dyn` in the second, and no such thing in the first? For
    /// `Pin<Box<..>>` one level in.
    fn unsizes_some(&self, x: Tys, y: Tys) -> bool {
        self.ty
            .list(x)
            .iter()
            .zip(self.ty.list(y))
            .any(|(x, y)| match (self.ty.kind(*x), self.ty.kind(*y)) {
                (_, TyKind::Slice(_) | TyKind::Dyn(..)) => true,
                (TyKind::Adt(p, x), TyKind::Adt(q, y)) => p == q && self.unsizes_some(x, y),
                (TyKind::Ref { to: x, .. }, TyKind::Ref { to: y, .. }) => {
                    matches!((self.ty.kind(x), self.ty.kind(y)), (_, TyKind::Slice(_) | TyKind::Dyn(..)))
                }
                _ => false,
            })
    }
    fn unsizes(&mut self, x: Ty, y: Ty) -> bool {
        let (x, y) = (self.ty.shallow(x), self.ty.shallow(y));
        match (self.ty.raw(x), self.ty.raw(y)) {
            (TyKind::Array(x, _), TyKind::Slice(y)) => self.ty.try_unify(x, y),
            (TyKind::Str | TyKind::Slice(_) | TyKind::Error | TyKind::Var(_), TyKind::Dyn(..)) => false,
            // rustc says so also of `dyn T` to itself.
            (TyKind::Dyn(p, _), TyKind::Dyn(q, _)) if p == q => self.ty.try_unify(x, y) || self.fewer_auto(x, y),
            (_, TyKind::Dyn(..)) => {
                for i in 1..self.ty.a.ts.kids(y).len() {
                    let part = self.ty.a.ts.kid(y, i);
                    let mut kids = vec![x];
                    kids.extend_from_slice(self.ty.a.ts.kids(part));
                    let goal = match self.ty.a.ts.k(part) {
                        K::DynTrait(d, n) => {
                            let goal = self.ty.mk(K::Trait(d), &kids);
                            if n > 0 {
                                self.ty.mk(K::For(n), &[goal])
                            } else {
                                goal
                            }
                        }
                        K::DynAuto(d) => self.ty.mk(K::Trait(d), &kids),
                        K::DynProj(d, n) => {
                            let value = kids.pop().expect("its value comes last");
                            let alias = self.ty.mk(K::Proj(d), &kids);
                            let goal = self.ty.mk(K::Eq, &[alias, value]);
                            if n > 0 {
                                self.ty.mk(K::For(n), &[goal])
                            } else {
                                goal
                            }
                        }
                        _ => continue,
                    };
                    self.s.fresh.push(goal);
                }
                true
            }
            _ => false,
        }
    }
    /// `dyn T + Send` to `dyn T`.
    fn fewer_auto(&mut self, x: Ty, y: Ty) -> bool {
        let without = |this: &Self, t: Ty| {
            this.ty.a.ts.kids(t)[1..]
                .iter()
                .copied()
                .filter(|p| !matches!(this.ty.a.ts.k(*p), K::DynAuto(_)))
                .collect::<Vec<_>>()
        };
        let (a, b) = (without(self, x), without(self, y));
        a.len() == b.len()
            && self
                .ty
                .a
                .ts
                .kids(y)
                .iter()
                .all(|p| !matches!(self.ty.a.ts.k(*p), K::DynAuto(_)) || self.ty.a.ts.kids(x).contains(p))
            && a.iter().zip(&b).all(|(a, b)| self.ty.try_unify(*a, *b))
    }

    /// `&T` to `&U` by dereferences.
    fn reborrow(&mut self, a: Ty, ka: TyKind, b: Ty, mutable: bool, to: Ty) -> Option<Adj> {
        let TyKind::Ref { mutable: from, to: mut inner } = ka else {
            return self.ty.try_unify(a, b).then(Adj::default);
        };
        if mutable && !from {
            return None;
        }
        let mut derefs = 1;
        loop {
            if self.ty.try_unify(inner, to) {
                return Some(Adj { derefs, auto: Some(mutable), ..Adj::default() });
            }
            let first = self.s.fresh.len();
            // Only references and smart pointers are followed.
            let next = if matches!(self.ty.kind(inner), TyKind::Ptr { .. }) {
                None
            } else {
                self.deref(inner)
            };
            let Some((next, _)) = next else {
                self.s.fresh.truncate(first);
                return None;
            };
            inner = next;
            derefs += 1;
            if derefs > 32 {
                return None;
            }
        }
    }

    // Methods.

    fn fn_named(&mut self, of: TraitId, name: Symbol) -> Option<FnId> {
        self.trait_(of).fns.iter().find(|f| f.0 == name).map(|f| f.1)
    }

    /// What `recv.name(..)` means, in rustc's order: by value, `&`, `&mut`, for each dereference of `recv`.
    ///  rustc first follows all dereferences and gathers what each type on the way has of that name. But a method of a
    /// type further on, which takes that type itself or a reference to it, fits no earlier step than the reference to
    /// it. So the way is gone only as far as needed; unless some method of that name takes `self: Rc<Self>` or the
    /// like, or the end of the way may be an open type, which is an error wherever the method is found.
    pub fn method(&mut self, recv: Ty, name: Symbol, scope: ScopeId) -> Result<Method, NoMethod> {
        self.s.methods += 1;
        let recv = self.ty.shallow(recv);
        let mut way = Way { steps: std::mem::take(&mut self.s.steps), ended: false };
        way.steps.clear();
        way.steps.push(Step { ty: recv, derefs: 0, unsize: false });
        let mut candidates = std::mem::take(&mut self.s.candidates);
        candidates.clear();
        let found = self.method_on(&mut way, name, scope, &mut candidates);
        (self.s.steps, self.s.candidates) = (way.steps, candidates);
        found
    }
    fn method_on(
        &mut self,
        way: &mut Way,
        name: Symbol,
        scope: ScopeId,
        candidates: &mut Vec<Candidate>,
    ) -> Result<Method, NoMethod> {
        if self.ty.is_open(way.steps[0].ty) {
            return Err(NoMethod::Open);
        }
        if self.ty.has_open(way.steps[0].ty) || self.world.odd_methods.contains(&name) {
            while self.step_on(way)? {}
        }
        self.ask(Question::TraitsWith(scope, name));
        for &of in self.world.traits_with(scope, name) {
            if let Some(id) = self.fn_named(of, name) {
                self.candidate(id, Source::Trait, false, candidates)
            }
        }
        // Of how many steps the own methods are among the candidates.
        let mut gathered = 0;
        let mut at = 0;
        while at < way.steps.len() || self.step_on(way)? {
            let Step { ty, derefs, unsize } = way.steps[at];
            let reference = if let TyKind::Ref { mutable, .. } = self.ty.raw(ty) {
                Some(mutable)
            } else {
                None
            };
            let last = if way.ended {
                way.steps.len()
            } else {
                at + 1 + usize::from(reference.is_some())
            };
            while gathered < last && (gathered < way.steps.len() || self.step_on(way)?) {
                self.inherent(way.steps[gathered].ty, name, candidates);
                gathered += 1;
            }
            if !unsize && let Some(found) = self.pick(ty, None, candidates)? {
                // By value, a reference is borrowed anew.
                return Ok(Method {
                    derefs: derefs + u32::from(reference.is_some()),
                    auto: reference,
                    unsize,
                    ..found
                });
            }
            for mutable in [false, true] {
                if let Some(found) = self.pick(ty, Some(mutable), candidates)? {
                    return Ok(Method { derefs, auto: Some(mutable), unsize, ..found });
                }
            }
            at += 1;
        }
        if candidates.is_empty() {
            return Err(NoMethod::None);
        }
        Err(if matches!(self.ty.open_var(way.steps.last().expect("one at least").ty), Some((_, true))) {
            NoMethod::OpenInt
        } else {
            NoMethod::None
        })
    }
    /// Goes one step further; `false` if the way has ended.
    fn step_on(&mut self, way: &mut Way) -> Result<bool, NoMethod> {
        if way.ended {
            return Ok(false);
        }
        let Step { ty, derefs, .. } = *way.steps.last().expect("one at least");
        let next = if derefs == 32 || matches!(self.ty.raw(ty), TyKind::Ptr { .. }) {
            None
        } else {
            self.deref(ty)
        };
        let next = match next {
            Some((next, _)) => Step { ty: self.ty.shallow(next), derefs: derefs + 1, unsize: false },
            None => {
                way.ended = true;
                let TyKind::Array(of, _) = self.ty.raw(ty) else {
                    return Ok(false);
                };
                Step { ty: self.ty.make(TyKind::Slice(of)), derefs, unsize: true }
            }
        };
        if self.ty.is_open(next.ty) {
            return Err(NoMethod::Open);
        }
        way.steps.push(next);
        Ok(true)
    }
    fn candidate(&mut self, id: FnId, of: Source, inherent: bool, out: &mut Vec<Candidate>) {
        if self.func(id).receiver != Receiver::None {
            out.push(Candidate { id, of, inherent })
        }
    }

    fn inherent(&mut self, ty: Ty, name: Symbol, out: &mut Vec<Candidate>) {
        if let Some(head) = head(&self.ty.a.ts, ty) {
            self.ask(Question::Inherent(head, name));
            for &member in self.world.inherent(head, name) {
                if let Member::Fn(id) = member {
                    self.candidate(id, Source::Impl, true, out)
                }
            }
        }
        match self.ty.raw(ty) {
            TyKind::Dyn(Some(_), _) => {
                for (id, args) in self.dyn_members(ty, name) {
                    self.candidate(id, Source::Known(args), true, out)
                }
            }
            TyKind::Param(_) | TyKind::Assoc(..) | TyKind::Opaque(..) => {
                for (of, goal) in self.bounds_on(ty) {
                    let Some(id) = self.fn_named(of, name) else { continue };
                    let args = self.ty.kids(goal);
                    if !out
                        .iter()
                        .any(|c| c.id == id && matches!(c.of, Source::Known(known) if known == args))
                    {
                        self.candidate(id, Source::Known(args), true, out)
                    }
                }
            }
            _ => {}
        }
    }

    /// Functions of this name in the traits of a `dyn` type, and in those above them.
    pub fn dyn_members(&mut self, ty: Ty, name: Symbol) -> Vec<(FnId, Tys)> {
        let mut out = Vec::new();
        for i in 1..self.ty.a.ts.kids(ty).len() {
            let part = self.ty.a.ts.kid(ty, i);
            let K::DynTrait(d, n) = self.ty.a.ts.k(part) else {
                continue;
            };
            let mut kids = vec![ty];
            kids.extend_from_slice(self.ty.a.ts.kids(part));
            let erased = vec![self.ty.plain.erased; n as usize];
            let kids: Vec<Ty> = kids.into_iter().map(|t| self.ty.a.ts.open(t, &erased)).collect();
            let own = self.ty.make_list(&kids);
            for (sup, pattern) in &self.trait_(TraitId(d.0)).supers {
                let Some(id) = self.fn_named(*sup, name) else { continue };
                let goal = self.plain_inst(*pattern, own);
                let goal = self.normal(goal);
                out.push((id, self.ty.kids(goal)));
            }
        }
        out
    }

    /// The candidate that takes a receiver of exactly this type, or of a reference to it.
    fn pick(&mut self, ty: Ty, auto: Option<bool>, candidates: &[Candidate]) -> Result<Option<Method>, NoMethod> {
        for inherent in [true, false] {
            let mut found: Option<Method> = None;
            for c in candidates.iter().filter(|c| c.inherent == inherent) {
                if found.is_some_and(|f| f.id == c.id) {
                    continue;
                }
                let Some((of, exact)) = self.takes(c, ty, auto) else {
                    continue;
                };
                if found.is_some() {
                    return Err(NoMethod::Two);
                }
                found = Some(Method { id: c.id, derefs: 0, auto: None, unsize: false, of, exact });
            }
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// Whether a method takes this receiver: with what is known then of its type arguments, and whether the type of its
    /// receiver is just this one.
    fn takes(&mut self, c: &Candidate, ty: Ty, auto: Option<bool>) -> Option<(Source, bool)> {
        // What `Self` would be, if that can be read off the receiver.
        let own = match (self.world.func(c.id).receiver, auto) {
            (Receiver::Value, None) => Some(ty),
            (Receiver::Value, Some(mutable)) => match c.of {
                Source::Impl => return None, // no type has methods of its own for references to it
                _ => Some(self.ty.make_ref(mutable, ty)),
            },
            (Receiver::Ref { mutable }, None) => match self.ty.raw(ty) {
                TyKind::Ref { mutable: is, to } if is == mutable => Some(self.ty.shallow(to)),
                _ => return None,
            },
            (Receiver::Ref { mutable }, Some(is)) => {
                if is == mutable {
                    Some(ty)
                } else {
                    return None;
                }
            }
            (Receiver::None | Receiver::Other, _) => None,
        };
        if let Some(own) = own
            && let Some(said) = self.takes_self(c, own)
        {
            return said.map(|of| (of, true));
        }
        let recv = match auto {
            Some(mutable) => self.ty.make_ref(mutable, ty),
            None => ty,
        };
        self.takes_by_trial(c, recv).then_some((c.of, false))
    }
    /// The same if `Self` would be this type. `None`: that must be tried out.
    fn takes_self(&mut self, c: &Candidate, own: Ty) -> Option<Option<Source>> {
        match (self.world.func(c.id).container, c.of) {
            (Container::Impl(id), _) => {
                let of = &self.world.inherents[&D(id.0)];
                let args = match self.ty.a.fit_type(of.self_ty, &of.generics.kinds, own) {
                    Fit::Args(args) => args,
                    Fit::No => return Some(None),
                    Fit::Unify => return None,
                };
                let args = self.ty.make_list(&args);
                if of.needs.is_empty() {
                    return Some(Some(Source::Known(args)));
                }
                let trial = self.trial();
                let first = self.s.fresh.len();
                self.need(&of.needs, args);
                let is = self.eval(first) != Tri::No;
                self.undo(trial);
                Some(is.then_some(Source::Known(args)))
            }
            (Container::Trait(of), Source::Trait) => {
                let known = self.ty.make_list(&[own]);
                let kinds = &self.world.trait_(of).generics.kinds;
                let is = if kinds[1..].iter().all(|kind| *kind == b'r') {
                    let args = self.ty.vars_after(known, kinds);
                    self.holds(of, args)
                } else {
                    let trial = self.trial();
                    let args = self.ty.vars_after(known, kinds);
                    let is = self.holds(of, args);
                    self.undo(trial);
                    is
                };
                Some((is != Tri::No).then_some(Source::Known(known)))
            }
            (Container::Trait(_), Source::Known(args)) => {
                (self.ty.shallow(self.ty.item(args, 0)) == own).then_some(Some(c.of))
            }
            _ => None,
        }
    }
    fn takes_by_trial(&mut self, c: &Candidate, recv: Ty) -> bool {
        let func = self.func(c.id);
        let param = func.params[0];
        if !self.ty.fits(param, recv) {
            return false;
        }
        let trial = self.trial();
        let first = self.s.fresh.len();
        let args = self.method_args(c.id, c.of);
        let wanted = self.inst(param, args);
        let is = self.ty.unify(wanted, recv)
            && match (func.container, c.of) {
                (Container::Impl(id), _) => {
                    let needs = &self.world.inherents[&D(id.0)].needs;
                    self.need(needs, args);
                    self.eval(first) != Tri::No
                }
                (Container::Trait(of), Source::Trait) => {
                    let count = self.world.trait_(of).generics.kinds.len();
                    let own = self.ty.list(args)[..count].to_vec();
                    let own = self.ty.make_list(&own);
                    let goal = self.goal(of, own);
                    self.s.fresh.push(goal);
                    self.eval(first) != Tri::No
                }
                _ => true,
            };
        self.undo(trial);
        is
    }

    /// Type arguments for a method: what is known of them, and variables.
    pub fn method_args(&mut self, id: FnId, of: Source) -> Tys {
        let kinds = &self.func(id).generics.kinds;
        match of {
            Source::Known(known) if known.len as usize == kinds.len() => known,
            Source::Known(known) => self.ty.vars_after(known, kinds),
            _ => self.ty.vars_for(kinds),
        }
    }
}
