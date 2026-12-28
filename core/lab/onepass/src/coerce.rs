//! Types that become others unseen: coercions, dereferences on the way, and which method a name means.
//! Like all of `Solver`, it says what is to be done; the code is written elsewhere.

use crate::solve::{Solver, Tri, What};
use common::code::Coercion;
use common::token::Symbol;
use common::types::{Ty, TyKind, Tys};
use common::world::{Bound, Container, FnId, Head, Question, ScopeId, TraitId};

/// What is done to a value: so many dereferences, then a borrow, then a coercion.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Adj {
    pub never: bool,
    pub derefs: u32,
    pub auto: Option<bool>,
    pub last: Option<Coercion>,
}

impl Adj {
    /// It changes nothing that a later change of the type could not take back.
    pub fn is_plain(&self) -> bool { self.last.is_none() && self.derefs <= 1 }
}

pub enum NoMethod { None, Open, OpenInt, Two }

#[derive(Clone, Copy, Debug)]
pub struct Method { pub id: FnId, pub derefs: u32, pub auto: Option<bool>, pub unsize: bool, pub of: Source }

/// Where a method comes from, and with it what its first type arguments are.
#[derive(Clone, Copy, Debug)]
pub enum Source {
    Impl,
    /// Of a trait in scope.
    Trait,
    /// Of a trait that a bound or `dyn` names, with these arguments.
    Known(Tys),
}

struct Candidate { id: FnId, of: Source, inherent: bool }

impl Solver<'_, '_> {
    /// `*` of a value of this type; `true` if that is a call of `Deref::deref`.
    pub fn deref(&mut self, ty: Ty) -> Option<(Ty, bool)> {
        let ty = self.ty.shallow(ty);
        match self.ty.raw(ty) {
            TyKind::Ref { to, .. } => Some((to, false)),
            TyKind::Adt(adt, tys) if adt == self.world.lang.box_ => Some((self.ty.item(tys, 0), false)),
            TyKind::Adt(..) | TyKind::Param(_) | TyKind::Assoc(..) => {
                let of = self.world.lang.deref;
                let head = self.world.head(self.ty.raw(ty));
                self.ask(Question::Impls(of, head));
                if self.world.impls(of, head).is_empty() && self.bounds.is_empty() { return None }
                let args = self.ty.make_list(&[ty]);
                if self.holds(of, args) == Tri::No { return None }
                let target = self.trait_(of).assocs[0];
                Some((self.norm(target, args), true))
            }
            _ => None,
        }
    }

    /// Makes a value of type `from` one of type `to`, if Rust does that unseen.
    pub fn coerce(&mut self, from: Ty, to: Ty) -> Option<Adj> {
        let (a, b) = (self.ty.shallow(from), self.ty.shallow(to));
        // A reference is borrowed anew also if nothing changes: of `&mut`, only so it can be used again.
        let behind = matches!(self.ty.raw(a), TyKind::Ref { .. }) || matches!(self.ty.raw(a), TyKind::Adt(adt, _) if adt == self.world.lang.box_);
        if a == b && !behind { return Some(Adj::default()) }
        let (ka, kb) = (self.ty.raw(a), self.ty.raw(b));
        if ka == TyKind::Never {
            self.ty.mark_never(b);
            return Some(Adj { never: true, ..Adj::default() });
        }
        if ka == TyKind::Error || kb == TyKind::Error { return Some(Adj::default()) }
        if self.ty.is_open(a) { return self.ty.try_unify(a, b).then(Adj::default) }
        if !self.ty.is_open(b) {
            if let Some(adj) = self.unsize(ka, kb) { return Some(adj) }
            if let TyKind::Ref { mutable, to } = kb { return self.reborrow(a, ka, b, mutable, to) }
            if let TyKind::FnPtr(sig) = kb {
                match ka {
                    TyKind::FnDef(id, tys) => {
                        let func = self.func(id);
                        let mut all: Vec<Ty> = func.params.iter().map(|param| self.inst(param.ty, tys)).collect();
                        all.push(self.inst(func.ret, tys));
                        return self.fits_sig(&all, sig, Coercion::FnPointer);
                    }
                    TyKind::Closure(id) if !self.s.closures[id.index()].mentions => {
                        let (params, ret) = (self.s.closures[id.index()].params, self.s.closures[id.index()].ret);
                        let TyKind::Tuple(params) = self.ty.kind(params) else { return None };
                        let mut all = self.ty.list(params).to_vec();
                        all.push(ret);
                        return self.fits_sig(&all, sig, Coercion::ClosurePointer);
                    }
                    _ => {}
                }
            }
        }
        self.ty.try_unify(a, b).then(Adj::default)
    }

