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
    /// `&{ e }` or `&e.await` for a `&want`: the value of the block has to be a `want`, unless that is not sized.
    #[cold]
    pub(super) fn block_tail(&mut self, want: Ty, e: E) -> E {
        if self.g.tok(self.p - 1).kind() != k::RC && self.g.tok(self.p - 1) != kw(s::AWAIT) {
            return e;
        }
        let (a, b) = (self.sh(want), self.sh(e.ty()));
        if a == b || b == t::NEVER || self.is_var(a) || self.is_var(b) || self.unsized_(a) || self.may_open(a) {
            return e;
        }
        self.coerce(e, a)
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
    /// The right operand of `sign`, which ends at the cursor, must have the type of the left one.
    #[inline]
    pub(super) fn must_as_left(&mut self, left: Ty, right: Ty, sign: u32) {
        if !self.unify(left, right) {
            self.unlike_left(left, right, sign);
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
    /// The branch at the cursor follows others, whose type it must have.
    #[inline]
    pub(super) fn next_branch(&mut self, m: &Merge, at: u32) {
        if (m.any && m.want == Ty::NONE || m.want == t::UNIT) && self.t().kind() == k::LC {
            self.branch = (self.p + self.t().payload(), if m.want == Ty::NONE { at } else { 0 });
        }
    }
    #[inline]
    pub(super) fn coerce(&mut self, e: E, want: Ty) -> E {
        if self.tl_on {
            return self.coerce_said(e, want);
        }
        self.coerce0(e, want)
    }
    #[cold]
    #[inline(never)]
    fn coerce_said(&mut self, e: E, want: Ty) -> E {
        // The same type: only a pointer is lent on.
        if want == Ty::NONE || want == e.ty() && (mods(want) == 0 || self.tl.pend.is_none()) {
            return e;
        }
        if self.sh(e.ty()) == t::NEVER && self.sh(want) != t::NEVER {
            self.tl_ends(t::NEVER);
        }
        // Both may be known better by now than when they were noted: `s.get_unchecked(i)`.
        let same = |x: Ty| x == e.ty() || self.sh(x) == self.sh(e.ty());
        if self.tl.pend.is_some()
            || mods(self.sh(want)) != 0 && self.tl.nodes.get(self.tl.val as usize).is_some_and(|n| same(n.ty))
        {
            // Of `let x;` the first assignment has told the type: the next ones lend a `&mut` on.
            self.tl_coerce(self.sh(want));
        }
        let none = self.tl.pend.is_none();
        let co = std::mem::replace(&mut self.tl.co, true);
        let was = self.tl.pend;
        let val = (self.tl.val, self.tl.val_tk);
        let r = self.coerce0(e, want);
        self.tl.co = co;
        if let (Some(a), Some(b)) = (was, self.tl.pend) {
            if a.tk == b.tk && a.node != b.node {
                let w = self.sh(want);
                if mods(w) != 0 {
                    let m = self.der(w).0;
                    self.tl_relent(m == MUTREF, if m > MUTREF { w } else { Ty::NONE });
                }
            }
        }
        if none && self.tl.pend.is_some_and(|p| self.tl.is_temp(p.node)) {
            let p = self.tl.pend.take();
            self.tl.unsaid(p);
        }
        // `&st` as a `&dyn Fn(&u8)`: neither the fn nor the pointer has lifetimes, but what it takes is asked for.
        let (w, f) = (self.sh(want), self.sh(e.ty()));
        if mods(w) != 0 && mods(f) != 0 {
            let (to, of) = (self.sh(self.der(w).1), self.sh(self.der(f).1));
            if let (Lt::FnDef(f, a), Lt::Dyn(..)) = (self.lk_any(of), self.lk_any(to)) {
                if self.life_slots(to) > 1 {
                    let (_, p, gives) = self.callable(of).unwrap();
                    let types = self.elems(p);
                    self.tl_reified(f, a, &types, gives, to);
                    self.tl.val = NONE;
                }
            }
        }
        // By which steps it became the other type is for regions.rs. But a fn item had no value before.
        if none && self.tl.pend.is_none() && !self.tl.is_reified() {
            (self.tl.val, self.tl.val_tk) = val;
        }
        r
    }
    fn coerce0(&mut self, e: E, want: Ty) -> E {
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
        // `fn(&u8)` as a `fn(&'static u8)`: these are the same to `unify`, but not to regions.rs.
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
    /// A value that something of any type is made of: `!` becomes a type of which nothing is known yet.
    #[inline]
    pub(super) fn given(&mut self, e: E) -> E {
        if self.sh(e.ty()) == t::NEVER {
            let v = self.newvar(false);
            return self.coerce(e, v);
        }
        e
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
    /// The operand of a `-` or `!` that ends here is of type `t`: if nothing says which, a `?` (a `match`, for rustc)
    /// is of the type that is wanted.
    pub(super) fn as_wanted(&mut self, t: Ty, want: Ty) {
        if t.is_local()
            && want != Ty::NONE
            && self.is_var(t)
            && self.g.tok(self.p - 1) == odd::QUEST
            && !self.is_var(want)
        {
            self.unify(t, want);
        }
    }
    /// The loop with the pattern at `pat` goes over a range of values of type `ty`, which cannot be counted: `e` says
    /// that in other words.
    #[cold]
    pub(super) fn no_steps(&mut self, ty: Ty, pat: u32, e: CompileError) -> ! {
        let g = self.g;
        let is_step = |t: &&TraitId| g.name(g.traits[**t].name) == "Step" && g.in_lib(g.traits[**t].module);
        let Some(step) = g.all(&g.traits).collect::<Vec<_>>().iter().find(is_step).copied() else {
            e.raise()
        };
        let mut e = guard(|| self.unproved(step, ty, Written::at(pat))).err().unwrap_or(e);
        let end = guard(|| g.skip_alts(pat)).unwrap_or(pat);
        let is_closed = (end..self.p + 64)
            .find(|q| matches!(g.tok(*q).kind(), k::LC | k::EOF) || matches!(g.tok(*q), k::DOT2 | k::DOT2EQ))
            .is_some_and(|q| g.tok(q) == k::DOT2EQ);
        let range = if is_closed { "RangeInclusive" } else { "Range" };
        for of in ["Iterator", "IntoIterator"] {
            let me = self.tn(ty);
            e = e.note(format!("required for `std::ops::{range}<{me}>` to implement `{of}`"));
        }
        e.raise()
    }
    /// Does the operator `o` take no value of type `ty`, as a `char`?
    #[inline]
    pub(super) fn operand_is_no_number(&self, ty: Ty, o: u8) -> bool {
        let ty = self.sh(ty);
        ty == t::CHAR || mods(ty) != 0 || ty == t::BOOL && !matches!(o, op::AND | op::OR | op::XOR)
    }
    /// `fl`: a float will do too. Is it `f16`?
    pub(super) fn need_num(&mut self, t: Ty, fl: bool) -> bool {
        let t = self.sh(t);
        if is_int(t) || t.is_local() && mods(t) == 0 && matches!(self.lt.at(t.local_number() as usize), Lt::IntVar) {
            return false;
        }
        if fl && self.is_flo(t) {
            return t == t::F16;
        }
        let before = self.g.tok(self.p.max(2) - 2);
        let is_binary = crate::spans::ends_operand(self.g.tok(self.p.max(3) - 3));
        if matches!(before.kind(), k::BANG | k::MINUS) && !is_binary {
            self.no_unary(t, self.p - 1);
        }
        let m = format!(
            "this operator takes {}, and has no implementation for `{}`",
            if fl { "numbers" } else { "integers" },
            self.tn(t)
        );
        self.err(m)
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
        while rk(l) == TMP && self.b.insts[ri(l)].op == op::NEG {
            l = self.b.insts[ri(l)].a;
        }
        if from.is_local() && rk(l) == TMP && self.b.insts[ri(l)].op == op::FCONST && self.is_flo(to) {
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
    /// The literal at `tk` is infinite as a `ty`.
    #[cold]
    fn no_float(&self, ty: Ty, tk: u32) {
        let ty = if ty.is_local() { t::F64 } else { ty };
        if self.judged(tk) {
            denied::found(
                self.g,
                tk,
                crate::lint::l::overflowing_literals,
                format!("literal out of range for `{}`", self.g.tyname(ty)),
            );
        }
    }
    pub(super) fn float(&mut self, want: Ty, tk: u32, sym: u32) -> E {
        let Some((s, suf)) = float_lit(self.g.lit(sym), 0) else {
            fail(tk, "invalid suffix for float literal")
        };
        if suf.wrapping_sub(s::F16) < 2 {
            self.g.needs(
                tk,
                if suf == s::F16 {
                    crate::mac::FF16
                } else {
                    crate::mac::FF128
                },
            );
        }
        let ty = if suf != 0 {
            t::F32.nth(suf - s::F32)
        } else if want != Ty::NONE && self.is_flo(want) {
            self.sh(want)
        } else if let Some(to) = if matches!(self.t().kind(), k::RP | k::NTC | k::RC) || self.t() == kw(s::AS) {
            self.cast_around(tk).filter(|t| is_float(*t))
        } else {
            None
        } {
            to
        } else if self.lt.len() as u32 == self.wnext {
            self.forced()
        } else {
            self.newlt(Lt::FloatVar)
        };
        if is_soft(ty) {
            let v = soft::parse(&s, if ty == t::F16 { soft::HALF } else { soft::QUAD });
            if v == if ty == t::F16 { 0x7c00 } else { 0x7fff << 112 } {
                self.no_float(ty, tk);
            }
            return if ty == t::F16 {
                let v = self.imm(v as i64);
                E::new(ty, S(v))
            } else {
                self.wlit(ty, v)
            };
        }
        let (a, b) = (s.parse::<f64>().unwrap().to_bits() as i64, s.parse::<f32>().unwrap().to_bits() as i64);
        if b == f32::INFINITY.to_bits() as i64 && (ty == t::F32 || a == f64::INFINITY.to_bits() as i64) {
            self.no_float(ty, tk);
        }
        if !ty.is_local() {
            return E::new(ty, S(self.imm(if ty == t::F32 { b } else { a })));
        }
        let (a, b) = (self.imm(a), self.imm(b));
        E::new(ty, S(self.raw(op::FCONST, Mode::NONE, ty, a, b)))
    }
    /// The type is written at `q`.
    #[cold]
    pub(super) fn cast_said(&mut self, e: E, to: Ty, q: u32) -> E {
        let named = self.tl_named(q);
        if self.tl_on {
            self.tl_clo_told();
        }
        let from = self.sh(e.ty());
        let lent = mods(from) != 0 && self.der(from).0 <= MUTREF;
        let r = if !to.is_prim() && e.ty().is_local() {
            self.cast_open(e, to)
        } else {
            self.cast(e, to)
        };
        self.tl_cast(to, named, lent);
        r
    }
    pub(super) fn cast(&mut self, e: E, to: Ty) -> E {
        if self.tl_on {
            self.tl_coerce(to);
            self.tl_value(e.ty());
        }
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
                    while rk(l) == TMP && matches!(self.b.insts[ri(l)].op, op::NEG | op::NOT) {
                        l = self.b.insts[ri(l)].a;
                    }
                    if rk(l) == TMP {
                        let i = self.b.insts[ri(l)];
                        if i.op == op::CAST && i.b == t::I64.bits() && self.b.cval(i.a).is_some() {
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
                    while rk(l) == TMP && matches!(self.b.insts[ri(l)].op, op::NEG | op::NOT) {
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
    /// Is `ty` a `&_` of which nothing is known, not even that it is a number? As the left operand of an operator the
    /// right one may tell more.
    pub(super) fn refers_to_open(&mut self, ty: Ty) -> bool {
        let ty = self.sh(ty);
        if mods(ty) == 0 || !self.on() {
            return false;
        }
        let (kind, of) = self.der(ty);
        let of = self.sh(of);
        kind <= MUTREF && self.is_var(of) && !self.learn(of)
    }
    /// `&a.into() - &b`: the left operand `l`, a `&_`, of the operator `tk`. If a single impl or bound is for the type
    /// of the right one, that tells what it is.
    #[cold]
    pub(super) fn told_by_right(&mut self, tk: u32, l: E, right: Ty) -> E {
        let sides = self.tuple(&[l.ty(), right]);
        let tr = self.trait_of_operator(tk);
        self.fuel = FUEL;
        let only = match self.select(tr, sides, 0) {
            Pick::Impl(i, gv) => Some(self.inst(self.g.timpls[i].args, gv)),
            Pick::Env(i) => Some(self.env[i].args),
            _ => None,
        };
        if let Some(only) = only {
            self.unify(sides, only);
        }
        self.known_ref(l)
    }
    /// The left operand of an operator is `&_`, of which the rest of the body tells more. Only of numbers can that be
    /// used, so it is taken for one here.
    #[cold]
    pub(super) fn known_ref(&mut self, e: E) -> E {
        let (kd, i) = self.der(self.sh(e.ty()));
        if kd > MUTREF || !self.on() || !self.is_var(i) || self.learn(i) {
            return e;
        }
        let e = self.rv(e);
        let e = self.deref(e);
        self.rv(e)
    }
    /// `cast` of what has numbers of an open type in it, `Box::new(300) as Box<dyn A>` or `&x as &dyn A`: rustc looks
    /// at casts when all else is known and these are `i32` and `f64` if nothing said more. So the cast gets variables
    /// of its own for them, which must turn out to be the same.
    #[cold]
    #[inline(never)]
    pub(super) fn cast_open(&mut self, e: E, to: Ty) -> E {
        let mut l = vec![];
        if !matches!(self.lk_any(e.ty()), Lt::Array(..)) {
            self.numbers_in(e.ty(), &mut l);
        }
        let at = |v: Ty| v.local_number() as usize;
        let old: Vec<Lt> = l.iter().map(|v| self.lt.at(at(*v))).collect();
        for (v, o) in l.iter().zip(&old) {
            let n = self.newvar(true);
            self.lt.set(at(n), *o);
            self.lt.set(at(*v), Lt::Link(n));
            self.room.numeq.push((*v, n, self.room.p - 1, (e.ty(), to)));
        }
        let r = self.cast(e, to);
        for (v, o) in l.iter().zip(&old) {
            self.lt.set(at(*v), *o);
        }
        r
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
    /// The variables for numbers in the type `t`.
    fn numbers_in(&self, t: Ty, l: &mut Vec<Ty>) {
        let t = self.sh(t);
        let t = if mods(t) != 0 { self.sh(t.base()) } else { t };
        if t == Ty::NONE || !t.is_local() {
            return;
        }
        if mods(t) != 0 {
            return self.numbers_in(t, l);
        }
        match self.lk(t) {
            Lt::IntVar | Lt::FloatVar => {
                if !l.contains(&t) {
                    l.push(t)
                }
            }
            Lt::Array(e, _)
            | Lt::Slice(e)
            | Lt::FnDef(_, e)
            | Lt::FnPtr(e, _)
            | Lt::Ptr(e)
            | Lt::Opq(_, e)
            | Lt::Dyn(_, e, _) => self.numbers_in(e, l),
            Lt::Tuple(s) | Lt::App(_, s) => {
                for i in 0..s.len() {
                    self.numbers_in(self.telem(s, i), l);
                }
            }
            _ => {}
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
            if (x.variants..x.variants + x.nvariants).any(|v| self.closed(mkdef(d::VARIANT, v))) {
                self.bad_cast(from, t::ISIZE);
            }
            if x.repr >> crate::attr::INT != 0
                && self
                    .g
                    .variants
                    .slice(x.variants as usize, x.nvariants as usize)
                    .iter()
                    .any(|v| v.kind != Form::Unit && v.tok != 0)
            {
                self.bad_cast(from, t::ISIZE);
            }
        }
    }
    /// `e as T` where `T` has a `_`: what is around it says more, if the cast is all there is, or else `e` does.
    #[cold]
    pub(super) fn open_cast(&mut self, e: E, ty: Ty, want: Ty, min: u8) -> E {
        let alone = self.t() != kw(s::AS) && (self.t() >= 64 || PREC[self.t() as usize] < min.max(1));
        if !self.is_var(ty) {
            // `*const _`
            if mods(ty) != 0 {
                let (k, i) = self.der(ty);
                if self.is_var(i) {
                    // `p as *mut _` that has turned out to be a `*mut dyn Trait`: `settle_anys`.
                    if let Some(to) = self.found_type(LateAt::Cast(self.p - 1)) {
                        self.unify(ty, to);
                        return self.cast(e, ty);
                    }
                    let w = if want == Ty::NONE { want } else { self.sh(want) };
                    if w != Ty::NONE
                        && mods(w) != 0
                        && self.der(w).0 == k
                        && !self.is_var(self.der(w).1)
                        && !self.is_open_ptr(w)
                        && alone
                    {
                        self.hinted += 1;
                        self.unify(ty, w);
                    }
                    // `null() as *const _`: perhaps nothing else tells what the first pointer is to, and it does not
                    // matter.
                    let f = self.sh(e.ty());
                    if mods(f) != 0 {
                        let (j, f1) = self.der(f);
                        if j >= CPTR && self.is_var(f1) && !self.is_told_by_cast(f1) {
                            self.divs.push(f1);
                        }
                        // A `*mut [u8]` may become a `*mut [MaybeUninit<u8>]`.
                        if k >= CPTR && j >= CPTR && self.is_var(i) && !self.is_open_ptr(f) && self.cls(f) == Cls::Fat {
                            return self.late_cast(e, ty);
                        }
                        // `r as &_`: perhaps a `&dyn Trait`, as rustc looks at casts last.
                        if k < CPTR && j == k && self.is_var(i) && !self.is_var(f1) {
                            return self.late_cast(e, ty);
                        }
                    }
                }
            }
            if self.tl_on {
                self.tl_clo_told();
            }
            // `Box::new(f) as Box<_>`: perhaps a `Box<dyn Trait>`.
            let from = self.sh(e.ty());
            if mods(ty) == 0 && mods(from) == 0 && self.open_box(ty, from) {
                let w = if want == Ty::NONE || !alone {
                    Ty::NONE
                } else {
                    self.sh(want)
                };
                if w != Ty::NONE && !self.open_box(w, from) && self.same_adt(w, from) {
                    self.hinted += 1;
                    self.unify(ty, w);
                    return self.cast(e, ty);
                }
                return self.late_cast(e, ty);
            }
            return self.cast(e, ty);
        }
        let want = if want != Ty::NONE && self.is_var(want) {
            match self.hint(want, 0) {
                Ty::NONE => want,
                w => w,
            }
        } else {
            want
        };
        // A number, of a type that is still open.
        let num = want != Ty::NONE && alone && {
            let w = self.sh(want);
            mods(w) == 0 && matches!(self.lk_any(w), Lt::IntVar)
        };
        if num {
            self.unify(ty, want);
            if self.sh(e.ty()) == t::CHAR {
                self.room.later.push((ty, self.room.p - 1, 2));
                let r = self.s(e);
                return E::new(ty, S(self.e1(op::CAST, ty, r, t::CHAR.bits())));
            }
        }
        let want = if num { Ty::NONE } else { want };
        let mut from = self.sh(e.ty());
        // A literal: nothing else can tell its type.
        if let (S(r), true) = (e.v(), from.is_local() && matches!(self.lk_any(from), Lt::IntVar)) {
            if self.lit(r).is_some_and(|v| v as i32 as i64 == v) {
                self.unify(from, t::I32);
                from = t::I32;
            }
        }
        if want != Ty::NONE && !self.is_var(want) && alone {
            self.hinted += 1;
            self.unify(ty, want);
            // `*mut T` for a `*mut [u8]`: which of the pointers with a length it is comes later.
            let to = self.sh(want);
            let open = mods(to) != 0
                && self.is_var(self.der(to).1)
                && mods(from) != 0
                && self.der(from).0 >= CPTR
                && self.cls(from) == Cls::Fat;
            return if open {
                self.late_cast(e, ty)
            } else if self.tl_on {
                self.cast_said(e, ty, self.p)
            } else {
                self.cast(e, ty)
            };
        }
        // A thin raw pointer may become another one, or a number.
        let raw =
            mods(from) != 0 && self.der(from).0 >= CPTR && !self.is_open_ptr(from) && self.cls(from) == Cls::Scalar;
        let fat = mods(from) != 0 && self.der(from).0 >= CPTR && self.cls(from) == Cls::Fat;
        // `|v| v as _`: neither is known yet.
        if self.is_var(from) {
            return if matches!(self.lk_any(from), Lt::IntVar | Lt::FloatVar) {
                self.cast(e, ty)
            } else {
                self.late_cast(e, ty)
            };
        }
        // `&x as _` may be a `&dyn Trait`.
        if mods(from) != 0 && !raw && !fat {
            return self.late_cast(e, ty);
        }
        // What is done with it later on tells the number that it is.
        if !(raw || is_int(from) && !is_wide(from) || is_float(from) && !is_soft(from) || from == t::BOOL) {
            return self.late_cast(e, ty);
        }
        self.narrow_(ty);
        if raw {
            self.room.anys.push((from, ty, self.room.p - 1));
        } else {
            self.room.later.push((ty, self.room.p - 1, 2 + (from != t::BOOL) as u8));
        }
        let r = self.s(e);
        E::new(ty, S(self.e1(op::CAST, ty, r, from.bits())))
    }
    fn same_adt(&self, a: Ty, b: Ty) -> bool {
        mods(a) == 0
            && mods(b) == 0
            && matches!((self.lk_any(a), self.lk_any(b)), (Lt::App(a, ..), Lt::App(b, ..)) if a == b)
    }
    /// Is `t` a `Box<_>`, or the like, or `Rc<RefCell<_>>`, and `from` another one?
    #[cold]
    fn open_box(&self, t: Ty, from: Ty) -> bool {
        self.same_adt(t, from)
            && matches!(self.lk_any(t), Lt::App(_, l)
                if !l.is_empty()
                    && { let x = self.telem(l, 0); self.is_var(x) || x.is_local() && self.is_var(self.end_var(x)) })
    }
    /// `e as _`, where only what comes later says what is wanted: a fn pointer, or a `Box<dyn Trait>`. The first
    /// reading of the body finds that out, see `late_fat`.
    #[cold]
    pub(super) fn late_cast(&mut self, e: E, ty: Ty) -> E {
        let (at, from) = (self.p - 1, self.sh(e.ty()));
        if let Some(to) = self.found_type(LateAt::Cast(at)) {
            self.unify(ty, to);
            return self.cast(e, ty);
        }
        let to = self.sh(ty);
        self.late_types
            .push(LateType { ty: to, at: LateAt::Cast(at), from: Some(from) });
        let x = self.poison(ty);
        E::new(ty, x)
    }
    /// Is `r as &dyn Trait` a cast of a reference to something of which nothing is known yet? It says nothing of that.
    #[cold]
    pub(super) fn untold_object(&mut self, from: Ty, to: Ty) -> bool {
        let (f, t) = (self.sh(from), self.sh(to));
        if mods(f) == 0 || mods(t) == 0 || self.der(f).0 > MUTREF {
            return false;
        }
        let (i, d) = (self.sh(self.der(f).1), self.sh(self.der(t).1));
        mods(d) == 0
            && matches!(self.lk_any(d), Lt::Dyn(..))
            && self.is_var(i)
            && !self.learn(i)
            && matches!(self.lk_any(i), Lt::Var)
    }
    /// Such a cast: the body is read once more with what the rest of it tells, as for `late_cast`.
    #[cold]
    pub(super) fn late_cast_of(&mut self, e: E, ty: Ty) -> E {
        let (at, i) = (self.p - 1, self.sh(self.der(self.sh(e.ty())).1));
        if let Some(is) = self.found_type(LateAt::CastFrom(at)) {
            self.unify(i, is);
            return self.cast(e, ty);
        }
        self.late_types.push(LateType { ty: i, at: LateAt::CastFrom(at), from: None });
        let x = self.poison(ty);
        E::new(ty, x)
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
    /// Is the expression at `q`, which never ends, one with blocks whose value is that of an expression in them? Its
    /// type is open then, not `!`.
    #[cold]
    pub(super) fn yields(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::LP {
            q += 1;
        }
        let t = self.g.tok(q);
        if t.kind() == k::LIFE {
            return true;
        }
        if matches!(t, x if x == kw(s::IF) || x == kw(s::MATCH)) {
            return true;
        }
        // `panic!()` was a block before 2021.
        if t.kind() == k::MACID
            && !self.g.syms.strict
            && self.g.name(t.payload()) == "panic"
            && self.g.tok(q + 2).payload() == 1
        {
            return true;
        }
        let lp = t == kw(s::LOOP);
        if lp || t == kw(s::UNSAFE) {
            q += 1;
        }
        let end = q + self.g.tok(q).payload();
        self.g.tok(q).kind() == k::LC
            && if lp {
                (q..end).any(|q| self.g.tok(q) == kw(s::BREAK))
            } else {
                self.g.tok(end - 1) != k::SEMI && end - 1 != q
            }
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
    /// Destination and expected type for the next arm of a merge.
    pub(super) fn mw(&self, m: &Merge) -> (Ty, Dst) {
        // Values that go to locals get no place: an arm whose own type is still open would write there, and nobody
        // would read it.
        let t = if m.want != Ty::NONE { m.want } else { m.ty };
        let dst = if m.mem || !m.any && m.want == Ty::NONE || self.cls(t) == Cls::Agg {
            m.dst
        } else {
            ND
        };
        if !m.any || m.want != Ty::NONE {
            return (m.hint, dst);
        }
        if m.code && self.other_code() {
            return (Ty::NONE, dst);
        }
        // Only if there is nothing in the type of the one before that would be converted: rustc does not tell it.
        let t = self.sh(m.ty);
        if mods(t) == 0 && (t.is_prim() || self.is_var(t)) {
            return (m.ty, dst);
        }
        // What still has to be converted is not made in the place of the result.
        (m.hint, if mods(t) == 0 && self.of_unsized(t) { ND } else { dst })
    }
    /// Is there a type without a size among the arguments of the struct `t`, as in `Pin<Box<dyn Tr>>`?
    fn of_unsized(&self, t: Ty) -> bool {
        let t = self.sh(t);
        if mods(t) != 0 {
            return false;
        }
        self.unsized_(t)
            || if let Lt::App(_, s) = self.lk(t) {
                (0..s.len()).any(|i| self.of_unsized(self.telem(s, i)))
            } else {
                false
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
