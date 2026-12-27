//! Types that are not known yet: variables, what they turn out to be, and how that is undone. It knows types but no
//! traits, and makes no code.
use super::*;

impl<'g> Fx<'g> {
    // ------------------------------------------------------------ inference
    pub(super) fn newvar(&mut self, int: bool) -> Ty {
        // One of a trial goes again, and has the number of a later one.
        if self.lt.len() as u32 == self.wnext && !self.trying {
            return self.forced();
        }
        self.lt.push(if int { Lt::IntVar } else { Lt::Var });
        Ty::local(self.lt.len() as u32 - 1)
    }
    pub(super) fn remod(&self, base: Ty, ms: u32) -> Ty {
        let mut b = base;
        if ms & 7 != 0 {
            b = self.ptr_to(b, ms & 7);
        }
        if ms >> 3 != 0 {
            b = self.ptr_to(b, ms >> 3);
        }
        b
    }
    /// `G::ptr_to`, also for local types.
    #[inline]
    pub(super) fn ptr_to(&self, t: Ty, m: u32) -> Ty {
        if !t.is_local() || mods(t) >> 3 == 0 {
            self.g.ptr_to(t, m)
        } else {
            self.ptr_deep(t).with_pointer(m)
        }
    }
    #[cold]
    fn ptr_deep(&self, t: Ty) -> Ty {
        let mut l = self.ltps.borrow_mut();
        // The list may have been cut since.
        l.retain(|x| matches!(self.lt.get(x.local_number() as usize), Some(Lt::Ptr(_))));
        if let Some(x) = l
            .iter()
            .find(|x| matches!(self.lt[x.local_number() as usize], Lt::Ptr(u) if u == t))
        {
            return *x;
        }
        // SAFETY: no reference into the list is alive.
        let v = unsafe { &mut *self.lt.0.get() };
        v.push(Lt::Ptr(t));
        l.push(Ty::local(v.len() as u32 - 1));
        *l.last().unwrap()
    }
    /// `G::deref`, also for local types.
    #[inline]
    pub(super) fn der(&self, t: Ty) -> (u32, Ty) {
        if t.is_local() && mods(t) >> 3 == 0 {
            if let Lt::Ptr(i) = self.lt[t.local_number() as usize] {
                return (mods(t), i);
            }
        }
        self.g.deref(t)
    }
    /// Follows variable links at the head of the type.
    #[inline]
    pub(crate) fn sh(&self, mut t: Ty) -> Ty {
        while t.is_local() && t != Ty::NONE {
            match self.lt[t.local_number() as usize] {
                Lt::Link(u) => t = if mods(t) == 0 { u } else { self.remod(u, mods(t)) },
                _ => break,
            }
        }
        t
    }
    /// Fully resolved form: global if everything inside is known, otherwise as resolved as possible.
    #[inline]
    pub(crate) fn norm(&self, t: Ty, dflt: bool) -> Ty {
        if !t.is_local() {
            t
        } else {
            self.norm_local(t, dflt)
        }
    }
    fn norm_local(&self, t: Ty, dflt: bool) -> Ty {
        let t = self.sh(t);
        if !t.is_local() || t == Ty::NONE {
            return t;
        }
        let r = match self.lt[t.local_number() as usize] {
            Lt::IntVar if dflt => t::I32,
            Lt::FloatVar if dflt => t::F64,
            Lt::Ptr(e) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                e
            }
            Lt::Array(e, n) => {
                let (e, n) = (self.norm(e, dflt), self.ln(n));
                if e.is_local() || Self::ln_open(n) {
                    return t;
                }
                self.intern(Tk::Array(e, n))
            }
            Lt::Slice(e) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                self.intern(Tk::Slice(e))
            }
            Lt::FnDef(f, e) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                self.intern(Tk::FnDef(f, e))
            }
            Lt::FnPtr(e, m) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                self.intern(Tk::FnPtr(e, self.mark_now(t, e, m, NONE)))
            }
            Lt::Dyn(d, e, m) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                self.intern(Tk::Dyn(d, e, self.mark_now(t, e, m, d)))
            }
            Lt::Opq(i, e) => {
                let e = self.norm(e, dflt);
                if e.is_local() {
                    return t;
                }
                self.intern(Tk::Proj(i, e))
            }
            Lt::App(d, a) => {
                let mut l = Few::new();
                for x in self.telems(a) {
                    let x = self.norm(x, dflt);
                    if x.is_local() {
                        return t;
                    }
                    l.push(x);
                }
                self.intern_app(d, &l)
            }
            Lt::Tuple(a) => {
                let mut l = Few::new();
                for x in self.telems(a) {
                    let x = self.norm(x, dflt);
                    if x.is_local() {
                        return t;
                    }
                    l.push(x);
                }
                self.intern_tuple(&l)
            }
            _ => return t,
        };
        self.remod(r, mods(t))
    }
    pub(super) fn deref_ty(&self, t: Ty) -> (u32, Ty) {
        let t = self.sh(t);
        if mods(t) == 0 {
            return (0, t);
        }
        let (k, i) = self.der(t);
        (k, self.sh(i))
    }
    pub(super) fn unify(&mut self, a: Ty, b: Ty) -> bool {
        let (a, b) = (self.sh(a), self.sh(b));
        if a == b {
            return true;
        }
        if self.hides {
            if let Some(r) = self.own_opaque(a, b) {
                return r;
            }
        }
        if !Ty::any_local([a, b]) {
            return !a.is_prim() && !b.is_prim() && !self.exact && self.g.but_marks(a, b);
        }
        if mods(a) != 0 && mods(b) != 0 {
            let (ka, ia) = self.der(a);
            let (kb, ib) = self.der(b);
            return ka == kb && self.unify(ia, ib);
        }
        let var = |s: &Self, x: Ty| {
            if x.is_local() && mods(x) == 0 {
                match s.lt[x.local_number() as usize] {
                    Lt::IntVar => 1,
                    Lt::Var => 2,
                    Lt::FloatVar => 3,
                    _ => 0,
                }
            } else {
                0
            }
        };
        let (va, vb) = (var(self, a), var(self, b));
        // The newer variable leads to the older one. The other way round the type of a `match` with a thousand arms,
        // each a number of its own, would be behind a thousand variables.
        let (a, b) = if va != 0 && va == vb && a < b { (b, a) } else { (a, b) };
        // A type cannot hold itself.
        if (va == 2 && vb == 0 && b.is_local() && self.occurs(a, b))
            || (vb == 2 && va == 0 && a.is_local() && self.occurs(b, a))
        {
            return false;
        }
        if (is_odd(b) || !self.narrow.is_empty()) && va != 0 {
            self.relink(a, b, va);
        }
        if va == 2 || (va == 1 && (vb == 1 || is_int(b))) || (va == 3 && (vb == 3 || is_float(b))) {
            self.link(a, b);
            return true;
        }
        if (is_odd(a) || !self.narrow.is_empty()) && vb != 0 {
            self.relink(b, a, vb);
        }
        if vb == 2 || (vb == 1 && is_int(a)) || (vb == 3 && is_float(a)) {
            self.link(b, a);
            return true;
        }
        if va | vb != 0 || mods(a) != 0 || mods(b) != 0 {
            return false;
        }
        match (self.lk(a), self.lk(b)) {
            (Lt::Array(x, n), Lt::Array(y, m)) => self.same_len(n, m) && self.unify(x, y),
            (Lt::Slice(x), Lt::Slice(y)) => self.unify(x, y),
            (Lt::FnPtr(x, m), Lt::FnPtr(y, n)) => {
                (m == n || !self.exact || self.marks_agree((a, x, m), (b, y, n))) && self.unify(x, y)
            }
            (Lt::FnDef(f, x), Lt::FnDef(g, y)) => f == g && self.unify(x, y),
            (Lt::Opq(f, x), Lt::Opq(g, y)) => f == g && self.unify(x, y),
            (Lt::Dyn(f, x, _), Lt::Dyn(g, y, _)) => f == g && self.unify(x, y),
            (Lt::App(d, x), Lt::App(e, y)) => {
                d == e
                    && (0..x.len()).all(|i| {
                        let (p, q) = (self.telem(x, i), self.telem(y, i));
                        self.unify(p, q)
                    })
            }
            (Lt::Tuple(x), Lt::Tuple(y)) => {
                x.len() == y.len()
                    && (0..x.len()).all(|i| {
                        let (p, q) = (self.telem(x, i), self.telem(y, i));
                        self.unify(p, q)
                    })
            }
            _ => false,
        }
    }
    /// Is variable `v` within `t`?
    pub(super) fn occurs(&self, v: Ty, t: Ty) -> bool {
        let mut t = self.sh(t);
        while mods(t) != 0 {
            t = self.deref_ty(t).1;
        }
        if !t.is_local() || t == Ty::NONE {
            return false;
        }
        match self.lk(t) {
            Lt::Array(e, _) | Lt::Slice(e) | Lt::FnDef(_, e) | Lt::FnPtr(e, _) | Lt::Opq(_, e) | Lt::Dyn(_, e, _) => {
                self.occurs(v, e)
            }
            Lt::App(_, s) | Lt::Tuple(s) => self.telems(s).any(|x| self.occurs(v, x)),
            _ => t == v,
        }
    }
    #[inline]
    pub(super) fn telem(&self, l: Elems, i: u32) -> Ty {
        debug_assert!(i < l.len());
        match l.as_own() {
            Some(start) => self.ltl[(start + i) as usize],
            None => self.g.tylist[(l.start + i) as usize],
        }
    }
    /// All of them.
    pub(super) fn telems(&self, l: Elems) -> impl Iterator<Item = Ty> + '_ {
        (0..l.len()).map(move |i| self.telem(l, i))
    }
    /// Structural view of a (head-resolved, non-pointer) type.
    pub(super) fn lk(&self, t: Ty) -> Lt {
        if t.is_local() {
            return match self.lt[t.local_number() as usize] {
                Lt::Array(e, n) if n.ty().is_some() => Lt::Array(e, self.ln(n)),
                l => l,
            };
        }
        match self.g.tys[t] {
            Tk::Array(e, n) => Lt::Array(e, n),
            Tk::Tuple(a) => Lt::Tuple(Elems::of(a)),
            Tk::Slice(e) => Lt::Slice(e),
            Tk::App(d, a) => Lt::App(d, Elems::of(a)),
            Tk::FnDef(f, e) => Lt::FnDef(f, e),
            Tk::FnPtr(e, m) => Lt::FnPtr(e, m),
            Tk::Dyn(d, e, m) => Lt::Dyn(d, e, m),
            Tk::Proj(i, e) if self.g.opaque(i) || self.g.atys[i].np != 0 => Lt::Opq(i, e),
            _ => Lt::Link(t),
        }
    }
    /// Fully known and free of generic parameters, so its layout can be computed now.
    #[inline]
    pub(crate) fn conc(&self, t: Ty) -> bool {
        !t.is_local() && self.g.plain(t)
    }
    pub(crate) fn is_var(&self, t: Ty) -> bool {
        let t = self.sh(t);
        t != Ty::NONE && t.is_local() && mods(t) == 0 && matches!(self.lt[t.local_number() as usize], Lt::Var)
    }
    /// A bare generic parameter: a value whose register class only the instance knows. Kept in memory.
    /// So is an associated type of one.
    pub(super) fn is_param(&self, t: Ty) -> bool {
        let t = self.sh(t);
        t.is_param()
            || t.is_row() && self.g.hasj(t) && matches!(self.g.itself(t), Some(Tk::Proj(..)))
            || t.is_local()
                && mods(t) == 0
                && t != Ty::NONE
                && matches!(self.lt[t.local_number() as usize], Lt::Opq(..))
    }
    /// The register class of a value of this type is not known yet: a parameter, or a variable that a later statement
    /// may fix. Such values live in memory. Reading one after its type became known loads it (`pre`).
    #[inline]
    pub(super) fn is_open(&self, t: Ty) -> bool {
        (t.is_local() || self.gener) && (self.is_param(t) || self.is_var(t) || self.gener && self.is_open_ptr(t))
    }
    /// As what a value travels whose class is `Agg`: `t` if by address, `NONE` if the instance says that. `G::inner`
    /// with what is known here.
    pub(super) fn moves(&self, t: Ty) -> Ty {
        if self.is_open(t) {
            return Ty::NONE;
        }
        let t = self.sh(t);
        let a = if mods(t) != 0 || t.is_prim() {
            return t;
        } else if t.is_local() {
            let Lt::App(a, ..) = self.lt[t.local_number() as usize] else {
                return t;
            };
            a
        } else {
            let (Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..)) = self.g.tys[t] else {
                return t;
            };
            a
        };
        if self.g.adts[a].thin == Thin::No || !t.is_local() && self.g.own_inner(t) {
            return t;
        }
        // It may be known by now.
        let t1 = if t.is_local() { self.norm(t, false) } else { t };
        if t1.is_local() || !self.g.plain(t1) {
            return Ty::NONE;
        }
        let a = self.g.inner(t1);
        if self.g.by_addr(a) {
            t
        } else {
            a
        }
    }
    /// Does it travel in another way than by address, or may it?
    #[inline]
    pub(super) fn regs(&self, t: Ty) -> bool {
        self.moves(t) != self.sh(t)
    }
    pub(super) fn is_fat(&self, t: Ty) -> bool {
        if !t.is_local() {
            return self.g.is_fat(t);
        }
        if mods(t) >> 3 != 0 {
            return false;
        }
        let b = self.sh(t.base());
        mods(b) == 0 && self.no_len(b)
    }
    /// Is the pointee `b` something without a size? What it is may be found later: see `late_var`.
    fn no_len(&self, b: Ty) -> bool {
        if !b.is_local() {
            return self.g.no_size(b);
        }
        match self.lt[b.local_number() as usize] {
            Lt::Slice(_) | Lt::Dyn(..) => true,
            Lt::Var => self.late_var(b.local_number(), false),
            // Its arguments are not known yet, and it may be one of these.
            Lt::Opq(it, _) if self.g.may_lack_opaque(it) => self.late_var(b.local_number(), false),
            Lt::App(d, ..) if self.g.adts[d].tail != t::UNIT => {
                let e = self.end_var(b);
                mods(e) == 0 && e != t::UNIT && (!e.is_local() && self.g.no_size(e) || e.is_local() && self.no_len(e))
            }
            _ => false,
        }
    }
    /// Are pointers to what variable `v` will stand for fat, or (`open`) of open class? The first reading of a body
    /// says no, see `late_fat`.
    #[cold]
    fn late_var(&self, v: u32, open: bool) -> bool {
        let mut l = self.asked.borrow_mut();
        if l.last() != Some(&(v, false)) {
            l.push((v, false));
        }
        self.fatv.contains(&(v, open))
    }
    /// Does a closure that uses up a value of type `t`, not known enough yet to tell, move it? The first reading of a
    /// body says no, see `late_fat`.
    #[cold]
    pub(crate) fn late_move(&self, t: Ty) -> bool {
        let t = self.sh(t).local_number();
        self.asked.borrow_mut().push((t, true));
        self.movev.contains(&t)
    }
    /// Is it a pointer that is thin or fat by instance?
    #[inline]
    pub(crate) fn is_open_ptr(&self, t: Ty) -> bool {
        self.wide && self.open_ptr(t)
    }
    #[inline(never)]
    fn open_ptr(&self, t: Ty) -> bool {
        let t = self.sh(t);
        if mods(t) == 0 || mods(t) >> 3 != 0 {
            return false;
        }
        let b = self.sh(t.base());
        if mods(b) != 0 {
            return false;
        }
        self.open_base(b)
    }
    /// May the pointee `b` have no size in an instance of this second body?
    pub(super) fn open_base(&self, b: Ty) -> bool {
        if mods(b) != 0 {
            return false;
        }
        if b.is_local() {
            return match self.lt[b.local_number() as usize] {
                Lt::Var => self.late_var(b.local_number(), true),
                Lt::Opq(it, _) if self.g.may_lack_opaque(it) => self.late_var(b.local_number(), true),
                Lt::App(..) => {
                    let e = self.end_var(b);
                    e != t::UNIT && mods(e) == 0 && self.open_base(e)
                }
                _ => false,
            };
        }
        if b.is_param() {
            return b.param_number() < 64 && self.openp >> b.param_number() & 1 != 0;
        }
        if !b.is_prim() && self.g.tail(b) == OPEN_TAIL {
            return self.open_base(self.g.tail_type(b));
        }
        self.g.open_proj(b)
    }
    /// Does `t`, if it is known, end in one of the parameters in `rlx`?
    #[cold]
    pub(super) fn open_in(&self, mut t: Ty, rlx: u64) -> bool {
        while t != Ty::NONE && mods(t) == 0 && !t.is_local() && !t.is_prim() && self.g.tail(t) == OPEN_TAIL {
            t = self.g.tail_type(t);
        }
        t.param_number() < 64 && rlx >> t.param_number() & 1 != 0
    }
    /// May `t` have no size in an instance of this body?
    pub(crate) fn may_open(&self, t: Ty) -> bool {
        let mut t = self.sh(t);
        if t.is_local() {
            t = self.end_var(t);
        }
        while mods(t) == 0 && !t.is_local() && !t.is_prim() && self.g.tail(t) == OPEN_TAIL {
            t = self.g.tail_type(t);
        }
        let is_relaxed = |i: u32| {
            let relaxed = if self.cur.is_none() {
                self.head_rlx
            } else {
                self.relaxed_of(self.cur.unwrap())
            };
            relaxed >> i & 1 != 0
        };
        let param = t.param_number();
        param < 64 && is_relaxed(param) || self.g.open_proj(t)
    }
    /// What the type `t`, an applied struct with parts not known yet, ends in, or `()`.
    #[cold]
    pub(super) fn end_var(&self, mut t: Ty) -> Ty {
        loop {
            if mods(t) != 0 {
                return t::UNIT;
            }
            match self.lk(t) {
                Lt::App(d, s) if t.is_local() => match self.g.adts[d].tail {
                    t::UNIT => return t::UNIT,
                    x if x.is_param() => t = self.sh(self.telem(s, x.param_number())),
                    x if x == t::STR || matches!(self.g.itself(x), Some(Tk::Slice(_))) => return t::STR,
                    // An associated type of what is not known.
                    _ => return t::UNIT,
                },
                Lt::Slice(_) => return t::STR,
                _ => return t,
            }
        }
    }
    /// Notes a pointer that the first body takes for thin and that may be fat by instance, though no type argument
    /// shows it.
    #[cold]
    #[inline(never)]
    pub(super) fn note_open(&self, t: Ty) {
        let b = self.g.deref(t).1;
        if !self.wide && mods(b) == 0 && (self.g.open_proj(b) || !b.is_prim() && self.g.tail(b) == OPEN_TAIL) {
            let mut l = self.b.open.borrow_mut();
            if !l.contains(&b) {
                l.push(b);
            }
        }
    }
    /// The pointer `e` of open class, from its two words. An instance in which it is thin takes the first.
    #[cold]
    #[inline(never)]
    pub(super) fn pack(&mut self, e: E) -> E {
        let F(a, b) = e.v() else { return e };
        let ty = self.tuple(&[t::USIZE, t::USIZE]);
        let d = self.memlocal(ty);
        self.store(t::USIZE, d.p, 0, a);
        self.store(t::USIZE, d.p, self.g.pw, b);
        let x = self.memlocal(e.ty());
        self.copy(e.ty(), x.p, 0, d.p, 0);
        E::new(e.ty(), M(x.p, 0))
    }
    /// A pointer to the place `e`, whose address and metadata are known.
    #[cold]
    #[inline(never)]
    pub(super) fn pack_ref(&mut self, e: E) -> V {
        let t = self.sh(e.ty());
        if self.open_base(t) {
            let t = self.ptr_to(t, REF);
            self.pack(E::new(t, e.v())).v()
        } else {
            e.v()
        }
    }
    /// Its two words. The second is 0 if it is thin.
    #[cold]
    #[inline(never)]
    pub(super) fn unpack(&mut self, e: E) -> E {
        if let F(..) = e.v() {
            return e;
        }
        let (p, o) = self.place(e);
        let ty = self.tuple(&[t::USIZE, t::USIZE]);
        let d = self.memlocal(ty);
        let z = self.imm(0);
        self.store(t::USIZE, d.p, self.g.pw, z);
        self.copy(e.ty(), d.p, 0, p, o);
        let (a, b) = (self.load(t::USIZE, d.p, 0), self.load(t::USIZE, d.p, self.g.pw));
        E::new(e.ty(), F(a, b))
    }
    /// Was the answer of `late_var` or `late_move` wrong for some variable? Then the body, whose variables get the same
    /// numbers again, has to be read once more.
    #[cold]
    #[inline(never)]
    pub(super) fn late_fat(&mut self) -> bool {
        let mut again = false;
        for (v, tk, _) in std::mem::take(&mut self.casts) {
            let to = self.norm(v, false);
            if to.is_local() {
                self.nothing_tells(tk & !(ARMS | RIGHT));
            }
            self.castv.push((tk, to));
            again = true;
        }
        for (v, moves) in std::mem::take(self.asked.get_mut()) {
            if v as usize >= self.lt.len() {
                continue;
            }
            let mut t = self.sh(Ty::local(v));
            // The arguments of an opaque type are known now, and with them whether it has a size.
            if matches!(self.lk_any(t), Lt::Opq(..)) {
                t = self.norm(t, false);
            }
            if moves {
                let is = self.builtin(COPY, t) == Answer::No;
                if is != self.movev.contains(&v) {
                    again = true;
                    if is {
                        self.movev.push(v);
                    } else {
                        self.movev.retain(|x| *x != v);
                    }
                }
                continue;
            }
            let known = mods(t) == 0 && !self.is_var(t);
            if known && !t.is_local() && self.g.hasj(t) {
                self.note_open(t.with_pointer(REF));
            }
            for (is, k) in [
                (known && self.is_fat(t.with_pointer(REF)), false),
                (known && self.is_open_ptr(t.with_pointer(REF)), true),
            ] {
                if is != self.fatv.contains(&(v, k)) {
                    again = true;
                    if is {
                        self.fatv.push((v, k));
                    } else {
                        self.fatv.retain(|x| *x != (v, k));
                    }
                }
            }
        }
        again
    }
    pub(crate) fn unfat(&mut self) {
        self.fatv.clear();
        self.movev.clear();
        self.castv.clear();
        if !self.rems.0.is_empty() {
            self.rems.0.clear();
        }
        self.rems.1 = false;
    }
    /// Reads a body again, by `f`, until all pointers in it were taken for what they are.
    #[inline]
    pub(crate) fn settle_fat<R>(&mut self, mut r: R, mut f: impl FnMut(&mut Self) -> R) -> R {
        let mut n = 0;
        while std::mem::take(&mut self.rems.1)
            | ((!self.asked.get_mut().is_empty() || !self.casts.is_empty()) && self.late_fat())
        {
            n += 1;
            if n > 8 {
                fail(self.p.saturating_sub(1), "type annotations needed");
            }
            self.x.again();
            r = f(self);
            if self.need_safe && !self.safe {
                self.safe = true;
                self.x.again();
                r = f(self);
            }
        }
        self.unfat();
        r
    }
    pub(super) fn newlt(&mut self, l: Lt) -> Ty {
        self.lt.push(l);
        Ty::local(self.lt.len() as u32 - 1)
    }
    pub(super) fn mkfnptr(&mut self, e: Ty, m: Ty) -> Ty {
        let e = self.norm(e, false);
        if !e.is_local() {
            self.intern(Tk::FnPtr(e, m))
        } else {
            self.newlt(Lt::FnPtr(e, m))
        }
    }
    /// Fn `f` of core is used. If it gives values that need drop, and nothing in this crate looked like that before,
    /// all begins again, see `names_that_drop`.
    pub(super) fn leads(&self, f: FnId) {
        if !self.bdr && self.g.fns[f].gives && !self.g.lenient.on {
            self.g.late_drops.store(true, std::sync::atomic::Ordering::Relaxed);
            fail(self.p, "drops");
        }
    }
    pub(crate) fn mkfndef(&mut self, f: FnId, e: Ty) -> Ty {
        if f < self.g.base.fns {
            self.leads(f);
        }
        if self.g.fns[f].opaques.is_some() {
            self.opqs = true;
        }
        let e = self.norm(e, false);
        if !e.is_local() {
            self.intern(Tk::FnDef(f, e))
        } else {
            if self.lnt.is_some() && self.g.fns[f].unsaf {
                self.note_risk(self.p - 1, fallen::Kind::Named, e);
            }
            self.newlt(Lt::FnDef(f, e))
        }
    }
    pub(super) fn mkslice(&mut self, e: Ty) -> Ty {
        let e = self.norm(e, false);
        if !e.is_local() {
            self.intern(Tk::Slice(e))
        } else {
            self.newlt(Lt::Slice(e))
        }
    }
    // ---- traits
    /// Trait reference with the arguments at `ltl[gv..]`, see `Bound::args`.
    pub(super) fn trref(&mut self, tr: TraitId, gv: u32) -> Ty {
        let n = self.g.traits[tr].np;
        if n == 1 {
            return self.norm(self.ltl[gv as usize], false);
        }
        let mut l = Few::new();
        l.fill((gv..gv + n).map(|i| self.norm(self.ltl[i as usize], false)));
        self.tuple(&l)
    }
    pub(super) fn tuple(&mut self, l: &[Ty]) -> Ty {
        if l.iter().all(|x| !x.is_local()) {
            self.intern_tuple(l)
        } else {
            let s = self.ltl.len() as u32;
            self.ltl.extend(l);
            self.newlt(Lt::Tuple(Elems::own(s, l.len() as u32)))
        }
    }
    /// Is it one of `AsyncFnOnce`, `AsyncFnMut` and `AsyncFn`, which core declares in a row?
    #[inline(never)]
    pub(crate) fn async_fns(&self, tr: impl Into<Asks>) -> bool {
        let first = self.lang(La::ASYNC_ONCE);
        first != 0 && tr.into().as_trait().is_some_and(|tr| (first..first + 3).contains(&tr.bits()))
    }
    pub(super) fn trself(&self, tr: TraitId, args: Ty) -> Ty {
        if self.g.traits[tr].np == 1 {
            return self.sh(args);
        }
        let args = self.sh(args);
        let Lt::Tuple(s) = self.lk(args) else { unreachable!() };
        self.sh(self.telem(s, 0))
    }
    /// Spells type `t` out. A variable is there until it is solved. `top`: how many local types it needs; `PARAMS`: it
    /// has a parameter.
    #[cold]
    pub(super) fn spell(&self, t: Ty, o: &mut Vec<u32>, top: &mut u32) -> bool {
        let t = self.sh(t);
        if !t.is_local() {
            o.push(t.bits());
            if self.g.hasp(t) {
                *top |= PARAMS;
            }
            return true;
        }
        *top = *top & PARAMS | (*top & !PARAMS).max(t.local_number() + 1);
        if mods(t) != 0 {
            let (k, x) = self.der(t);
            o.extend([NONE - 1, k as u32]);
            return self.spell(x, o, top);
        }
        let (d, s, n) = match self.lk(t) {
            Lt::App(d, s) => (d.bits(), s, s.len()),
            Lt::Tuple(s) => (NONE - 2, s, s.len()),
            Lt::Slice(e) => {
                o.push(NONE - 5);
                return self.spell(e, o, top);
            }
            Lt::FnPtr(e, _) => {
                o.push(NONE - 6);
                return self.spell(e, o, top);
            }
            Lt::Var | Lt::IntVar | Lt::FloatVar => {
                o.extend([NONE - 4, t.bits()]);
                return true;
            }
            _ => return false,
        };
        o.extend([NONE - 3, d, n]);
        (0..n).all(|i| self.spell(self.telem(s, i), o, top))
    }
    /// Variable `v` is a `to`.
    #[inline]
    pub(crate) fn link(&mut self, v: Ty, to: Ty) {
        let i = v.local_number();
        if self.noting != 0 {
            self.room.noted.push((i, self.room.lt[i as usize]));
        }
        self.lt[i as usize] = Lt::Link(to);
    }
    /// Begins to note which variables get a type, for `undo_links` or `end_note`.
    pub(super) fn note_links(&mut self) -> LinkNote {
        self.noting += 1;
        LinkNote {
            noted: self.noted.len(),
            types: self.lt.len(),
            sures: self.sures.len(),
            risks: self.lnt.as_ref().map_or(0, |facts| facts.risks.len()),
            copy: vec![],
        }
    }
    /// The same, to undo them. With DERUST_STRICT it is seen whether that brings all back; where there are many types
    /// only now and then, as each time costs a copy of them.
    pub(super) fn links_to_undo(&mut self) -> LinkNote {
        let note = self.note_links();
        let n = note.types;
        if self.g.watched && (n < 1 << 10 || crate::util::mix(n as u64, self.p as u64) & 255 == 0) {
            return LinkNote { copy: self.lt.to_vec(), ..note };
        }
        note
    }
    /// Did a variable get a type that was there before `note`?
    pub(super) fn end_note(&mut self, note: &LinkNote) -> bool {
        let any = self.noted[note.noted..].iter().any(|x| (x.0 as usize) < note.types);
        self.noting -= 1;
        // Who began to note before this one may still want to undo it.
        if self.noting == 0 {
            self.noted.clear();
        }
        any
    }
    /// The local types are what they were at `note`. Copying them all would cost far more than a trial does: a long fn
    /// has a hundred thousand of them, and a bound may be tried with hundreds of impls.
    pub(super) fn undo_links(&mut self, note: &LinkNote) {
        self.cut_lt(note.types);
        while self.noted.len() > note.noted {
            let (i, old) = self.noted.pop().unwrap();
            if let Some(x) = self.lt.get_mut(i as usize) {
                *x = old;
            }
        }
        self.noting -= 1;
        // What the trial has noted for lints is about its types.
        self.sures.truncate(note.sures);
        if let Some(facts) = &mut self.lnt {
            facts.risks.truncate(note.risks);
        }
        // Something that writes to `lt` without `link` would show here.
        assert!(note.copy.is_empty() || *self.lt == note.copy, "a trial left something in the local types");
    }
    /// Forgets all local types from `n` on, and what is known by them.
    #[inline]
    pub(super) fn cut_lt(&mut self, n: usize) {
        self.lt.truncate(n);
        while self.moving.last().is_some_and(|x| x.0.local_number() as usize >= n) {
            self.moving.pop();
        }
        let is_gone = |ty: Ty| ty.is_local() && ty.local_number() as usize >= n;
        while self.sures.last().is_some_and(|x| is_gone(x.2)) {
            self.sures.pop();
        }
        if !self.numeq.is_empty() {
            self.numeq.retain(|x| x.0.local_number().max(x.1.local_number()) < n as u32);
        }
        if self.projt as usize > n {
            self.cut_projs(n as u32);
        }
        if !self.wides.is_empty() {
            self.first_wide();
        }
        if self.telling {
            self.cut_told(n as u32);
        }
    }
    /// What is noted to explain an error is not about variables that are gone: others may get their numbers.
    #[cold]
    fn cut_told(&mut self, n: u32) {
        let is_there = |ty: Ty| !ty.is_local() || ty.local_number() < n;
        self.origins.retain(|x| is_there(x.var));
        self.let_types.retain(|x| is_there(x.1.base()));
        self.given_up.retain(|x| is_there(x.1.base()));
    }
    #[cold]
    #[inline(never)]
    fn cut_projs(&mut self, n: u32) {
        self.projs.retain(|_, v| v.1 & !PARAMS <= n);
        self.projt = self.projs.values().map(|v| v.1 & !PARAMS).max().unwrap_or(0);
    }
    /// Forgets the bounds from `n` on, and what they told.
    #[inline]
    pub(super) fn cut_env(&mut self, n: usize) {
        if self.projp && self.env.len() > n {
            self.projs.retain(|_, v| v.1 & PARAMS == 0);
            self.projp = false;
        }
        self.env.truncate(n);
    }
    /// `n` fresh inference variables in `ltl`; returns where they start.
    pub(super) fn fresh(&mut self, n: u32) -> u32 {
        let s = self.ltl.len() as u32;
        self.fresh_more(n);
        s
    }
    /// Arguments for a trait's item: `x` as `Self`, and `n - 1` variables.
    pub(super) fn fresh_on(&mut self, x: Ty, n: u32) -> u32 {
        let s = self.ltl.len() as u32;
        self.ltl.push(x);
        self.fresh_more(n - 1);
        s
    }
    /// Instantiates a global type with the arguments at `ltl[gv..]`.
    #[inline]
    pub(super) fn inst(&mut self, t: Ty, gv: u32) -> Ty {
        if t == Ty::NONE || !self.g.hasv(t) {
            t
        } else {
            self.inst_open(t, gv)
        }
    }
    fn inst_open(&mut self, t: Ty, gv: u32) -> Ty {
        let mut l = Few::new();
        // Puts the arguments there. Are all of them known?
        let mut list = |s: &mut Self, a: List| {
            l.fill(s.g.list(a).iter().map(|e| {
                let e = s.inst(*e, gv);
                s.norm(e, false)
            }));
            l.iter().all(|x| !x.is_local())
        };
        let r = match self.g.kind(t) {
            Tk::Param(i) => {
                let v = self.ltl[(gv + i) as usize];
                self.sh(v)
            }
            Tk::Array(e, n) => {
                let e = self.inst(e, gv);
                let n = n.ty().map_or(n, |n| Len::of_ty(self.inst(n, gv)));
                self.mkarr(e, n)
            }
            Tk::Slice(e) => {
                let e = self.inst(e, gv);
                self.mkslice(e)
            }
            Tk::Ptr(e) => {
                let e = self.inst(e, gv);
                if e.is_local() {
                    self.ptr_deep(e)
                } else {
                    e
                }
            }
            Tk::FnPtr(o, m) => {
                let e = self.inst(o, gv);
                let now = if m == t::UNMARKED {
                    m
                } else {
                    self.mark_with(m, o, e, NONE)
                };
                let t = self.mkfnptr(e, now);
                if m == t::UNMARKED {
                    t
                } else {
                    self.marks_later(t, m, o)
                }
            }
            Tk::FnDef(f, e) => {
                let e = self.inst(e, gv);
                self.mkfndef(f, e)
            }
            Tk::Dyn(d, o, m) => {
                let e = self.inst(o, gv);
                let now = if m == t::UNMARKED {
                    m
                } else {
                    self.mark_with(m, o, e, d)
                };
                let t = self.mkdyn(d, e, now);
                if m == t::UNMARKED {
                    t
                } else {
                    self.marks_later(t, m, o)
                }
            }
            Tk::Tuple(a) => {
                if list(self, a) {
                    self.intern_tuple(&l)
                } else {
                    let s = self.ltl.len() as u32;
                    self.ltl.extend(l.iter());
                    self.newlt(Lt::Tuple(Elems::own(s, a.len())))
                }
            }
            Tk::App(d, a) => {
                if list(self, a) {
                    self.intern_app(d, &l)
                } else {
                    let s = self.ltl.len() as u32;
                    self.ltl.extend(l.iter());
                    self.newlt(Lt::App(d, Elems::own(s, a.len())))
                }
            }
            Tk::Proj(it, a) => {
                if self.hiding {
                    let it = self.g.defined(it);
                    if let Some(h) = self.hid.iter().find(|h| h.0 == it && h.2 == Ty::NONE) {
                        return self.remod(h.1, mods(t));
                    }
                    if self.defs.contains(&it) {
                        let a = self.inst(a, gv);
                        let v = self.alias_var(it, a);
                        return self.remod(v, mods(t));
                    }
                }
                let a = self.inst(a, gv);
                if self.bare && !self.hiding {
                    if let Some(v) = self.own_rpitit(it, a) {
                        return self.remod(v, mods(t));
                    }
                }
                self.proj(it, a, self.p.saturating_sub(1))
            }
            _ => t.base(),
        };
        self.remod(r, mods(t))
    }
    /// Type arguments in `ltl` for a call of `f`, a generic fn of an impl, on type `own`; false if the impl is not for
    /// that type.
    pub(super) fn callee_args(&mut self, f: &Func, own: Ty) -> (u32, bool) {
        if mods(f.self_ty) == 0 && self.g.canon(f.self_ty) {
            // `impl<A, B> X<A, B>`: the parameters are the type's own arguments.
            let own = self.sh(own);
            if let (Tk::App(d, l), Lt::App(e, a)) = (self.g.tys[f.self_ty], self.lk(own)) {
                if d != e {
                    return (0, false);
                }
                let gv = self.ltl.len() as u32;
                for i in 0..l.len() {
                    let t = self.telem(a, i);
                    self.ltl.push(t);
                }
                self.fresh_more(f.np as u32 - l.len());
                return (gv, true);
            }
        }
        let gv = self.fresh(f.np as u32);
        let st = self.inst(f.self_ty, gv);
        (gv, self.unify(st, own))
    }
    /// Can header type `p` of an impl, whose parameters are bound in `ltl[gv..]` (`NONE` = not yet), be `t`?
    /// Changes nothing but those bindings.
    pub(super) fn mat(&mut self, p: Ty, t: Ty, gv: u32) -> Answer {
        let t = self.sh(t);
        if !Ty::any_local([p, t]) && !self.g.hasv(p) {
            return Answer::sure(p == t);
        }
        if mods(p) != 0 {
            if mods(t) == 0 {
                return Answer::maybe(self.is_var(t));
            }
            let ((kp, ip), (kt, it)) = (self.der(p), self.der(t));
            return if kp == kt { self.mat(ip, it, gv) } else { Answer::No };
        }
        if let Some(Tk::Param(i)) = self.g.itself(p) {
            let s = (gv + i) as usize;
            if (self.lacking(t) || self.inbody && t.is_param() && self.may_open(t) && !self.env_asks_size(t))
                && self.mrlx.is_none_or(|r| i > 63 || r >> i & 1 == 0)
            {
                return Answer::No;
            }
            if self.ltl[s] == Ty::NONE {
                self.ltl[s] = t;
                return Answer::Yes;
            }
            let r = self.same(self.ltl[s], t);
            // What is known goes on, for the bounds: `Vec<_>: Extend<&S>` is not the impl for `T: Copy` if `S` is not.
            if r == Answer::Maybe && self.is_var(self.ltl[s]) {
                self.ltl[s] = t;
            }
            return r;
        }
        if let Some(Tk::Proj(..)) = self.g.itself(p) {
            return Answer::Maybe;
        }
        if mods(t) != 0 {
            return Answer::No;
        }
        let (a, b, n) = match (self.lk(p), self.lk(t)) {
            (_, Lt::Var) => return Answer::Maybe,
            (_, Lt::IntVar) => return Answer::maybe(is_int(p)),
            (_, Lt::FloatVar) => return Answer::maybe(is_float(p)),
            (Lt::Array(e, n), Lt::Array(f, m)) => {
                let r = if Len::are_numbers(n, m) {
                    Answer::sure(n == m)
                } else {
                    let m = self.g.len_ty(m);
                    if let Some(n) = n.ty() {
                        self.mat(n, m, gv)
                    } else {
                        let n = self.g.len_ty(n);
                        self.same(n, m)
                    }
                };
                return if r == Answer::No {
                    Answer::No
                } else {
                    r.min(self.mat(e, f, gv))
                };
            }
            (Lt::Slice(e), Lt::Slice(f)) => return self.mat(e, f, gv),
            (Lt::FnPtr(e, x), Lt::FnPtr(f, y)) => return if x == y { self.mat(e, f, gv) } else { Answer::No },
            (Lt::Dyn(x, e, m), Lt::Dyn(y, f, n)) => {
                return if x == y && m == n {
                    self.mat(e, f, gv)
                } else {
                    Answer::No
                }
            }
            (Lt::App(d, a), Lt::App(e, b)) if d == e => (a, b, a.len()),
            (Lt::Tuple(a), Lt::Tuple(b)) if a.len() == b.len() => (a, b, a.len()),
            _ => return Answer::sure(p == t),
        };
        let mut r = Answer::Yes;
        for i in 0..n {
            let (e, f) = (self.telem(a, i), self.telem(b, i));
            r = r.min(self.mat(e, f, gv));
            if r == Answer::No {
                break;
            }
        }
        r
    }
    /// Are two types equal?
    pub(super) fn same(&self, a: Ty, b: Ty) -> Answer {
        let (a, b) = (self.sh(a), self.sh(b));
        if a == b {
            return Answer::Yes;
        }
        if !Ty::any_local([a, b]) {
            return Answer::No;
        }
        if mods(a) != 0 && mods(b) != 0 {
            let ((ka, ia), (kb, ib)) = (self.der(a), self.der(b));
            return if ka == kb { self.same(ia, ib) } else { Answer::No };
        }
        // No type contains itself, so other crates can add nothing here.
        if self.is_var(a) || self.is_var(b) {
            return Answer::maybe(
                !(self.coh && (self.is_var(a) && self.occurs(a, b) || self.is_var(b) && self.occurs(b, a))),
            );
        }
        if mods(a) | mods(b) != 0 {
            return Answer::No;
        }
        let (s, u, n) = match (self.lk(a), self.lk(b)) {
            (Lt::IntVar, Lt::IntVar) | (Lt::FloatVar, Lt::FloatVar) => return Answer::Maybe,
            (Lt::IntVar, _) => return Answer::maybe(is_int(b)),
            (_, Lt::IntVar) => return Answer::maybe(is_int(a)),
            (Lt::FloatVar, _) => return Answer::maybe(is_float(b)),
            (_, Lt::FloatVar) => return Answer::maybe(is_float(a)),
            (Lt::Array(x, n), Lt::Array(y, m)) => {
                let r = if n == m {
                    Answer::Yes
                } else if Len::are_numbers(n, m) {
                    Answer::No
                } else {
                    let (n, m) = (self.g.len_ty(n), self.g.len_ty(m));
                    self.same(n, m)
                };
                return if r == Answer::No {
                    Answer::No
                } else {
                    r.min(self.same(x, y))
                };
            }
            (Lt::Slice(x), Lt::Slice(y)) => return self.same(x, y),
            (Lt::FnPtr(x, m), Lt::FnPtr(y, n)) => {
                return if m == n || self.marks_agree((a, x, m), (b, y, n)) {
                    self.same(x, y)
                } else {
                    Answer::No
                };
            }
            (Lt::FnDef(f, x), Lt::FnDef(h, y)) => return if f == h { self.same(x, y) } else { Answer::No },
            (Lt::Opq(f, x), Lt::Opq(h, y)) => return if f == h { self.same(x, y) } else { Answer::No },
            (Lt::Dyn(f, x, _), Lt::Dyn(h, y, _)) => return if f == h { self.same(x, y) } else { Answer::No },
            (Lt::App(d, s), Lt::App(e, u)) if d == e => (s, u, s.len()),
            (Lt::Tuple(s), Lt::Tuple(u)) if s.len() == u.len() => (s, u, s.len()),
            _ => return Answer::No,
        };
        (0..n)
            .map(|i| self.same(self.telem(s, i), self.telem(u, i)))
            .min()
            .unwrap_or(Answer::Yes)
    }
    /// Is there what the type names that method `f` of an inherent impl returns, for `x`? If not, rustc does not see
    /// the method, and looks on in what `x` derefs to.
    #[cold]
    #[inline(never)]
    pub(super) fn returns(&mut self, f: &Func, x: Ty) -> bool {
        let g = self.g;
        let (gv, lv, known) = (self.ltl.len(), self.lt.len(), (self.env.len(), self.seenp.len()));
        self.ltl.resize(gv + t::params() as usize, Ty::NONE);
        let old = self.mrlx.replace(u64::MAX);
        self.mat(f.self_ty, x, gv as u32);
        self.mrlx = old;
        for i in gv..gv + f.np as usize {
            if self.ltl[i] == Ty::NONE {
                let v = self.newvar(false);
                self.ltl[i] = v;
            }
        }
        let old = std::mem::replace(&mut self.spec, true);
        self.fuel = FUEL;
        let (mut l, mut ok) = (vec![f.ret], true);
        while let Some(t) = l.pop() {
            if !self.asks(t) {
                continue;
            }
            // Of one in another only the inner one is asked for: the outer one has no type to be of without it.
            if let Tk::Proj(it, a) = g.kind(t) {
                if !self.asks(a) {
                    let (own, tr) = (self.own_split(it, a).0, g.trait_of(it));
                    let a = self.inst(own, gv as u32);
                    ok = ok && self.may(tr.into(), a, 0);
                    continue;
                }
            }
            l.extend(g.parts_of(t.base()));
        }
        self.spec = old;
        self.ltl.truncate(gv);
        self.cut_lt(lv);
        self.cut_env(known.0);
        self.seenp.truncate(known.1);
        ok
    }
    /// Is `def` in an impl for `self.pty`, not for other arguments of the same type?
    pub(super) fn of_pty(&mut self, def: Def) -> bool {
        let st = match dk(def) {
            d::FN => self.g.fns[FnId::of(def)].self_ty,
            d::CONST => self.g.consts[ConstId::of(def)].self_ty,
            _ => return true,
        };
        if st == self.pty || st >= Ty::NONE || mods(st) != 0 {
            return true;
        }
        let gv = self.ltl.len();
        self.ltl.resize(gv + t::params() as usize, Ty::NONE);
        let old = self.mrlx.replace(u64::MAX);
        let ok = self.mat(st, self.pty, gv as u32) != Answer::No;
        self.mrlx = old;
        self.ltl.truncate(gv);
        ok
    }
    pub(super) fn fresh_more(&mut self, n: u32) {
        for _ in 0..n {
            let v = self.newvar(false);
            self.ltl.push(v);
        }
    }
    /// Copies the arguments of applied type `t` to consecutive `ltl` slots.
    pub(super) fn app_args(&mut self, t: Ty) -> u32 {
        let t = self.sh(t);
        match self.lk(t) {
            Lt::App(_, a) => a.as_own().unwrap_or_else(|| {
                let s = self.ltl.len() as u32;
                for i in 0..a.len() {
                    self.room.ltl.push(self.telem(a, i));
                }
                s
            }),
            _ => 0,
        }
    }
    /// The nominal type definition behind `t`, if any.
    pub(crate) fn adt_of(&self, t: Ty) -> Option<AdtId> {
        if mods(t) != 0 {
            return None;
        }
        if t.is_local() {
            return match self.lt[t.local_number() as usize] {
                Lt::App(a, ..) => Some(a),
                _ => None,
            };
        }
        match self.g.tys[t] {
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => Some(a),
            _ => None,
        }
    }
    /// Is the (nominal) type an enum without fields, held in a register?
    pub(super) fn is_cenum(&self, ty: Ty) -> bool {
        !ty.is_local() && self.g.is_cenum(ty)
    }
    /// Another body begins, whose instructions and locals have the same numbers: what is noted of those of this one,
    /// for `this_body` to put back.
    pub(crate) fn other_body(&mut self) -> About {
        self.last_text.0 = NOREF;
        {
            use std::mem::take;
            (
                take(&mut self.raws),
                take(&mut self.good),
                take(&mut self.unal),
                take(&mut self.kept),
                take(&mut self.roots),
            )
        }
    }
    pub(crate) fn this_body(&mut self, a: About) {
        self.last_text.0 = NOREF;
        (self.raws, self.good, self.unal, self.kept, self.roots) = a;
    }
    /// The instructions from `n` on are thrown away, and others will have their numbers.
    #[cold]
    #[inline(never)]
    pub(super) fn cut_notes(&mut self, n: u32) {
        let old = |r: Ref| rk(r) != TMP || (ri(r) as u32) < n;
        self.raws.retain(|x| old(x.0));
        self.good.retain(|x| x.2 <= n);
        self.unal.retain(|x| old(x.0));
    }
    /// The type of a field or constant without parameters: it may have opaque types.
    #[inline]
    pub(super) fn plain_ty(&mut self, t: Ty) -> Ty {
        if !t.is_local() && self.g.hasj(t) {
            self.nz(t)
        } else {
            t
        }
    }
    pub(super) fn lk_any(&self, t: Ty) -> Lt {
        let t = self.sh(t);
        if mods(t) != 0 {
            Lt::Link(t)
        } else {
            self.lk(t)
        }
    }
}