    fn fits_sig(&mut self, all: &[Ty], sig: Tys, last: Coercion) -> Option<Adj> {
        let all = self.ty.make_list(all);
        let trial = self.trial();
        if !self.ty.unify_lists(all, sig) {
            self.undo(trial);
            return None;
        }
        self.keep(trial);
        Some(Adj { last: Some(last), ..Adj::default() })
    }

    /// `&[T; n]` to `&[T]`, `&T` to `&dyn Trait`, the same for `&mut` and `Box`.
    fn unsize(&mut self, a: TyKind, b: TyKind) -> Option<Adj> {
        let last = Some(Coercion::Unsize);
        match (a, b) {
            (TyKind::Ref { mutable: from, to: x }, TyKind::Ref { mutable: to, to: y }) => {
                ((from || !to) && self.unsizes(x, y)).then_some(Adj { derefs: 1, auto: Some(to), last, never: false })
            }
            (TyKind::Adt(p, x), TyKind::Adt(q, y)) if p == self.world.lang.box_ && p == q => {
                self.unsizes(self.ty.item(x, 0), self.ty.item(y, 0)).then_some(Adj { last, ..Adj::default() })
            }
            _ => None,
        }
    }
    fn unsizes(&mut self, x: Ty, y: Ty) -> bool {
        let (x, kind) = (self.ty.shallow(x), self.ty.kind(x));
        match (kind, self.ty.kind(y)) {
            (TyKind::Array(x, _), TyKind::Slice(y)) => self.ty.try_unify(x, y),
            (TyKind::Str | TyKind::Slice(_) | TyKind::Error, TyKind::Dyn(..)) => false,
            // rustc says so also of `dyn T` to itself.
            (TyKind::Dyn(p, x), TyKind::Dyn(q, y)) if p == q => self.ty.unify_lists(x, y),
            (_, TyKind::Dyn(of, rest)) => {
                let args = self.dyn_args(x, rest);
                self.s.fresh.push(What::Trait(of, args));
                true
            }
            _ => false,
        }
    }

    /// `&T` to `&U` by dereferences.
    fn reborrow(&mut self, a: Ty, ka: TyKind, b: Ty, mutable: bool, to: Ty) -> Option<Adj> {
        let TyKind::Ref { mutable: from, to: mut inner } = ka else { return self.ty.try_unify(a, b).then(Adj::default) };
        if mutable && !from { return None }
        let mut derefs = 1;
        loop {
            if self.ty.try_unify(inner, to) {
                return Some(Adj { derefs, auto: Some(mutable), ..Adj::default() });
            }
            let first = self.s.fresh.len();
            let Some((next, _)) = self.deref(inner) else {
                self.s.fresh.truncate(first);
                return None;
            };
            inner = next;
            derefs += 1;
            if derefs > 32 { return None }
        }
    }

    // Methods.

    fn fn_named(&mut self, of: TraitId, name: Symbol) -> Option<FnId> {
        let item = self.trait_(of);
        item.fns.iter().copied().find(|id| self.world.func(*id).name == name)
    }

    /// What `recv.name(..)` means, in rustc's order: by value, `&`, `&mut`, for each dereference of `recv`.
    pub fn method(&mut self, recv: Ty, name: Symbol, scope: ScopeId) -> Result<Method, NoMethod> {
        let mut steps = vec![(self.ty.shallow(recv), 0, false)];
        loop {
            let (ty, derefs, _) = *steps.last().expect("one at least");
            if self.ty.is_open(ty) { return Err(NoMethod::Open) }
            match self.deref(ty) {
                Some((next, _)) if derefs < 32 => {
                    let next = self.ty.shallow(next);
                    steps.push((next, derefs + 1, false));
                }
                _ => {
                    if let TyKind::Array(of, _) = self.ty.raw(ty) {
                        let slice = self.ty.make(TyKind::Slice(of));
                        steps.push((slice, derefs, true));
                    }
                    break;
                }
            }
        }
        let mut candidates = Vec::new();
        for &(ty, ..) in &steps { self.inherent(ty, name, &mut candidates) }
        self.ask(Question::TraitFns(scope, name));
        for &id in self.world.trait_fns(scope, name) { candidates.push(Candidate { id, of: Source::Trait, inherent: false }) }
        candidates.retain(|c| self.func(c.id).has_self);
        for &(ty, derefs, unsize) in &steps {
            if !unsize && let Some(found) = self.pick(ty, &candidates)? {
                // By value, a reference is borrowed anew.
                return Ok(match self.ty.raw(ty) {
                    TyKind::Ref { mutable, .. } => Method { derefs: derefs + 1, auto: Some(mutable), unsize, ..found },
                    _ => Method { derefs, auto: None, unsize, ..found },
                });
            }
            for mutable in [false, true] {
                let by_ref = self.ty.make_ref(mutable, ty);
                if let Some(found) = self.pick(by_ref, &candidates)? {
                    return Ok(Method { derefs, auto: Some(mutable), unsize, ..found });
                }
            }
        }
        Err(if matches!(self.ty.open_var(steps.last().expect("one at least").0), Some((_, true))) { NoMethod::OpenInt } else { NoMethod::None })
    }

