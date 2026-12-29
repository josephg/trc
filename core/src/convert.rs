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
    /// A cast from or to a float.
    #[inline(never)]
    pub(super) fn fcast(&mut self, e: E, from: Ty, to: Ty) -> E {
        if is_soft(from) || is_soft(to) {
            return self.soft_cast(e, from, to);
        }
        let (int, var) = (matches!(self.lk_any(from), Lt::IntVar), self.is_var(from));
        if to == t::NEVER && (from == to || self.divs.iter().any(|d| self.sh(*d) == from)) {
            self.unify(from, to);
            return E::new(to, e.v());
        }
        if !(int || var || is_int(from) || self.is_flo(from)) || !(is_int(to) || self.is_flo(to)) {
            return self.bad_cast(from, to);
        }
        if var {
            self.narrow_(from);
            self.room.later.push((from, self.room.p - 1, 1));
        }
        let r = self.s(e);
        // As with integers, a literal takes the target type.
        let mut l = r;
        while rk(l) == TMP && self.b.insts[ri(l)].op() == op::NEG {
            l = self.b.insts[ri(l)].a;
        }
        if from.is_local() && rk(l) == TMP && self.b.insts[ri(l)].op() == op::FCONST && self.is_flo(to) {
            self.must(to, from);
        }
        if self.sh(from) == to {
            return E::new(to, S(r));
        }
        let (kf, kt) = (if int { KPTR | 4 } else { self.kind(from) }, self.kind(to));
        if let Some(v) = self.b.cval(r) {
            if kf != 0 && kt != 0 {
                return E::new(to, S(self.imm(fcast(v, kf, kt))));
            }
        }
        E::new(to, S(self.e1(op::CAST, to, r, from.bits())))
    }
    pub(super) fn cast(&mut self, e: E, to: Ty) -> E {
        let e = self.rv(e);
        let from = self.sh(e.ty());
        let to = self.sh(to);
        if from == t::NEVER || to == t::NEVER && self.is_var(from) && self.unify(from, to) {
            return E::new(to, self.poison(to));
        }
        if is_wide(from) || is_wide(to) {
            return self.wcast(e, from, to);
        }
        if self.is_flo(to) || self.is_flo(from) {
            return self.fcast(e, from, to);
        }
        if from.is_local() && mods(from) == 0 {
            if let Lt::IntVar = self.lk(from) {
                // What `big` makes where literals may be too large: it is of the type `to`.
                if let (S(r), true) = (e.v(), is_int(to)) {
                    let mut l = r;
                    while rk(l) == TMP && matches!(self.b.insts[ri(l)].op(), op::NEG | op::NOT) {
                        l = self.b.insts[ri(l)].a;
                    }
                    if rk(l) == TMP {
                        let i = self.b.insts[ri(l)];
                        if i.op() == op::CAST && i.b == t::I64.bits() && self.b.cval(i.a).is_some() {
                            self.must(to, from);
                            return E::new(to, S(r));
                        }
                    }
                }
                // A constant takes the target type; a variable keeps its own, which is still open.
                if let S(r) = e.v() {
                    if let Some(v) = self.b.cval(r) {
                        if is_int(to) || to == t::CHAR || mods(to) != 0 && self.cls(to) != Cls::Fat {
                            let kd = if to == t::CHAR {
                                self.must(t::U8, from);
                                self.g.layout(t::U8).kind
                            } else {
                                self.kind(to)
                            };
                            if is_int(to) {
                                self.must(to, from);
                            }
                            return E::new(to, S(self.imm(wrap(v, kd))));
                        }
                    }
                }
                if to == t::CHAR {
                    self.must(t::U8, from);
                }
                if is_int(to) || to == t::CHAR {
                    let S(r) = e.v() else { return e.typed(to) };
                    return E::new(to, S(self.e1(op::CAST, to, r, from.bits())));
                }
                // `!0 as *mut T`: the literal is a `usize`; the type of a variable is still open.
                if mods(to) != 0 && self.der(to).0 >= CPTR && self.cls(to) == Cls::Scalar {
                    let S(r) = e.v() else { return e.typed(to) };
                    let mut l = r;
                    while rk(l) == TMP && matches!(self.b.insts[ri(l)].op(), op::NEG | op::NOT) {
                        l = self.b.insts[ri(l)].a;
                    }
                    if self.b.cval(l).is_some() {
                        self.must(t::USIZE, from);
                        return E::new(to, S(r));
                    }
                    return E::new(to, S(self.e1(op::CAST, to, r, from.bits())));
                }
            }
        }
        let (fp, tp) = (mods(from) != 0, mods(to) != 0);
        if fp && tp && from.is_local() {
            if let Some(e) = self.cast_later(e, from, to) {
                return e;
            }
        }
        let ok = if fp && tp {
            let (kf, i_f) = self.der(from);
            let (kt, it) = self.der(to);
            if kf == REF && kt >= CPTR {
                self.ref_cast(i_f);
            }
            // `null() as *const u8`: that of `null` is the same if nothing else says what it is.
            if kf >= CPTR && kt >= CPTR && i_f.is_local() && self.is_var(i_f) && !self.is_var(it) {
                self.room.anys.push((from, to, self.room.p - 1));
            }
            if self.is_open_ptr(from)
                && !self.is_open_ptr(to)
                && self.cls(to) == Cls::Scalar
                && kf >= CPTR
                && kt >= CPTR
            {
                if self.is_var(it) {
                    self.room.anys.push((from, to, self.room.p - 1));
                }
                let F(a, _) = self.unpack(e).v() else { unreachable!() };
                return E::new(to, S(a));
            }
            if self.cls(from) == Cls::Fat
                && kf <= MUTREF
                && kt >= CPTR
                && (kf == MUTREF || kt == CPTR)
                && self.is_var(it)
                && self.unify(it, i_f)
            {
                return e.typed(to);
            }
            let is_known = |fx: &Self| !fx.is_var(i_f) || fx.is_told_by_cast(i_f);
            if kf >= CPTR && kt >= CPTR && it.is_local() && self.is_var(it) && is_known(self) {
                if let Some(e) = self.cast_any(e, from, to) {
                    return e;
                }
            }
            // `&[1, 2] as *const _`: to an element or to the array, what comes later tells.
            let later = self.t() != kw(s::AS)
                && kf <= MUTREF
                && kt >= CPTR
                && (kf == MUTREF || kt == CPTR)
                && it.is_local()
                && self.is_var(it)
                && mods(self.sh(i_f)) == 0
                && matches!(self.lk_any(i_f), Lt::Array(..));
            if later {
                if let Some(e) = self.cast_any(e, from, to) {
                    return e;
                }
            }
            // `p as *const _` with a length: to what else that has one, comes later.
            if kf >= CPTR
                && kt >= CPTR
                && it.is_local()
                && self.is_var(it)
                && mods(i_f) == 0
                && self.cls(to) == Cls::Fat
                && self.cls(from) == Cls::Fat
            {
                return e.typed(to);
            }
            if kf >= CPTR
                && kt >= CPTR
                && (self.cls(to) == Cls::Fat
                    || self.is_open_ptr(to)
                    || self.may_open(it) && self.lacks_size(it)
                    || !self.opaque_sized(it))
            {
                return self.cast_wide(e, from, to);
            }
            if self.cls(from) == Cls::Fat && self.cls(to) != Cls::Fat {
                if let (true, F(a, _)) = (kf >= CPTR && kt >= CPTR, e.v()) {
                    return E::new(to, S(a));
                }
                if kf <= MUTREF && self.is_var(it) && (kf == MUTREF || kt == CPTR) {
                    self.unify(i_f, it);
                    let to = self.sh(to);
                    return self.cast(e, to);
                }
                return self.bad_cast(from, to);
            }
            if self.cls(to) == Cls::Fat && self.cls(from) != Cls::Fat {
                return self.cast_fn(e, from, to);
            }
            kf >= CPTR && kt >= CPTR
                || later
                || kf <= MUTREF
                    && kt >= CPTR
                    && (kf == MUTREF || kt == CPTR)
                    && (self.unify(i_f, it) || self.array_ptr(i_f, it))
                || kf == kt && self.unify(i_f, it)
        } else if fp {
            is_int(to) && self.is_thin_raw(from)
        } else if tp {
            is_int(from) && self.is_thin_raw(to)
        } else {
            self.cls(from) == Cls::Scalar && (is_int(to) || from == to || to == t::CHAR && from == t::U8)
        };
        if !ok {
            if from == to {
                return e;
            }
            return self.cast_fn(e, from, to);
        }
        if self.kctx && !self.of_lib() && !tp && is_int(to) && (fp || matches!(self.lk_any(from), Lt::FnPtr(_, _))) {
            self.err("pointers cannot be cast to integers during const eval");
        }
        if !from.is_prim() && !fp && is_int(to) {
            self.open_enum(from);
        }
        let S(r) = e.v() else { return e.typed(to) };
        let kt = self.kind(to);
        if let Some(v) = self.b.cval(r) {
            return E::new(to, S(self.imm(wrap(v, kt))));
        }
        let kf = self.kind(from);
        // Same-width, or a widening whose register form is already canonical.
        if kf == kt || kf & 3 == 3 && kt & 3 == 3 {
            return E::new(to, S(r));
        }
        E::new(to, S(self.e1(op::CAST, to, r, from.bits())))
    }
    /// Is `ptr` a raw pointer that is an address and nothing else, in each instance?
    pub(crate) fn is_thin_raw(&mut self, ptr: Ty) -> bool {
        let ptr = self.sh(ptr);
        let (kind, inner) = self.der(ptr);
        kind >= CPTR
            && self.cls(ptr) != Cls::Fat
            && (self.is_var(inner)
                || mods(self.sh(inner)) != 0
                || !(self.may_open(inner) && self.lacks_size(inner)) && self.opaque_sized(inner))
    }
    /// What `cast_open` has set apart: if `end`, all that is known without the casts is known.
    #[cold]
    pub(super) fn settle_numeq(&mut self, end: bool) {
        for (v, n, tk, cast) in std::mem::take(&mut self.numeq) {
            let t = self.sh(v);
            if !t.is_local() && t.is_prim() || end {
                if !self.unify(t, n) {
                    self.wrong_cast(cast.0, cast.1, self.start_of_cast(tk));
                }
            } else {
                self.numeq.push((v, n, tk, cast));
            }
        }
    }
    /// Is `pointee` the `_` of a cast to `*const _`, for which `settle_anys` or another reading finds a type?
    #[cold]
    pub(crate) fn is_told_by_cast(&self, pointee: Ty) -> bool {
        let pointee = self.sh(pointee);
        let leads_there = |ptr: Ty| {
            let ptr = self.sh(ptr);
            mods(ptr) != 0 && self.sh(self.der(ptr).1) == pointee
        };
        self.anys.iter().any(|(_, to, _)| leads_there(*to)) || self.late_types.iter().any(|late| leads_there(late.ty))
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
    /// The raw pointer `e` as `*mut _`: what comes later may say what `_` is, and else it is what `e` points to.
    #[cold]
    #[inline(never)]
    pub(super) fn cast_any(&mut self, e: E, from: Ty, to: Ty) -> Option<E> {
        self.room.anys.push((from, to, self.room.p - 1));
        let i = self.der(from).1;
        if self.cls(to) != Cls::Fat || mods(i) != 0 {
            return None;
        }
        let Lt::Array(_, n) = self.lk(i) else { return None };
        let p = self.s(e);
        Some(E::new(to, F(p, self.len_val(n))))
    }
    #[cold]
    #[inline(never)]
    pub(super) fn settle_anys(&mut self) {
        for (from, to, tk) in std::mem::take(&mut self.anys) {
            // `p as _`, see `open_cast`.
            if self.is_var(to) {
                self.unify(to, from);
                continue;
            }
            let l = self.sh(to);
            if is_int(l) {
                continue;
            }
            // `p as *mut _`, and it is one with a vtable: the next reading knows.
            if mods(l) != 0
                && self.der(l).0 >= CPTR
                && self.cls(from) == Cls::Scalar
                && self.cls(l) == Cls::Fat
                && !matches!(self.lk_any(self.der(from).1), Lt::Array(..))
                && !self.found_types.iter().any(|x| x.0.token() == tk)
            {
                self.late_types
                    .push(LateType { ty: to, at: LateAt::Cast(tk), from: Some(from) });
                continue;
            }
            if mods(l) == 0
                || self.der(l).0 < CPTR
                || self.cls(from) == Cls::Scalar
                    && self.cls(l) == Cls::Fat
                    && !matches!(self.lk_any(self.der(from).1), Lt::Array(..))
            {
                self.wrong_cast(from, to, tk);
            }
            let ((kf, i), (kt, t)) = (self.der(from), self.der(to));
            let (i, t) = (self.sh(i), self.sh(t));
            if self.is_var(t) {
                self.unify(t, i);
                continue;
            }
            if self.is_var(i) {
                self.unify(i, t);
                continue;
            }
            if kf <= MUTREF && !matches!(self.lk_any(t), Lt::Slice(_)) {
                let Lt::Array(x, _) = self.lk(i) else { continue };
                if !self.unify(i, t) && !self.unify(x, t) {
                    self.wrong_cast(from, to, tk);
                }
                continue;
            }
            let is_wide = self.cls(to) == Cls::Fat || !self.is_thin_raw(to);
            if is_wide
                && kf >= CPTR
                && !self.dynamic(t)
                && !matches!(self.lk_any(i), Lt::Array(..))
                && !self.same_metadata(i, t)
            {
                self.wrong_cast(from, to, self.start_of_cast(tk));
            }
            if mods(i) != 0 || mods(t) != 0 {
                continue;
            }
            if let (Lt::Array(x, _), Lt::Slice(y)) = (self.lk(i), self.lk(t)) {
                if kf == CPTR && kt == MPTR || !self.unify(x, y) {
                    self.wrong_cast(from, to, tk);
                }
            }
        }
        self.poll(true);
    }
    /// No cast of an enum of which a variant with parentheses or braces has a discriminant.
    #[cold]
    pub(super) fn open_enum(&mut self, from: Ty) {
        if let Some(a) = self.adt_of(from) {
            let x = &self.g.adts[a];
            if x.variants.run(x.nvariants).any(|v| self.closed(v.def())) {
                self.bad_cast(from, t::ISIZE);
            }
            if x.int_type().is_some()
                && self
                    .g
                    .variants
                    .slice(x.variants, x.nvariants as usize)
                    .iter()
                    .any(|v| v.kind != Form::Unit && v.tok != 0)
            {
                self.bad_cast(from, t::ISIZE);
            }
        }
    }
    /// What an earlier reading of the body has found this type to be.
    pub(super) fn found_type(&self, at: LateAt) -> Option<Ty> {
        self.found_types.iter().find(|x| x.0 == at).map(|x| x.1)
    }
    /// The casts of `late_cast` whose types are known now, only for what follows from them: in `Box::new(W::new(1)) as
    /// _` the bounds of an impl may tell the other parameters of `W`.
    #[cold]
    #[inline(never)]
    pub(super) fn try_casts(&mut self) {
        for i in 0..self.late_types.len() {
            let LateType { ty, at: LateAt::Cast(at), from: Some(from) } = self.late_types[i] else {
                continue;
            };
            let to = self.norm(ty, false);
            if to.is_local() {
                continue;
            }
            let p = std::mem::replace(&mut self.p, at + 1);
            let x = self.poison(from);
            self.cast(E::new(from, x), to);
            self.p = p;
        }
        self.poll(true);
    }
    fn array_ptr(&mut self, f: Ty, t: Ty) -> bool {
        let f = self.sh(f);
        if mods(f) != 0 {
            return false;
        }
        match self.lk(f) {
            Lt::Array(e, _) => self.unify(e, t),
            _ => false,
        }
    }
    #[cold]
    /// Does a value of type `t` end in a parameter or associated type that may have no size here?
    pub(super) fn lacks_size(&mut self, t: Ty) -> bool {
        let e = self.end_ty(t);
        !self.env_asks_size(e)
    }
    #[cold]
    pub(crate) fn bad_cast(&mut self, f: Ty, t: Ty) -> E {
        self.uncover_for(f, t);
        self.wrong_cast(f, t, self.cast_start())
    }
    /// Where the expression begins whose cast ends at the cursor.
    #[cold]
    fn cast_start(&self) -> u32 {
        let g = self.g;
        let found = (self.p.saturating_sub(256).max(1)..self.p)
            .rev()
            .find(|q| g.tok(*q) == kw(s::AS) || matches!(g.tok(*q).kind(), k::SEMI | k::LC | k::RC | k::EOF));
        match found {
            Some(q) if g.tok(q) == kw(s::AS) => self.cast_operand(crate::attr::start_of(g, q), q),
            _ => self.p - 1,
        }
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
