//! Types that become others unseen: coercions, dereferences on the way, and which method a name means.
//! Like all of `Solver`, it says what is to be done; the code is written elsewhere.

use crate::code::Coercion;
use crate::door::{Door, Scopes};
use crate::items::{Container, FnId, Head, Member, ParamKind, Receiver, TraitId};
use crate::solve::{Solver, Tri};
use crate::token::Symbol;
use crate::types::{Ty, TyKind, Tys};
use derust_traits::solve::Fit;
use derust_traits::term::{Flags, FnHeader, Kind as TermKind, Primitive};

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

/// rustc looks for a method, or for an item of a type, in two rounds: first only among what the crate may use, and if
/// nothing there fits, among the unstable items as well. So a new method of core changes no program. rustc also asks
/// whether the place of the name may use the feature, as in a macro with `allow_internal_unstable`. The door can't tell
/// that yet.
#[derive(Clone, Copy)]
pub enum Round {
    First {
        /// Something unstable would have fitted.
        passed: bool,
    },
    Second,
}
impl Round {
    pub const START: Round = Round::First { passed: false };
    /// Goes on to the second round, if there is any use in it.
    pub fn next(&mut self) -> bool {
        let again = matches!(self, Round::First { passed: true });
        *self = Round::Second;
        again
    }
}

/// The types that a receiver becomes by dereferences, and an array at the end by becoming a slice.
struct Way {
    steps: Vec<Step>,
    ended: bool,
    edition: u32,
}
#[derive(Clone, Copy)]
pub struct Step {
    ty: Ty,
    derefs: u32,
    unsize: bool,
}