    fn inherent(&mut self, ty: Ty, name: Symbol, out: &mut Vec<Candidate>) {
        let kind = self.ty.raw(ty);
        let Some(head) = self.world.head(kind) else { return };
        if head != Head::Param {
            self.ask(Question::Inherent(head, name));
            for &id in self.world.inherent(head, name) { out.push(Candidate { id, of: Source::Impl, inherent: true }) }
        }
        match kind {
            TyKind::Dyn(of, rest) => {
                let own = self.dyn_args(ty, rest);
                if let Some(id) = self.fn_named(of, name) { out.push(Candidate { id, of: Source::Known(own), inherent: true }) }
                for bound in &self.trait_(of).supers {
                    let Bound::Trait(sup, tys) = *bound else { continue };
                    if let Some(id) = self.fn_named(sup, name) {
                        let args = self.inst_list(tys, own);
                        out.push(Candidate { id, of: Source::Known(args), inherent: true });
                    }
                }
            }
            TyKind::Param(_) | TyKind::Assoc(..) => {
                for bound in self.bounds {
                    let Bound::Trait(of, args) = *bound else { continue };
                    let trial = self.trial();
                    let same = self.ty.unify(self.ty.item(args, 0), ty);
                    self.undo(trial);
                    if same && let Some(id) = self.fn_named(of, name) && !out.iter().any(|c| c.id == id && matches!(c.of, Source::Known(known) if known == args)) {
                        out.push(Candidate { id, of: Source::Known(args), inherent: true });
                    }
                }
            }
            _ => {}
        }
    }

    /// The candidate that takes a receiver of exactly this type.
    fn pick(&mut self, recv: Ty, candidates: &[Candidate]) -> Result<Option<Method>, NoMethod> {
        for inherent in [true, false] {
            let mut found: Option<&Candidate> = None;
            for c in candidates.iter().filter(|c| c.inherent == inherent) {
                if found.is_some_and(|f| f.id == c.id) || !self.takes(c, recv) { continue }
                if found.is_some() { return Err(NoMethod::Two) }
                found = Some(c);
            }
            if let Some(c) = found { return Ok(Some(Method { id: c.id, derefs: 0, auto: None, unsize: false, of: c.of })) }
        }
        Ok(None)
    }

    fn takes(&mut self, c: &Candidate, recv: Ty) -> bool {
        let func = self.func(c.id);
        let param = func.params[0].ty;
        if !self.ty.fits(param, recv) { return false }
        let trial = self.trial();
        let first = self.s.fresh.len();
        let args = self.method_args(c.id, c.of);
        let wanted = self.inst(param, args);
        let is = self.ty.unify(wanted, recv) && match (func.container, c.of) {
            (Container::Impl(id), _) => {
                let item = self.impl_(id);
                self.need(&item.generics.bounds, args);
                self.eval(first) != Tri::No
            }
            (Container::Trait(of), Source::Trait) => {
                let count = self.trait_(of).generics.names.len();
                let own = self.ty.list(args)[..count].to_vec();
                let own = self.ty.make_list(&own);
                self.s.fresh.push(What::Trait(of, own));
                self.eval(first) != Tri::No
            }
            _ => true,
        };
        self.undo(trial);
        is
    }

    /// Type arguments for a method: what is known of them, and variables.
    pub fn method_args(&mut self, id: FnId, of: Source) -> Tys {
        let count = self.func(id).generics.names.len();
        match of {
            Source::Known(known) if known.len as usize == count => known,
            Source::Known(known) => {
                let mut all = self.ty.list(known).to_vec();
                while all.len() < count { all.push(self.ty.var()) }
                self.ty.make_list(&all)
            }
            _ => self.ty.var_list(count),
        }
    }
}
