//! What becomes of a value where another type is wanted: coercions, pointers that get wide, casts, and what is said if
//! it does not fit.
use super::*;

impl<'g> Fx<'g> {
    /// A body returns a `b`, but a `?` in it has made it return an `a`: rustc tells of the `?`.
    #[cold]
    fn untried(&self, a: Ty, b: Ty) {
        let Some(at) = self.tried.iter().find(|x| self.sh(x.0) == self.sh(a)).map(|x| x.1) else {
            return;
        };
        self.wrong_try(at, a, b, false)
    }
    pub(super) fn must(&mut self, a: Ty, b: Ty) {
        if !self.unify(a, b) {
            self.untried(a, b);
            if !self.dyns.is_empty() {
                self.no_object(a, b);
            }
            self.uncover_for(a, b);
            let types = self.unlike(0, a, b);
            self.miscounted(self.p - 1);
            let unit = self.sh(b) == t::UNIT;
            let mut at = self.place_of_branch(unit).unwrap_or_else(|| {
                if self.p == self.tail && !unit {
                    crate::spans::innermost_tail(self.g, self.p)
                } else if self.g.tok(self.p - 1).kind() == k::RC && self.is_closure(b) {
                    crate::attr::start_of(self.g, crate::spans::closure_end(self.g, self.p))
                } else if self.g.tok(self.p - 1).kind() == k::RC && self.is_block(b) {
                    crate::attr::start_of(self.g, self.p)
                } else {
                    crate::attr::expr_start(self.g, self.p, unit)
                }
            });
            // Of a range it is the end that does not fit the start.
            let is_range = self
                .adt_of(b)
                .is_some_and(|a| self.g.name(self.g.adts[a].name).starts_with("Range"));
            if !is_range {
                let mut q = at;
                while q < self.p && !matches!(self.g.tok(q), k::DOT2 | k::DOT2EQ | k::SEMI | k::COMMA) {
                    q = self.g.behind_tree(q);
                }
                if q + 1 < self.p && matches!(self.g.tok(q), k::DOT2 | k::DOT2EQ) {
                    at = q + 1;
                }
            }
            let mut types = types;
            if unit && self.assigned_value != self.p {
                let value = crate::attr::start_of(self.g, self.p);
                if let Some(start) = crate::attr::assignment(self.g, value - 1) {
                    at = start;
                    types = types.marking(crate::marks::Extent::UpTo(self.p));
                }
            }
            // A pattern.
            if self.g.tok(at) == kw(s::LET) && self.p > at + 1 {
                at += 1;
            }
            // `return;`
            if unit && self.g.tok(self.p - 1) == kw(s::RETURN) {
                at = self.p - 1;
            }
            CompileError { tok: at, msg: self.mismatch_at(at).into(), ..types }.raise();
        }
    }
    /// What is said at `at` of a value of another type than wanted.
    #[cold]
    fn mismatch_at(&self, at: u32) -> &'static str {
        let g = self.g;
        if self.branch.1 == at && self.branch.0 != 0 && (self.p == self.branch.0 || self.p == self.branch.0 + 1) {
            return if g.tok(at - 1).kind() == k::FATARROW {
                "`match` arms have incompatible types"
            } else {
                "`if` and `else` have incompatible types"
            };
        }
        if crate::spans::is_free_arm(g, at) {
            "`match` arms have incompatible types"
        } else if crate::spans::is_free_else(g, at) {
            "`if` and `else` have incompatible types"
        } else if g.tok(at) == kw(s::RETURN) && g.tok(at + 1) == k::SEMI {
            "`return;` in a function whose return type is not `()`"
        } else {
            "mismatched types"
        }
    }
    /// Is it the type of a block like `async {}`?
    #[cold]
    pub(super) fn is_block(&self, t: Ty) -> bool {
        let t = self.sh(t);
        let Some(Tk::Closure(c, _)) = (mods(t) == 0 && !t.is_local()).then(|| self.g.tys[t]) else {
            return false;
        };
        let of = &self.g.clos[c];
        matches!(of.kind.peek(), CloKind::Async | CloKind::Gen | CloKind::AsyncGen)
            && !of.asy
            && of.tok != 0
            && self.g.own(of.tok)
    }
    #[cold]
    pub(super) fn is_closure(&self, t: Ty) -> bool {
        let t = self.sh(t);
        mods(t) == 0 && !t.is_local() && matches!(self.g.itself(t), Some(Tk::Closure(..))) && self.g.coro(t).is_none()
    }
    /// Where a branch at the cursor is told to have another type than those before it: an `else if` as a whole, a block
    /// without a value at its last statement.
    #[cold]
    fn place_of_branch(&self, unit: bool) -> Option<u32> {
        let (close, at) = self.branch;
        if close == 0 || self.p != close && self.p != close + 1 {
            return None;
        }
        if at != 0 {
            return Some(at);
        }
        (unit && self.g.tok(close - 1) == k::SEMI).then(|| crate::attr::start_of(self.g, close - 1))
    }
    #[inline]
    pub(super) fn coerce(&mut self, e: E, want: Ty) -> E {
        if want == Ty::NONE || want == e.ty() {
            return e;
        }
        let (w, f) = (self.sh(want), self.sh(e.ty()));
        if w == f {
            return e.typed(w);
        }
        if f == t::NEVER {
            if self.is_var(w) {
                self.divs.push(w);
            }
            return E::new(w, self.poison(w));
        }
        self.gives(e, w);
        if mods(w) != 0 && mods(f) != 0 {
            if let Some(e) = self.coerce_refs(e, w, f) {
                return e;
            }
        } else if mods(w) | mods(f) == 0 && !w.is_prim() && !f.is_prim() && self.coerces(w, f) {
            return self.coerce_struct(e, w, f);
        }
        if !self.unify(want, e.ty()) {
            return self.coerce_fn(e, w, f);
        }
        // `fn(&u8)` as a `fn(&'static u8)`: these are the same to `unify`, but not the same type.
        let e = if !w.is_local() { e.typed(w) } else { e };
        if let M(..) = e.v() {
            self.pre(e)
        } else {
            e
        }
    }
    /// The pointer `e`, of type `f`, as one of type `w`, if it can become that.
    #[inline]
    pub(crate) fn coerce_refs(&mut self, e: E, w: Ty, f: Ty) -> Option<E> {
        let ((kw_, iw), (kf, i_f)) = (self.der(w), self.der(f));
        if kw_ != kf {
            if !matches!((kf, kw_), (MUTREF, REF) | (REF, CPTR) | (MUTREF, MPTR) | (MUTREF, CPTR) | (MPTR, CPTR)) {
                return None;
            }
        }
        let e = if self.incl && kf <= MUTREF && kw_ != kf && matches!(e.v(), L(..) | M(..) | F(..) | Var(_)) {
            // A `*const` is made of a `&`, also from a `&mut`.
            self.lent_before(e, if kw_ == MPTR { MUTREF } else { REF })
        } else {
            e
        };
        let (iw, i_f) = (self.sh(iw), self.sh(i_f));
        let i_f = if self.dynamic(iw) && self.diverges(i_f) {
            t::NEVER
        } else {
            i_f
        };
        if self.dynamic(iw) && iw != i_f && !self.is_var(i_f) {
            return self.to_dyn(e, w, iw, i_f);
        }
        if mods(iw) == 0 && mods(i_f) == 0 {
            if let (Lt::Slice(el), Lt::Array(fe, n)) = (self.lk(iw), self.lk(i_f)) {
                if !self.unify(el, fe) {
                    return None;
                }
                let p = self.s(e);
                return Some(E::new(w, F(p, self.len_val(n))));
            }
            if let (Lt::App(x, ..), Lt::App(y, ..)) = (self.lk(iw), self.lk(i_f)) {
                if x == y && self.g.adts[x].tail != t::UNIT && self.shrinks(iw, i_f) {
                    let v = self.unsize_app(e, iw, i_f)?;
                    return Some(E::new(w, v));
                }
            }
        }
        if self.dynamic(iw) {
            if kf >= CPTR && self.is_var(i_f) {
                if let Some(of) = self.pointee_before_cast(i_f) {
                    self.unify(i_f, of);
                    return self.to_dyn(e, w, iw, of);
                }
            }
            self.guess_dyn(i_f);
        }
        if self.unify(iw, i_f) {
            return Some(e.typed(w));
        }
        if self.by_unsize(i_f, iw) {
            return self.to_param(e, w, iw, i_f);
        }
        if kw_ <= MUTREF {
            self.coerce_ref(e, w)
        } else {
            None
        }
    }
    /// The argument of the struct `t` that is its last field, or `NONE`.
    fn end_arg(&mut self, t: Ty) -> Ty {
        let Lt::App(d, s) = self.lk(t) else { return Ty::NONE };
        let x = self.g.adts[d].tail;
        if !x.is_param() {
            return if self.g.ends_open(d) {
                self.last_ty(t).unwrap_or(Ty::NONE)
            } else {
                Ty::NONE
            };
        }
        let t = self.telem(s, x.param_number());
        self.sh(t)
    }
    /// Is the open type `f` that of a value that is never there, as in `Box::new(todo!())`? Then it is `!` from now on.
    #[cold]
    pub(crate) fn diverges(&mut self, f: Ty) -> bool {
        self.is_var(f) && self.divs.iter().any(|d| self.sh(*d) == f) && self.unify(f, t::NEVER)
    }
    /// Does the struct `f` end in an array where `w`, the same struct, ends in a slice, or in anything where that ends
    /// in an object?
    #[cold]
    pub(super) fn shrinks(&mut self, mut w: Ty, mut f: Ty) -> bool {
        loop {
            (w, f) = (self.end_arg(w), self.end_arg(f));
            if w == Ty::NONE || f == Ty::NONE || mods(w) != 0 {
                return false;
            }
            if mods(f) != 0 {
                return self.dynamic(w);
            }
            if self.dynamic(w) && self.diverges(f) {
                return true;
            }
            match (self.lk(w), self.lk(f)) {
                (Lt::Slice(_), Lt::Array(..)) => return true,
                (Lt::Dyn(x, _, _), Lt::Dyn(y, _, _)) => return x != y,
                (Lt::Dyn(..), Lt::Var) => {
                    self.guess_dyn(f);
                    return false;
                }
                (Lt::Dyn(..), _) => return true,
                (Lt::App(x, ..), Lt::App(y, ..)) if x == y => {}
                _ => return false,
            }
        }
    }
    /// The pointer `e` to `f` with the metadata of `w`, whose other arguments must be the same.
    #[cold]
    fn unsize_app(&mut self, e: E, w: Ty, f: Ty) -> Option<V> {
        if self.dynamic(w) {
            let t = self.ptr_to(f, REF);
            return Some(self.to_dyn(e.typed(t), t, w, f)?.v());
        }
        match (self.lk(w), self.lk(f)) {
            (Lt::Slice(x), Lt::Array(y, n)) => {
                if !self.unify(x, y) {
                    return None;
                }
                let p = self.s(e);
                Some(F(p, self.len_val(n)))
            }
            (Lt::App(d, a), Lt::App(_, b)) => {
                if !self.g.ends_alone(d) {
                    return None;
                }
                for j in 0..a.len() {
                    if !self.g.in_tail(d, j) {
                        let (x, y) = (self.telem(a, j), self.telem(b, j));
                        if !self.unify(x, y) {
                            return None;
                        }
                    }
                }
                let (w, f) = (self.end_arg(w), self.end_arg(f));
                self.unsize_app(e, w, f)
            }
            _ => None,
        }
    }
    /// In a closure, where the value `e` goes is no type known yet: then a `&mut` is given away, as by `let y = x`, and
    /// not lent on.
    #[inline]
    pub(super) fn gives(&mut self, e: E, want: Ty) {
        if self.incl && (want == Ty::NONE || self.is_var(want)) {
            let t = self.sh(e.ty());
            if mods(t) != 0 && self.der(t).0 == MUTREF {
                self.note_value(e);
            }
        }
    }
    /// Some value of type `t` in unreachable code.
    pub(super) fn poison(&mut self, t: Ty) -> V {
        let z = self.imm(0);
        match self.cls(t) {
            Cls::Unit => Unit,
            Cls::Scalar => S(z),
            Cls::Fat => F(z, z),
            Cls::Agg => M(z, 0),
        }
    }
    pub(super) fn unit() -> E {
        E::new(t::UNIT, Unit)
    }
    pub(super) fn never() -> E {
        E::new(t::NEVER, Unit)
    }
    pub(super) fn is_flo(&self, t: Ty) -> bool {
        let t = self.sh(t);
        is_float(t) || t.is_local() && mods(t) == 0 && matches!(self.lt.at(t.local_number() as usize), Lt::FloatVar)
    }
    /// What `p` of a cast `p as *mut _` points to, if `pointee` is this `_` and `p` is thin: where a `*mut dyn Trait`
    /// is wanted, the first may already be one or not, the value is the same.
    #[cold]
    fn pointee_before_cast(&self, pointee: Ty) -> Option<Ty> {
        let leads_there = |ptr: Ty| mods(ptr) != 0 && self.sh(self.der(ptr).1) == pointee;
        let from = self.anys.iter().find(|x| leads_there(self.sh(x.1))).map(|x| self.sh(x.0))?;
        let of = self.sh(self.der(from).1);
        (!self.is_var(of) && !self.is_open_ptr(from) && self.cls(from) == Cls::Scalar).then_some(of)
    }
    /// What an earlier reading of the body has found this type to be.
    pub(super) fn found_type(&self, at: LateAt) -> Option<Ty> {
        self.found_types.iter().find(|x| x.0 == at).map(|x| x.1)
    }
    #[cold]
    /// Does a value of type `t` end in a parameter or associated type that may have no size here?
    pub(super) fn lacks_size(&mut self, t: Ty) -> bool {
        let e = self.end_ty(t);
        !self.env_asks_size(e)
    }
    /// `G::lacking`, also of types that are not global.
    pub(crate) fn lacking(&self, t: Ty) -> bool {
        t != Ty::NONE && {
            let t = self.sh(t);
            mods(t) == 0
                && if !t.is_local() {
                    self.g.lacking(t)
                } else {
                    self.unsized_(t) || {
                        let e = self.end_var(t);
                        mods(e) == 0 && !e.is_local() && self.g.lacking(e)
                    }
                }
        }
    }
    /// The operand of `&` is told `[T]` where `&[T]` is expected, but is itself an array.
    pub(crate) fn unsized_(&self, t: Ty) -> bool {
        t != Ty::NONE && {
            let t = self.sh(t);
            mods(t) == 0
                && if !t.is_local() {
                    self.g.no_size(t)
                } else {
                    match self.lt.at(t.local_number() as usize) {
                        Lt::Slice(_) | Lt::Dyn(..) => true,
                        Lt::App(d, ..) if self.g.adts[d].tail != t::UNIT => {
                            let e = self.end_var(t);
                            e == t::STR
                                || e != t::UNIT
                                    && mods(e) == 0
                                    && if !e.is_local() {
                                        self.g.no_size(e)
                                    } else {
                                        matches!(self.lk(e), Lt::Dyn(..))
                                    }
                        }
                        _ => false,
                    }
                }
        }
    }
}