impl<W: Door> Solver<'_, W> {
    /// `*` of a value of this type; `true` if that is a call of `Deref::deref`.
    pub fn deref(&mut self, ty: Ty) -> Option<(Ty, bool)> {
        let ty = self.ty.shallow(ty);
        match self.ty.raw(ty) {
            TyKind::Ref { to, .. } | TyKind::Ptr { to, .. } => Some((to, false)),
            TyKind::Adt(adt, tys) if Some(adt) == self.lang.box_ => Some((self.ty.item(tys, 0), false)),
            TyKind::Adt(..) | TyKind::Param(_) | TyKind::Assoc(..) | TyKind::Opaque(..) | TyKind::Dyn(..) => {
                let of = self.lang.deref;
                if let TyKind::Adt(adt, _) = self.ty.raw(ty) {
                    // Most types have no impl at all, and none is for every type.
                    if !self.door.has_impls(of, adt) {
                        return None;
                    }
                } else if !matches!(self.ty.raw(ty), TyKind::Dyn(..)) && self.bounds_on(ty).iter().all(|b| b.0 != of) {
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
        let ka = self.ty.raw(a);
        if a == b {
            // A reference is borrowed anew also if nothing changes: of `&mut`, only so it can be used again.
            let quick = match ka {
                TyKind::Ref { mutable, to } => {
                    let same = Adj { derefs: 1, auto: Some(mutable), ..Adj::default() };
                    (!self.may_unsize_to_itself(to)).then_some(same)
                }
                TyKind::Adt(adt, _) if Some(adt) == self.lang.box_ => None,
                _ => Some(Adj::default()),
            };
            if let Some(quick) = quick {
                debug_assert!(!matches!(ka, TyKind::Ref { .. }) || self.coerce_to_other(a, ka, b) == Some(quick));
                return Some(quick);
            }
        }
        self.coerce_to_other(a, ka, b)
    }
    /// rustc takes `dyn T` to itself, and a struct that ends in such, for a loss of size.
    fn may_unsize_to_itself(&self, ty: Ty) -> bool {
        match self.ty.kind(ty) {
            TyKind::Dyn(..) => true,
            TyKind::Adt(_, args) => args.len > 0,
            _ => false,
        }
    }
    /// The full rules.
    fn coerce_to_other(&mut self, a: Ty, ka: TyKind, b: Ty) -> Option<Adj> {
        let kb = self.ty.raw(b);
        if ka == TyKind::Never {
            self.ty.mark_never(b);
            return Some(Adj { never: true, ..Adj::default() });
        }
        if ka == TyKind::Error || kb == TyKind::Error {
            return Some(Adj::default());
        }
        if self.ty.is_open(a) {
            return self.relate(a, b).then(Adj::default);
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
                        let mut own = self.header_of_fn(id);
                        let func = self.func(id);
                        if func.has_features
                            && !func.is_unsafe
                            && let (Some(own), Some(body)) = (&mut own, self.body)
                        {
                            own.safe = !self.door.lacks_features_of(body, id)
                        }
                        if !self.is_header_for(own, b) {
                            return None;
                        }
                        let all = self.sig_of(id, tys);
                        return self.fits_sig(&all, sig, Coercion::FnPointer);
                    }
                    TyKind::Closure(d, _)
                        if let Some(c) = self.closure(d)
                            && !c.mentions =>
                    {
                        if !self.is_header_for(Some(self.ty.plain.rust_fn), b) {
                            return None;
                        }
                        let (params, ret) = (c.params, c.ret);
                        let TyKind::Tuple(params) = self.ty.kind(params) else {
                            return None;
                        };
                        let mut all = self.ty.list(params).to_vec();
                        all.push(ret);
                        return self.fits_sig(&all, sig, Coercion::ClosurePointer);
                    }
                    TyKind::FnPtr(own) if self.becomes_unsafe(a, b) => {
                        let all = self.ty.list(own).to_vec();
                        return self.fits_sig(&all, sig, Coercion::UnsafePointer);
                    }
                    _ => {}
                }
            }
        }
        self.relate(a, b).then(Adj::default)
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
                .points_to_subtype(mutable, inner, to)
                .then_some(Adj { derefs: 1, auto: Some(mutable), raw: true, ..Adj::default() }),
            TyKind::Ptr { mutable: true, to: inner } if !mutable => self
                .points_to_subtype(mutable, inner, to)
                .then_some(Adj { last: Some(Coercion::ConstPointer), ..Adj::default() }),
            _ => self.relate(a, b).then(Adj::default),
        }
    }

    fn header_of_fn(&mut self, id: FnId) -> Option<FnHeader> {
        match self.door.global().kind(self.door.signature(id)?.signature.erased) {
            TermKind::FnPointer(header, _) => Some(header),
            _ => None,
        }
    }
    /// Can a fn of this kind be behind a pointer of type `to`? A safe one can be taken for an unsafe one.
    fn is_header_for(&self, of: Option<FnHeader>, to: Ty) -> bool {
        match (of, self.ty.a.terms.kind(to)) {
            (Some(of), TermKind::FnPointer(to, _)) => {
                (of.abi, of.variadic) == (to.abi, to.variadic) && (of.safe || !to.safe)
            }
            _ => true,
        }
    }
    fn becomes_unsafe(&self, a: Ty, b: Ty) -> bool {
        let is_safe = |ty| matches!(self.ty.a.terms.kind(ty), TermKind::FnPointer(FnHeader { safe: true, .. }, _));
        is_safe(a) && !is_safe(b)
    }
    /// Whether a reference or pointer to the one type is a subtype of one to the other. What may be changed through it
    /// has to be the very type.
    fn points_to_subtype(&mut self, mutable: bool, inner: Ty, to: Ty) -> bool {
        if mutable {
            self.ty.try_unify(inner, to)
        } else {
            self.relate(inner, to)
        }
    }
    /// Two types of fn pointers of which one still names `<T as A<'a>>::B` with a lifetime of its own `for`, though
    /// that may be told by now.
    pub fn are_same_pointers(&mut self, a: Ty, b: Ty) -> bool {
        let (a, b) = (self.ty.resolve(a), self.ty.resolve(b));
        let (TyKind::FnPtr(x), TyKind::FnPtr(y)) = (self.ty.kind(a), self.ty.kind(b)) else {
            return false;
        };
        let all = self.ty.list(x).to_vec();
        self.fits_sig(&all, y, Coercion::FnPointer).is_some()
    }
    fn fits_sig(&mut self, all: &[Ty], sig: Tys, last: Coercion) -> Option<Adj> {
        // Lifetimes that the pointer's own `for` binds equal any.
        let erased = vec![self.ty.plain.erased; 64];
        let sig: Vec<Ty> = self
            .ty
            .list(sig)
            .to_vec()
            .into_iter()
            .map(|ty| {
                let open = self.ty.a.terms.open(ty, &erased);
                self.normal(open)
            })
            .collect();
        self.trying_to(|sol| {
            let fits = sig.len() == all.len()
                && sig.iter().zip(all).all(|(a, b)| {
                    let b = sol.ty.a.terms.open(*b, &erased);
                    let b = sol.normal(b);
                    sol.ty.unify(*a, b)
                });
            fits.then_some(Adj { last: Some(last), ..Adj::default() })
        })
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
                if Some(p) == self.lang.box_ {
                    // Both have the same allocator.
                    let is = self.unsizes(self.ty.item(x, 0), self.ty.item(y, 0))
                        && self.ty.unify(self.ty.item(x, 1), self.ty.item(y, 1));
                    return is.then_some(Adj { last, ..Adj::default() });
                }
                // `Rc`, `Pin` and the like say so by an impl.
                let of = self.lang.coerce_unsized;
                if !self.door.has_impls(of, p) {
                    return None;
                }
                let (from, to) = (self.ty.make(a), self.ty.make(b));
                let args = self.ty.make_list(&[from, to]);
                let goal = self.goal(of, args);
                if self.may(goal) == Tri::No {
                    return None;
                }
                // Its impl may tell more of the types: the allocator of an `Arc<_, _>`.
                self.s.fresh.push(goal);
                Some(Adj { last, ..Adj::default() })
            }
            _ => None,
        }
    }
    /// Quick: is the last field of a struct an item of its parameters, as `S::Buffer`? Then their own types tell nothing.
    fn ends_in_item(&mut self, adt: derust_traits::ids::AdtId, x: Tys, y: Tys) -> bool {
        let adt = self.adt(adt);
        let last = adt.variants.first().filter(|_| !adt.is_enum).and_then(|variant| variant.fields.last());
        if !last.is_some_and(|field| self.ty.a.terms.has(field.ty.erased, Flags::ASSOC)) {
            return false;
        }
        // An open argument is taken for the very one.
        (0..x.len.min(y.len)).any(|n| {
            let (x, y) = (self.ty.shallow(self.ty.item(x, n)), self.ty.shallow(self.ty.item(y, n)));
            x != y && !self.ty.is_open(x) && !self.ty.is_open(y)
        })
    }
    /// Quick: is there an argument that is a slice or `dyn` in the second, and no such thing in the first? For
    /// `Pin<Box<..>>` one level in.
    fn unsizes_some(&mut self, x: Tys, y: Tys) -> bool {
        (0..x.len.min(y.len)).any(|n| {
            let (x, y) = (&self.ty.item(x, n), &self.ty.item(y, n));
            match (self.ty.kind(*x), self.ty.kind(*y)) {
                // rustc does not guess what an open type may become one of: it is taken for the very type. Only what
                // has a size can't be an object.
                (TyKind::Var(_), TyKind::Slice(_)) if self.ty.is_open(*x) => false,
                (TyKind::Var(_), TyKind::Dyn(..)) if self.ty.is_open(*x) => self.must_have_size(*x),
                (_, TyKind::Slice(_) | TyKind::Dyn(..)) => true,
                (TyKind::Param(p), TyKind::Param(q)) => p != q,
                (TyKind::Adt(p, x), TyKind::Adt(q, y)) => {
                    p == q && (self.unsizes_some(x, y) || self.ends_in_item(p, x, y))
                }
                (TyKind::Ref { to: x, .. }, TyKind::Ref { to: y, .. }) => {
                    matches!((self.ty.kind(x), self.ty.kind(y)), (_, TyKind::Slice(_) | TyKind::Dyn(..)))
                }
                _ => false,
            }
        })
    }
    fn unsizes(&mut self, x: Ty, y: Ty) -> bool {
        let (x, y) = (self.ty.shallow(x), self.ty.shallow(y));
        match (self.ty.raw(x), self.ty.raw(y)) {
            (TyKind::Array(x, _), TyKind::Slice(y)) => self.ty.try_unify(x, y),
            (TyKind::Str | TyKind::Slice(_) | TyKind::Error, TyKind::Dyn(..)) => false,
            // Of a number that is not told yet, whichever it is becomes one.
            (TyKind::Var(_), TyKind::Dyn(..)) if self.ty.is_open(x) && !self.must_have_size(x) => false,
            // rustc says so also of `dyn T` to itself.
            (TyKind::Dyn(p, _), TyKind::Dyn(q, _)) if p == q => self.ty.try_unify(x, y) || self.fewer_auto(x, y),
            // A struct whose last field does that. The solver knows it.
            (TyKind::Adt(p, a), TyKind::Adt(q, b)) if p == q && (self.unsizes_some(a, b) || self.ends_in_item(p, a, b)) => {
                let args = self.ty.make_list(&[x, y]);
                let of = self.lang.unsize;
                let goal = self.goal(of, args);
                let is = self.may(goal) != Tri::No;
                if is {
                    self.s.fresh.push(goal)
                }
                is
            }
            (_, TyKind::Dyn(..)) => {
                for i in 1..self.ty.a.terms.children(y).len() {
                    let part = self.ty.a.terms.child(y, i);
                    let mut kids = vec![x];
                    kids.extend_from_slice(self.ty.a.terms.children(part));
                    let goal = match self.ty.a.terms.kind(part) {
                        TermKind::DynTrait(d, n) => {
                            let goal = self.ty.mk(TermKind::Trait(d), &kids);
                            if n > 0 {
                                self.ty.mk(TermKind::ForAll(n), &[goal])
                            } else {
                                goal
                            }
                        }
                        TermKind::DynAuto(d) => self.ty.mk(TermKind::Trait(d), &kids),
                        TermKind::DynAssoc(d, n) => {
                            let value = kids.pop().expect("its value comes last");
                            let alias = self.ty.mk(TermKind::Assoc(d), &kids);
                            let goal = self.ty.mk(TermKind::Equal, &[alias, value]);
                            if n > 0 {
                                self.ty.mk(TermKind::ForAll(n), &[goal])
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
            // Only a bound can say so.
            (TyKind::Param(_), TyKind::Param(_) | TyKind::Slice(_)) if x != y => {
                let args = self.ty.make_list(&[x, y]);
                self.holds(self.lang.unsize, args) == Tri::Yes
            }
            _ => false,
        }
    }
    /// `dyn T + Send` to `dyn T`, or to `dyn T + Sync` if that stands above `T`.
    fn fewer_auto(&mut self, x: Ty, y: Ty) -> bool {
        let without = |this: &Self, t: Ty| {
            this.ty.a.terms.children(t)[1..]
                .iter()
                .copied()
                .filter(|p| !matches!(this.ty.a.terms.kind(*p), TermKind::DynAuto(_)))
                .collect::<Vec<_>>()
        };
        let (a, b) = (without(self, x), without(self, y));
        let mut autos: Vec<TraitId> = Vec::new();
        for part in self.ty.a.terms.children(x)[1..].to_vec() {
            match self.ty.a.terms.kind(part) {
                TermKind::DynAuto(id) => autos.push(id),
                TermKind::DynTrait(id, _) => autos.extend(self.door.trait_(id).supers.iter().map(|(above, _)| *above)),
                _ => {}
            }
        }
        a.len() == b.len()
            && self
                .ty
                .a
                .terms
                .children(y)
                .iter()
                .all(|part| match self.ty.a.terms.kind(*part) {
                    TermKind::DynAuto(id) => autos.contains(&id),
                    _ => true,
                })
            && a.iter().zip(&b).all(|(a, b)| self.ty.try_unify(*a, *b))
    }

    /// `&T` to `&U` by dereferences.
    fn reborrow(&mut self, a: Ty, ka: TyKind, b: Ty, mutable: bool, to: Ty) -> Option<Adj> {
        let TyKind::Ref { mutable: from, to: mut inner } = ka else {
            return self.relate(a, b).then(Adj::default);
        };
        if mutable && !from {
            return None;
        }
        let mut derefs = 1;
        loop {
            if self.points_to_subtype(mutable, inner, to) {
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

    /// Whether this round leaves out an item that fits.
    pub fn passes_over(&mut self, item: Member, round: &mut Round) -> bool {
        let Round::First { passed } = round else { return false };
        let passes = self.door.feature_lacking(item).is_some();
        *passed |= passes;
        passes
    }
    /// An item was found by its name, at this place in the text.
    pub fn takes_item(&mut self, item: Member, at: u32) {
        if let Some(feature) = self.door.feature_lacking(item) {
            self.s.unstable.push((feature, at))
        }
    }

    fn fn_named(&mut self, of: TraitId, name: Symbol) -> Option<FnId> {
        self.trait_(of).fns.iter().find(|f| f.0 == name).map(|f| f.1)
    }

    /// What `recv.name(..)` means, in rustc's order: by value, `&`, `&mut`, for each dereference of `recv`.
    ///  rustc first follows all dereferences and gathers what each type on the way has of that name. But a method of a
    /// type further on, which takes that type itself or a reference to it, fits no earlier step than the reference to
    /// it. So the way is gone only as far as needed; unless some method of that name takes `self: Rc<Self>` or the
    /// like, or the end of the way may be an open type, which is an error wherever the method is found.
    /// `edition`: that in which the name is written.
    pub fn method(&mut self, recv: Ty, name: Symbol, scope: Scopes, edition: u32) -> Result<Method, NoMethod> {
        self.s.methods += 1;
        let recv = self.ty.shallow(recv);
        let mut way = Way { steps: std::mem::take(&mut self.s.steps), ended: false, edition };
        way.steps.clear();
        way.steps.push(Step { ty: recv, derefs: 0, unsize: false });
        let mut candidates = std::mem::take(&mut self.s.candidates);
        let mut round = Round::START;
        let mut found = self.method_on(&mut way, name, scope, &mut candidates, &mut round);
        if matches!(found, Err(NoMethod::None | NoMethod::OpenInt)) && round.next() {
            found = self.method_on(&mut way, name, scope, &mut candidates, &mut round)
        }
        (self.s.steps, self.s.candidates) = (way.steps, candidates);
        found
    }
    fn method_on(
        &mut self,
        way: &mut Way,
        name: Symbol,
        scope: Scopes,
        candidates: &mut Vec<Candidate>,
        round: &mut Round,
    ) -> Result<Method, NoMethod> {
        candidates.clear();
        if self.ty.is_open(way.steps[0].ty) {
            return Err(NoMethod::Open);
        }
        // `p as *const _`: what it leads to might have such a method. rustc: `reached_raw_pointer`.
        if let TyKind::Ptr { to, .. } = self.ty.kind(way.steps[0].ty)
            && way.edition >= 2018
            && self.ty.is_open(to)
        {
            return Err(NoMethod::Open);
        }
        if self.ty.has_open(way.steps[0].ty) || self.door.has_odd_method(name) {
            while self.step_on(way)? {}
        }
        let around = self.door.traits_with(scope.around, name);
        for &of in around {
            if let Some(id) = self.fn_named(of, name) {
                self.candidate(id, Source::Trait, false, candidates)
            }
        }
        if let Some(scope) = scope.of_macro {
            for of in self.door.traits_with(scope, name).iter().filter(|of| !around.contains(of)) {
                if let Some(id) = self.fn_named(*of, name) {
                    self.candidate(id, Source::Trait, false, candidates)
                }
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
                self.inherent(way.steps[gathered].ty, name, scope, candidates);
                gathered += 1;
            }
            let skips = self.skips_into_iter(ty, way.edition);
            if !unsize && let Some(found) = self.pick(ty, None, candidates, skips, round)? {
                // By value, a reference is borrowed anew.
                return Ok(Method {
                    derefs: derefs + u32::from(reference.is_some()),
                    auto: reference,
                    unsize,
                    ..found
                });
            }
            for mutable in [false, true] {
                if let Some(found) = self.pick(ty, Some(mutable), candidates, false, round)? {
                    return Ok(Method { derefs, auto: Some(mutable), unsize, ..found });
                }
            }
            // A `*mut T` goes where a `*const T` is asked for. rustc: `pick_const_ptr_method`.
            if let TyKind::Ptr { mutable: true, to } = self.ty.raw(ty) {
                let shared = self.ty.make(TyKind::Ptr { mutable: false, to });
                if let Some(found) = self.pick(shared, None, candidates, false, round)? {
                    return Ok(Method { derefs, auto: None, unsize, ..found });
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
    /// Until edition 2021 the method `into_iter` of arrays was not seen, and until 2024 not that of boxed slices: such
    /// a call went to a reference. rustc: `skip_array_during_method_dispatch`.
    fn skips_into_iter(&self, ty: Ty, edition: u32) -> bool {
        match self.ty.raw(ty) {
            TyKind::Array(..) => edition < 2021,
            TyKind::Adt(adt, args) if edition < 2024 && Some(adt) == self.lang.box_ => {
                matches!(self.ty.kind(self.ty.item(args, 0)), TyKind::Slice(_))
            }
            _ => false,
        }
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

    fn inherent(&mut self, ty: Ty, name: Symbol, scope: Scopes, out: &mut Vec<Candidate>) {
        if let Some(head) = Head::of(&self.ty.a.terms, ty) {
            for &member in self.door.inherent(head, name) {
                let Member::Fn(id) = member else { continue };
                let within = self.func(id).within;
                if self.door.is_visible(within) {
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
                // Only a parameter has the methods of its bounds as its own. Of `T::Item` a trait has to be in scope;
                // the bound says which arguments that has.
                let is_own = matches!(self.ty.raw(ty), TyKind::Param(_));
                for (of, goal) in self.bounds_on(ty) {
                    if !is_own && !self.door.is_in_scope(of, scope, name) {
                        continue;
                    }
                    let Some(id) = self.fn_named(of, name) else { continue };
                    let args = self.ty.kids(goal);
                    if !out
                        .iter()
                        .any(|c| c.id == id && matches!(c.of, Source::Known(known) if known == args))
                    {
                        let before = out.len();
                        self.candidate(id, Source::Known(args), is_own, out);
                        if !is_own {
                            // Before those of all traits in scope, which know less.
                            let new = out.len() - before;
                            out.rotate_right(new)
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Functions of this name in the traits of a `dyn` type, and in those above them.
    pub fn dyn_members(&mut self, ty: Ty, name: Symbol) -> Vec<(FnId, Tys)> {
        let mut out = Vec::new();
        for i in 1..self.ty.a.terms.children(ty).len() {
            let part = self.ty.a.terms.child(ty, i);
            let TermKind::DynTrait(d, n) = self.ty.a.terms.kind(part) else {
                continue;
            };
            let mut kids = vec![ty];
            kids.extend_from_slice(self.ty.a.terms.children(part));
            let erased = vec![self.ty.plain.erased; n as usize];
            let kids: Vec<Ty> = kids.into_iter().map(|t| self.ty.a.terms.open(t, &erased)).collect();
            let own = self.ty.make_list(&kids);
            for (sup, pattern) in &self.trait_(d).supers {
                let Some(id) = self.fn_named(*sup, name) else { continue };
                let goal = self.plain_inst(*pattern, own);
                let goal = self.normal(goal);
                out.push((id, self.ty.kids(goal)));
            }
        }
        out
    }

    /// The candidate that takes a receiver of exactly this type, or of a reference to it.
    fn pick(
        &mut self,
        ty: Ty,
        auto: Option<bool>,
        candidates: &[Candidate],
        skips_into_iter: bool,
        round: &mut Round,
    ) -> Result<Option<Method>, NoMethod> {
        for inherent in [true, false] {
            let mut found: Option<Method> = None;
            for c in candidates.iter().filter(|c| c.inherent == inherent) {
                if skips_into_iter
                    && !inherent
                    && self.door.func(c.id).container == Container::Trait(self.lang.into_iterator)
                {
                    continue;
                }
                if let Some(before) = &mut found
                    && before.id == c.id
                {
                    // Two bounds of one trait, `T: A<u8> + A<char>`: only the arguments tell which is meant. So nothing
                    // but `Self` is taken from them, as in rustc (`collapse_candidates_to_trait_pick`).
                    // The trait as one in scope knows no more than its bound.
                    if matches!(c.of, Source::Trait) {
                        continue;
                    }
                    if let (Source::Known(one), Some((Source::Known(other), _))) = (before.of, self.takes(c, ty, auto))
                        && self.ty.list(one) != self.ty.list(other)
                    {
                        let own = self.ty.item(one, 0);
                        before.of = Source::Known(self.ty.make_list(&[own]));
                    }
                    continue;
                }
                let Some((of, exact)) = self.takes(c, ty, auto) else {
                    continue;
                };
                if inherent && !self.result_is_there(c.id, of) {
                    continue;
                }
                if self.passes_over(Member::Fn(c.id), round) {
                    continue;
                }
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
        let own = match (self.door.func(c.id).receiver, auto) {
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
        match (self.door.func(c.id).container, c.of) {
            (Container::Impl(id), _) => {
                let of = self.door.inherent_impl(id);
                let args = match self.ty.a.fit_type(of.self_ty.erased, &of.generics.kinds, own) {
                    Fit::Args(args) => args,
                    // The receiver may be a subtype: `B<fn(T)>` has the methods for a `B<for<'a> fn(&'a u8)>`.
                    Fit::No if self.binds_lifetimes(own) => return None,
                    Fit::No => return Some(None),
                    Fit::Unify => return None,
                };
                let args = self.ty.make_list(&args);
                if !self.have_sizes(c.id, args) {
                    return Some(None);
                }
                if of.needs.is_empty() {
                    return Some(Some(Source::Known(args)));
                }
                let is = self.trying(|sol| {
                    let first = sol.s.fresh.len();
                    sol.need(&of.needs, args);
                    sol.eval(first) != Tri::No
                });
                Some(is.then_some(Source::Known(args)))
            }
            (Container::Trait(of), Source::Trait) => {
                let known = self.ty.make_list(&[own]);
                let kinds = &self.door.trait_(of).generics.kinds;
                let is = if kinds[1..].iter().all(|kind| *kind == ParamKind::Lifetime) {
                    let args = self.ty.vars_after(known, kinds);
                    self.holds(of, args)
                } else {
                    self.trying(|sol| {
                        let args = sol.ty.vars_after(known, kinds);
                        sol.holds(of, args)
                    })
                };
                Some((is != Tri::No).then_some(Source::Known(known)))
            }
            (Container::Trait(_), Source::Known(args)) => {
                (self.ty.shallow(self.ty.item(args, 0)) == own).then_some(Some(c.of))
            }
            _ => None,
        }
    }
    /// Is there a `for<..>` with lifetimes in this type?
    fn binds_lifetimes(&mut self, ty: Ty) -> bool {
        let (ty, mut found) = (self.ty.resolve(ty), false);
        self.ty.a.terms.visit(ty, &mut |part| {
            use TermKind::{DynAssoc, DynTrait, FnPointer};
            found |= matches!(self.ty.a.terms.kind(part), FnPointer(_, 1..) | DynTrait(_, 1..) | DynAssoc(_, 1..));
            !found
        });
        found
    }
    /// `false` if the result of an inherent impl's method names an associated type that is not there: such a method is
    /// not seen, as in rustc, which normalizes the result for its candidates.
    fn result_is_there(&mut self, id: FnId, of: Source) -> bool {
        let func = self.func(id);
        if !matches!(func.container, Container::Impl(_)) || !self.ty.a.terms.has(func.ret, Flags::ASSOC) {
            return true;
        }
        self.trying(|sol| {
            let args = sol.method_args(id, of);
            let ret = sol.plain_inst(func.ret, args);
            sol.has_what_it_names(ret)
        })
    }
    fn has_what_it_names(&mut self, ty: Ty) -> bool {
        if !self.ty.a.terms.has(ty, Flags::ASSOC) {
            return true;
        }
        let parts = self.ty.a.terms.children(ty).to_vec();
        if !parts.iter().all(|part| self.has_what_it_names(*part)) {
            return false;
        }
        let TermKind::Assoc(id) = self.ty.a.terms.kind(ty) else {
            return true;
        };
        let Some(of) = self.door.trait_of(id) else { return true };
        let count = self.door.trait_(of).generics.kinds.len();
        let args: Vec<Ty> = parts[..count].iter().map(|part| self.normal(*part)).collect();
        let args = self.ty.make_list(&args);
        self.holds(of, args) != Tri::No
    }
    /// `false` if a parameter that must be `Sized` would be a slice, `str` or object. The first arguments of a function
    /// may be given alone, those of its impl.
    pub fn have_sizes(&mut self, id: FnId, args: Tys) -> bool {
        let func = self.func(id);
        func.sized.iter().filter(|n| **n < args.len).all(|n| {
            let head = self.ty.head(self.ty.item(args, *n));
            !matches!(head, TermKind::Slice | TermKind::Dyn | TermKind::Primitive(Primitive::Str))
        })
    }
    fn takes_by_trial(&mut self, c: &Candidate, recv: Ty) -> bool {
        let func = self.func(c.id);
        let param = func.params[0];
        if !self.ty.fits(param, recv) && !self.binds_lifetimes(recv) {
            return false;
        }
        self.trying(|sol| {
            let first = sol.s.fresh.len();
            let args = sol.method_args(c.id, c.of);
            let wanted = sol.inst(param, args);
            if !sol.relate(recv, wanted) {
                return false;
            }
            match (func.container, c.of) {
                (Container::Impl(id), _) => {
                    if !sol.have_sizes(c.id, args) {
                        return false;
                    }
                    let needs = &sol.door.inherent_impl(id).needs;
                    sol.need(needs, args);
                }
                (Container::Trait(of), Source::Trait) => {
                    let count = sol.door.trait_(of).generics.kinds.len();
                    let own = sol.ty.list(args)[..count].to_vec();
                    let own = sol.ty.make_list(&own);
                    let goal = sol.goal(of, own);
                    sol.s.fresh.push(goal);
                }
                _ => return true,
            }
            sol.eval(first) != Tri::No
        })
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
