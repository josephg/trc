//! `if`, `match`, loops, `return` and `?` in the flow of a body, and one type for what several branches give.
use super::*;

impl<'g> Fx<'g> {
    pub(super) fn ret_(&mut self, mut e: E) {
        if self.tl_on {
            // A fn becomes a pointer before that is given back.
            let (to, code) = (self.sh(self.ret), self.sh(e.ty()));
            if self.is_code(code) && matches!(self.lk_any(to), Lt::FnPtr(..)) {
                e = self.coerce(e, to);
            } else if self.is_code(code) && self.tl.val == NONE && self.tl.pend.is_none() {
                // Its type has no lifetimes, but `impl Fn(&u8)` asks which it takes.
                let n = self.tl.root(trail::El::Temp, code);
                self.room.tl.made(n, self.room.p - 1);
            }
            let at = self.last_token();
            self.tl_coerce(self.ret);
            self.tl.give(NONE);
            let mut n = std::mem::replace(&mut self.tl.rest, NONE);
            self.tl.passed(&mut n, at);
            self.tl.put(trail::K::Stop, 1, at, 0, 0);
        }
        if self.coro.out != Ty::NONE {
            return self.ready(coro::DONE, Some(e));
        }
        let rt = self.ret;
        let e = self.coerce(e, rt);
        if self.dr && self.clash(self.rdst, 0) {
            return self.ret_first(e);
        }
        self.ret1(e);
    }
    pub(super) fn ret1(&mut self, e: E) {
        let rt = self.ret;
        if self.incl {
            return self.clo_ret(e);
        }
        if self.gret != NOREF {
            let (d, p) = (self.rdst, self.gret);
            self.put(d, e);
            if self.far() && self.to_far(Inst { op: op::RETG, uses: 0, x: 0, ty: rt, a: d.p, b: p }) {
                self.ghost = false;
                return;
            }
            self.exit_to(0);
            self.u(d.p);
            self.u(p);
            self.raw(op::RETG, 0, rt, d.p, p);
        } else if self.rdst.p != NOREF {
            let d = self.rdst;
            self.put(d, e);
            if self.far() && self.to_far(Inst { op: op::RET, uses: 0, x: 0, ty: t::UNIT, a: NOREF, b: NOREF }) {
                self.ghost = false;
                return;
            }
            self.exit_to(0);
            self.raw(op::RET, 0, t::UNIT, NOREF, NOREF);
        } else {
            let e = self.rv(e);
            let (mut a, mut b) = match e.v() {
                S(a) => (a, NOREF),
                F(a, b) => (a, b),
                _ => (NOREF, NOREF),
            };
            if self.far() {
                (a, b) = self.far_gives(rt, matches!(e.v(), F(..)), a, b);
                if self.to_far(Inst { op: op::RET, uses: 0, x: 0, ty: t::UNIT, a, b }) {
                    self.ghost = false;
                    return;
                }
            }
            if rk(a) == TMP && self.b.insts[ri(a)].uses == 0 && self.b.insts[ri(a)].goes() == Goes::Open {
                self.b.insts[ri(a)].set_goes(Goes::Arg(0));
            }
            self.exit_to(0);
            if a != NOREF {
                self.u(a);
            }
            if b != NOREF {
                self.u(b);
            }
            self.raw(op::RET, 0, t::UNIT, a, b);
        }
        (self.dead, self.ghost) = (true, false);
    }
    // ---- control flow
    /// After fn items: is the next arm no closure? It may be `unsafe`, see `raise`.
    #[cold]
    pub(super) fn other_code(&self) -> bool {
        !self.at_clo_in(self.p + (self.t().kind() == k::LC) as u32)
    }
    pub(super) fn merge(&mut self, want: Ty, dst: Dst) -> Merge {
        // Two fresh locals: a scalar uses the first, a fat pointer both, an aggregate the first as memory.
        let hint = want;
        let want = if self.unsized_(want) || want.is_local() && self.is_var(want) {
            Ty::NONE
        } else {
            want
        };
        let at = self.p | ARMS;
        let (want, hint) = if want == Ty::NONE && !self.castv.is_empty() {
            self.castv.iter().find(|x| x.0 == at).map_or((want, hint), |x| (x.1, x.1))
        } else {
            (want, hint)
        };
        if dst.p != NOREF || want == t::UNIT {
            return Merge {
                taken: vec![],
                out: 0,
                node: NONE,
                back: true,
                code: true,
                ty: t::NEVER,
                want,
                hint,
                dst,
                slot: NOREF,
                any: false,
                mem: false,
                never: false,
                at,
            };
        }
        let l = self.newlocal(Ty::NONE, 0);
        self.newlocal(Ty::NONE, 0);
        Merge {
            taken: vec![],
            out: 0,
            node: NONE,
            back: true,
            code: true,
            ty: t::NEVER,
            want,
            hint,
            dst: Dst { p: mk(ADDR, l), off: 0 },
            slot: l,
            any: false,
            mem: false,
            never: false,
            at,
        }
    }
    /// The arms so far are a `Box<u8>` and `e` is a `Box<dyn Debug>`: they are to become one, too. The body is read
    /// once more with that as what is wanted, see `late_cast`.
    #[inline]
    pub(super) fn widen(&mut self, m: &mut Merge, e: &mut E) {
        let (w, f) = (self.sh(m.ty), self.sh(e.ty()));
        if self.widens(w, f) {
            self.widen_to(m, w, f);
        } else if w != f && self.t() == kw(s::ELSE) {
            self.widens_later(m, e, w, f);
        }
    }
    /// `if a { Box::new(1u8) } else if b { Box::new('a') } else { x as Box<dyn Debug> }`: the inner `if` alone is an
    /// object, and then the first branch becomes one, too. So nothing is said of the second one until the last was
    /// seen.
    #[cold]
    #[inline(never)]
    pub(super) fn widens_later(&mut self, m: &Merge, e: &mut E, w: Ty, f: Ty) {
        let (x, y) = self.pointees(w, f);
        if y == f || m.at == 0 || self.unsized_(x) || self.unsized_(y) {
            return;
        }
        let odd = match (self.adt_of(x), self.adt_of(y)) {
            (Some(a), Some(b)) => a != b,
            _ => x != y && self.is_closure(x) && self.is_closure(y),
        };
        if !odd {
            return;
        }
        self.room.unlike.push((m.at, w, f, self.room.p));
        *e = E::new(w, self.poison(w));
    }
    /// The branches of the `if` at `at` are all read: was there one for `widens_later`, and none that is an object?
    #[cold]
    #[inline(never)]
    fn stay_unlike(&mut self, at: u32) {
        if let Some(x) = self.unlike.iter().find(|x| x.0 == at).copied() {
            let p = std::mem::replace(&mut self.p, x.3);
            self.must(x.1, x.2);
            self.p = p;
        }
    }
    /// Is `w` a `Box<u8>` and `f` a `Box<dyn Debug>`, or another pointer of the library?
    pub(super) fn widens(&self, w: Ty, f: Ty) -> bool {
        if w == f || mods(f) != 0 {
            return false;
        }
        let (x, y) = self.pointees(w, f);
        y != f && self.unsized_(y) && !self.unsized_(x) && !self.is_var(x)
    }
    /// What two pointers of a kind point to, also within a `Pin`.
    fn pointees(&self, w: Ty, f: Ty) -> (Ty, Ty) {
        let (mut x, mut y) = (w, f);
        while let (0, 0, Some(a), Some(b)) = (mods(x), mods(y), self.adt_of(x), self.adt_of(y)) {
            let (Lt::App(_, s), Lt::App(_, r)) = (self.lk(x), self.lk(y)) else {
                break;
            };
            if a != b {
                break;
            }
            (x, y) = (self.telem(s, 0), self.telem(r, 0));
            (x, y) = (self.sh(x), self.sh(y));
        }
        (x, y)
    }
    #[cold]
    #[inline(never)]
    fn widen_to(&mut self, m: &mut Merge, w: Ty, f: Ty) {
        if m.at == 0 || self.castv.iter().any(|x| x.0 == m.at) {
            return;
        }
        let v = self.poison(w);
        self.coerce(E::new(w, v), f);
        // The first may tell what the object leaves open: `Box<dyn Iterator<Item = _>>`.
        let f = self.norm(f, false);
        if f.is_local() {
            return;
        }
        self.unlike.retain(|x| x.0 != m.at);
        self.casts.push((f, m.at, Ty::NONE));
        m.ty = f;
    }
    pub(super) fn join(&mut self, m: &mut Merge, e: E) {
        if self.sh(e.ty()) == t::NEVER {
            if self.tl_on {
                self.tl_ends(t::NEVER);
            }
            m.never = true;
            return;
        }
        if m.want == Ty::NONE && m.code {
            self.raise(m, &e);
        }
        let mut e = e;
        if m.want == Ty::NONE && m.any && mods(m.ty) == 0 && !m.ty.is_prim() {
            self.widen(m, &mut e);
        }
        self.gives(e, m.want);
        let w = if m.want != Ty::NONE {
            m.want
        } else if m.any {
            m.ty
        } else {
            Ty::NONE
        };
        let e = if w == Ty::NONE {
            self.decay(e)
        } else if m.want == Ty::NONE && mods(self.sh(w)) != 0 && mods(self.sh(e.ty())) != 0 {
            self.lub(m, e)
        } else {
            self.coerce(e, w)
        };
        if !m.any {
            m.any = true;
            m.ty = if w != Ty::NONE { w } else { e.ty() };
        }
        let e = E::new(m.ty, self.rv(e).v());
        if self.tl_on {
            self.tl.flush();
            let pointer = mods(m.ty) != 0;
            if pointer && self.der(m.ty).0 == MUTREF {
                self.taken_last(m);
            }
            if m.node == NONE {
                m.node = self.tl.root(trail::El::Temp, m.ty);
            }
            self.tl.give_branch(m.node, pointer);
        }
        // It went to the place of the result while its type was open, though that is known by now.
        m.mem |= matches!(e.v(), Done);
        match self.cls(m.ty) {
            Cls::Unit => {}
            c if c == Cls::Agg || m.mem => {
                m.mem |= self.is_open(m.ty);
                let d = m.dst;
                if m.slot != NOREF {
                    self.b.locals[m.slot as usize].ty = m.ty;
                    self.b.locals[m.slot as usize].flags |= MEM;
                }
                self.put(d, e);
            }
            c => {
                if m.slot == NOREF {
                    let l = self.newlocal(Ty::NONE, 0);
                    self.newlocal(Ty::NONE, 0);
                    m.slot = l;
                }
                let l = m.slot;
                self.b.locals[l as usize].ty = if c == Cls::Fat { t::USIZE } else { m.ty };
                self.b.locals[l as usize + 1].ty = t::USIZE;
                match e.v() {
                    S(r) => self.set(l, r),
                    F(a, b) => {
                        self.set(l, a);
                        self.set(l + 1, b);
                    }
                    _ => {}
                }
            }
        }
    }
    /// The value of an arm is a `&mut`. If it was read from a place it is not moved, should a later arm make it a `&`
    /// (`lub`); the end of a block is.
    #[cold]
    fn taken_last(&self, m: &mut Merge) {
        let l = &self.tl.l;
        if l.last().is_some_and(|x| x.k == trail::K::Use && x.node == self.tl.val) && self.g.tok(self.p - 1) != k::RC {
            m.taken.push(l.len() as u32 - 1);
        }
    }
    /// `try { .. }`, `try bikeshed TYPE { .. }`: a labelled block that `?` leaves.
    #[cold]
    #[inline(never)]
    pub(super) fn try_(&mut self, want: Ty, dst: Dst) -> E {
        let tk = self.p;
        self.p += 1;
        // Its value goes to a fn that wraps it, so no `let` extends what it borrows.
        (self.d.ext, self.d.under) = (false, false);
        let mut want = if want == Ty::NONE { self.newvar(false) } else { want };
        let mut label = TRY;
        if self.t().kind() == k::LC && self.g.crates.last().unwrap().edition == "2015" && self.g.own(tk) {
            fail(tk, "cannot find struct, variant or union type `try` in this scope: in edition 2015 it is a name");
        }
        self.g.needs(
            self.p - 1,
            if self.t().kind() == k::LC {
                crate::mac::TRYB
            } else {
                crate::mac::TRYH
            },
        );
        if self.t().kind() != k::LC {
            self.p += 1;
            label = TRYBIKE;
            want = self.ty();
        }
        if self.kind_of_try(want).is_none() && !self.is_var(want) && self.try_out(want, tk).is_none() {
            fail(tk, "a `try` block must return `Result` or `Option`");
        }
        self.labelled(label, want, dst)
    }
    pub(super) fn bikeshed(&self, q: u32) -> bool {
        let t = self.g.tok(q);
        t.kind() == k::IDENT && self.g.name(t.payload()) == "bikeshed"
    }
    /// The number of `Option` or `Result` if `t` is one of them.
    fn kind_of_try(&self, t: Ty) -> Option<AdtId> {
        self.adt_of(self.sh(t))
            .filter(|a| self.g.is_lang(*a, La::OPTION) || self.g.is_lang(*a, La::RESULT))
    }
    /// The block of the `try` that is entry `i` of `cx`; its value as that of the whole.
    fn try_tail(&mut self, i: usize) -> E {
        let (tk, ty, s0) = (self.p, self.cx[i].hint, self.due());
        let good = |s: &Self| {
            s.kind_of_try(ty).map(|a| {
                let v = s.g.adts[a].variants + s.g.is_lang(a, La::OPTION) as u32;
                (v, s.g.variants[v as usize].fields)
            })
        };
        let payload = |s: &mut Self, f: u32| {
            let gv = s.app_args(ty);
            let t = s.g.fields[f as usize].ty;
            s.inst(t, gv)
        };
        let w = match good(self) {
            Some((_, f)) => Some(payload(self, f)),
            None => self.try_out(ty, tk),
        };
        let e = self.block(w.unwrap_or(Ty::NONE), ND);
        if self.sh(e.ty()) == t::NEVER {
            // `try { x? }`, where `x` has no value: its own is one that is never there.
            self.room.divs.extend(w.filter(|w| self.is_var(*w)));
            return e;
        }
        if good(self).is_none() {
            if let Some(o) = self.try_out(ty, tk) {
                let e = self.coerce(e, o);
                let e = self.try_wrap(ty, e);
                self.land(s0);
                return e;
            }
        }
        if self.is_var(ty) && self.lang(La::TRY) != 0 {
            let e = self.try_late(ty, e, tk);
            self.land(s0);
            return e;
        }
        let Some((v, f)) = good(self) else {
            fail(
                tk,
                if self.is_var(ty) {
                    "type annotations needed"
                } else {
                    "a `try` block must return `Result` or `Option`"
                },
            )
        };
        let fty = payload(self, f);
        let e = self.coerce(e, fty);
        let e = self.rv(e);
        let (ds, r) = self.aggdst(ty, ND);
        let (_, p, off) = self.fplace(ty, ds.p, ds.off, f);
        self.put(Dst { p, off }, e);
        if self.dr {
            self.part(fty, p, off);
        }
        self.tag(mkdef(d::VARIANT, v), ds, ty);
        self.land(s0);
        E::new(ty, r)
    }
    fn merged(&mut self, m: Merge, outer: Dst) -> E {
        if !m.any {
            return Self::never();
        }
        if self.tl_on {
            self.tl.flush();
            let tk = self.tl.val_tk;
            self.tl.made(m.node, tk);
        }
        if m.never && self.is_var(m.ty) {
            self.divs.push(m.ty);
        }
        if m.mem {
            return if outer.p != NOREF {
                E::new(m.ty, Done)
            } else {
                self.pre(E::new(m.ty, L(m.dst.p, m.dst.off)))
            };
        }
        E::new(
            m.ty,
            match self.cls(m.ty) {
                Cls::Unit => Unit,
                Cls::Scalar => S(mk(LOC, m.slot)),
                Cls::Fat => F(mk(LOC, m.slot), mk(LOC, m.slot + 1)),
                Cls::Agg => {
                    if outer.p != NOREF {
                        Done
                    } else {
                        M(m.dst.p, m.dst.off)
                    }
                }
            },
        )
    }
    /// Parses a condition; returns the label to bind on failure. Bindings of `if let` stay in scope.
    /// The condition at `q` is an `if` itself: there must be a body behind it.
    #[cold]
    fn after_if(&self, mut q: u32) {
        let g = self.g;
        let mut body = false;
        loop {
            q += 1;
            match g.tok(q) {
                t if t == kw(s::IF) || t == kw(s::ELSE) => body = false,
                t if t.kind() == k::LC && !body => {
                    q += t.payload();
                    body = true;
                }
                t if body => {
                    if matches!(t.kind(), k::RC | k::SEMI | k::IDENT | k::EOF) {
                        fail(q, "expected `{`");
                    }
                    if t != k::EQ {
                        return;
                    }
                    body = false;
                }
                t if matches!(t.kind(), k::LP | k::LB) => q += t.payload(),
                k::EOF => return,
                _ => {}
            }
        }
    }
    /// Is the block at the cursor, where an expression should be, the body that belongs behind it?
    fn bare_body(&self) -> bool {
        let t = self.g.tok(self.p + self.t().payload() + 1);
        t != kw(s::AS) && matches!(t.kind(), k::RC | k::SEMI | k::KW | k::IDENT | k::MACID | k::EOF)
    }
    pub(super) fn cond(&mut self) -> u32 {
        self.tl.fork = NONE;
        let from = if self.tl_on { self.tl.at() } else { 0 };
        let ns = std::mem::replace(&mut self.nostruct, true);
        let start = self.p;
        if self.t().kind() == k::LC && self.bare_body() {
            let word = if self.g.tok(start - 1) == kw(s::WHILE) {
                "while"
            } else {
                "if"
            };
            fail(start, format!("missing condition for `{word}` expression"));
        }
        if self.t() == kw(s::IF) {
            self.after_if(start);
        }
        let f = if self.eat(kw(s::LET)) {
            if self.dr && self.y24(start - 1) {
                self.let_chain(start, false)
            } else {
                let m = self.due();
                let f = self.let_cond();
                if self.t() == k::ANDAND {
                    self.let_chain_on(start, false, m, vec![(f, self.d.scr)])
                } else {
                    f
                }
            }
        } else {
            let m = self.due();
            self.d.tail = m as u32;
            let (old, b) = (self.term(NONE), self.tl.brief.len() as u32);
            let mut e = self.expr(t::BOOL, ND);
            if self.tl_on {
                self.tl_past(b, true);
            }
            self.d.term = old;
            if self.due() > m {
                e = self.rv(e);
                self.leave(m);
            }
            self.d.scr = m;
            let f = self.unless(e);
            if self.tl_on && self.t() == k::ANDAND {
                self.room.tl.fails(self.room.p);
            }
            if self.t() == k::ANDAND {
                self.let_chain_on(start, false, m, vec![(f, m)])
            } else {
                f
            }
        };
        self.nostruct = ns;
        self.tl.from = from;
        f
    }
    /// `PATTERN = EXPR` of an `if let`: returns the label for when it does not match.
    fn let_cond(&mut self) -> u32 {
        let pat = self.p;
        self.skip_to(k::EQ);
        let eq = self.p;
        self.p += 1;
        if self.tl_on {
            self.tl.flush();
        }
        // Not `&&` and what binds less.
        let e = match if self.refs(pat, self.p) {
            self.held_all(k::LC)
        } else {
            None
        } {
            Some(e) => e,
            _ => self.binary(3, Ty::NONE, ND),
        };
        if self.tl_on {
            self.tl_val(e);
            self.tl_scrut(e.ty(), eq + 1, false);
            self.tl_scrut_ends(e.ty());
            self.room.tl.fails(self.room.p);
        }
        self.d.temps = self.due();
        if self.lnt.is_some() {
            self.d.scrutinee = if matches!(e.v(), M(..)) { e.ty() } else { Ty::NONE };
        }
        let e = self.scrut(e);
        self.d.scr = self.due();
        self.d.tail = u32::MAX;
        let end = std::mem::replace(&mut self.p, pat);
        let f = self.label();
        self.bind_base = self.undo.len();
        let b0 = self.pends();
        self.d.top = true;
        let k0 = self.pn.len();
        self.pattern(e, 0, f);
        if self.p != eq {
            self.err("expected `=`");
        }
        if self.lnt.is_some() && self.pn.len() > k0 {
            self.note_arm(pat, pat, k0, false);
            self.note_arms(pat, e.ty(), true);
        }
        let all = self.pn.len() == k0;
        self.pn.truncate(k0);
        self.matched(b0);
        self.p = end;
        if self.lnt.is_some()
            && self.t() != k::ANDAND
            && matches!(self.g.tok(pat - 2), x if x == kw(s::IF) || x == kw(s::WHILE))
        {
            self.lone_let(pat, all);
        }
        f
    }
    /// A condition whose first `let` is behind the cursor, of which nothing is left where it fails.
    #[cold]
    #[inline(never)]
    fn let_chain(&mut self, start: u32, guard: bool) -> u32 {
        let m = self.due();
        let f = self.let_cond();
        self.let_chain_on(start, guard, m, vec![(f, self.d.scr)])
    }
    /// The rest of a condition with a `let`: `l` has the label for when a part fails, and how high the stack of what is
    /// due then is. It was `m` high before.
    #[cold]
    #[inline(never)]
    pub(super) fn let_chain_on(&mut self, start: u32, guard: bool, m: usize, mut l: Vec<(u32, usize)>) -> u32 {
        if self.t() == k::ANDAND {
            if !guard {
                // The `if` and each `let` must be written in 2024: macros of other crates may give some of them.
                let old = |q: u32| self.g.edition_of(q) < "2024";
                let first = (start..).find(|q| self.g.tok(*q) == kw(s::LET)).unwrap();
                if old(start - 1) || old(first) {
                    fail(first, "let chains are only allowed in Rust 2024 or later");
                }
            }
            let mut q = start;
            while q < self.p {
                let t = self.g.tok(q);
                if t == k::OROR {
                    fail(q, "`||` operators are not supported in let chain conditions");
                }
                q += if matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO) {
                    t.payload()
                } else {
                    0
                } + 1;
            }
        }
        let div = self.div;
        while self.eat(k::ANDAND) {
            if self.eat(kw(s::LET)) {
                if !guard && self.g.edition_of(self.p - 1) < "2024" {
                    fail(self.p - 1, "let chains are only allowed in Rust 2024 or later");
                }
                if self.tl_on {
                    self.room
                        .tl
                        .chained
                        .push((self.room.undo.len(), self.room.tl.brief.len() as u32));
                }
                let f = self.let_cond();
                l.push((f, self.d.scr));
            } else {
                let n = self.due();
                self.d.tail = n as u32;
                let (old, b) = (self.term(NONE), self.tl.brief.len() as u32);
                let mut e = self.binary(3, t::BOOL, ND);
                if self.tl_on {
                    self.tl_past(b, true);
                }
                self.d.term = old;
                if self.due() > n {
                    e = self.rv(e);
                    self.leave(n);
                }
                l.push((self.unless(e), n));
                if self.tl_on {
                    self.room.tl.fails(self.room.p);
                }
            }
            self.div = div;
        }
        self.d.scr = m;
        let end = self.label();
        if l.iter().all(|x| x.1 == m) {
            for x in l {
                self.alias(x.0, end);
            }
            return end;
        }
        // Each way out drops what is there by then, from the last to the first.
        let ok = self.label();
        if !self.dead {
            self.jmp(ok);
        }
        while let Some((f, h)) = l.pop() {
            self.bind(f);
            self.not_variant(f);
            self.drop_run(l.last().map_or(m, |x| x.1), h);
        }
        if !self.dead {
            self.jmp(end);
        }
        (self.dead, self.ghost) = (true, false);
        self.bind(ok);
        end
    }
    /// Goes over the generic arguments at the cursor, in the pattern at `from`: with `None::<u8>=x` to the `>=`, of
    /// which only the `=` is left then. Says whether there were some.
    pub(super) fn past_arguments(&mut self, from: u32) -> bool {
        let q = self.p;
        // Behind a name there is a `::` in front of them, and else it is no pattern: that is told by who reads it.
        if !matches!(self.t(), k::LT | k::SHL) || q != from && self.g.tok(q - 1).kind() == k::IDENT {
            return false;
        }
        self.p = self.g.skip_angles(q);
        if matches!(self.t(), k::GE | k::SHREQ) {
            self.eqp = self.p;
        }
        true
    }
    pub(super) fn skip_to(&mut self, t: u32) {
        let (from, mut path) = (self.p, false);
        loop {
            if self.past_arguments(from) && t == k::EQ && self.at_eq() {
                return;
            }
            let x = self.t();
            if x == t {
                return;
            }
            match x.kind() {
                k::LP | k::LB | k::LC => {
                    self.p += x.payload();
                }
                k::LT => path = true,
                k::COMMA if path => {}
                k::EOF | k::RC | k::SEMI | k::RP | k::RB | k::COMMA => self.no_pat(t, from),
                _ => {}
            }
            self.p += 1;
        }
    }
    /// The pattern at `from` is not followed by `t`.
    #[cold]
    fn no_pat(&self, t: u32, from: u32) -> ! {
        if t == k::COLON {
            let mut q = from;
            while matches!(self.g.tok(q), k::AND | k::ANDAND) || self.g.tok(q) == kw(s::MUT) {
                q += 1;
            }
            if self.g.tok(q).kind() != k::IDENT {
                fail(q, format!("expected parameter name, found {}", crate::wording::token(self.g, q)));
            }
            while self.g.tok(q + 1) == k::PATH {
                q += 2;
            }
            let found = crate::wording::token(self.g, q + 1);
            fail(q + 1, format!("expected one of `:`, `@`, or `|`, found {found}"));
        }
        fail(
            from,
            if t == kw(s::IN) {
                "missing `in` in `for` loop"
            } else {
                "expected `=` after the pattern"
            },
        )
    }
    pub(super) fn body(&mut self, want: Ty, dst: Dst) -> E {
        if self.t().kind() != k::LC {
            self.err("expected `{`");
        }
        self.block(want, dst)
    }
    /// Where fn `f` was being read when something was wrong that has no place of its own, such as the size of a type.
    #[cold]
    pub fn lost(&self, f: FnId) -> u32 {
        let x = &self.g.fns[f];
        if self.p >= crate::X0 {
            return self.p;
        }
        // What was read last is before the cursor.
        if x.has_body() && self.p > x.body() + 1 && self.p < x.body() + self.g.tok(x.body()).payload() {
            self.p - 1
        } else {
            x.sig
        }
    }
    /// The `if` at `at` has no `else`, but gives a value of type `ty`. As a statement it is that value which is wrong.
    #[cold]
    fn no_else(&mut self, at: u32, ty: Ty) -> ! {
        let ends = matches!(self.t().kind(), k::RC | k::RP | k::RB | k::SEMI | k::COMMA | k::DOT);
        if !ends && self.sh(ty) != t::UNIT {
            let m = format!("expected `()`, found `{}`", self.tn(ty));
            mismatched(crate::attr::expr_start(self.g, self.p, false), m);
        }
        let label = format!("expected `{}`, found `()`", self.tn(ty));
        CompileError::new(at, "`if` may be missing an `else` clause")
            .with_code(317)
            .label(label)
            .raise()
    }
    #[inline(never)]
    pub(super) fn if_(&mut self, want: Ty, dst: Dst) -> E {
        let mut m = self.merge(want, dst);
        // The block of the first branch would make an open type its own, and the others may be more general.
        if m.want == Ty::NONE && want != Ty::NONE && self.is_var(want) && self.hint(want, 0) == Ty::NONE {
            m.hint = Ty::NONE;
        }
        m.out = self.label();
        let (ext, tail, old) = (std::mem::take(&mut self.d.ext), self.d.tail, std::mem::take(&mut self.div));
        // What the first condition leaves stays for the statement; later ones belong to the `else`.
        let mut base = usize::MAX;
        // Whether it diverges, once that is settled: if a condition does before any branch does not, or else all
        // branches.
        let mut div = None;
        let (mut ifs, mut cond_ends, mut rescoped) = (0, false, false);
        loop {
            let at = self.p;
            self.p += 1;
            let mark = self.undo.len();
            let (live, b, chained) = (!self.dead, self.tl.brief.len() as u32, self.tl.chained.len());
            let due = self.due();
            let f = self.cond();
            let y24 = self.y24(self.p);
            let b1 = if y24 { b } else { self.tl.brief.len() as u32 };
            if self.tl_on {
                self.room.tl.forks(trail::K::If, self.room.p);
            }
            if std::mem::take(&mut self.div) {
                cond_ends |= div.is_none();
                div = div.or(Some(true));
            }
            let scr = self.d.scr;
            let first = base == usize::MAX;
            base = base.min(scr);
            self.d.ext = ext;
            let has_else = {
                let q = self.p + self.t().payload() + 1;
                self.t().kind() == k::LC && self.g.tok(q) == kw(s::ELSE)
            };
            if self.lnt.is_some() && !rescoped && (has_else || !first) && self.g.tok(at + 1) == kw(s::LET) {
                rescoped = self.rescopes(at + 1, due);
            }
            let (w, d) = if has_else { self.mw(&m) } else { (t::UNIT, ND) };
            self.next_branch(&m, at);
            let e = self.body(w, d);
            m.back = true;
            self.join(&mut m, e);
            self.leave(scr);
            self.exit_to(base);
            if self.tl_on && y24 {
                self.tl_condition_ends(chained, mark, b1, false);
            } else {
                if self.tl_on {
                    self.tl_past(b1, true);
                }
                self.pop_scope(mark);
            }
            if self.tl_on {
                ifs += 1;
                self.room.tl.put(trail::K::Arm, 0, self.room.p, 0, 0);
            }
            if !std::mem::take(&mut self.div) || !has_else {
                div = div.or(Some(false));
            }
            if !has_else {
                if m.any && self.is_var(m.ty) {
                    self.unify(m.ty, t::UNIT);
                }
                if m.any && self.sh(m.ty) != t::UNIT
                    || !m.any && want != Ty::NONE && {
                        let w = self.sh(want);
                        w != t::UNIT && !w.is_local()
                    }
                {
                    self.no_else(at, m.ty);
                }
                m.any = true;
                m.ty = t::UNIT;
                if self.due() > base {
                    if !self.dead {
                        self.jmp(m.out);
                    }
                    self.bind(f);
                    self.not_variant(f);
                    self.exit_to(base);
                } else {
                    self.bind(f);
                }
                break;
            }
            if !self.dead {
                self.jmp(m.out);
            }
            self.bind(f);
            if f != 0 && self.b.labels[f as usize].refs == 0 {
                self.dead = true;
                if live {
                    self.dead_branch();
                }
            }
            self.not_variant(f);
            if self.tl_on && y24 {
                self.tl_past(b, true);
            }
            self.p += 1;
            if self.t() == kw(s::IF) {
                continue;
            }
            let (w, d) = self.mw(&m);
            self.d.ext = ext;
            self.next_branch(&m, 0);
            let b = self.tl.brief.len() as u32;
            let e = self.body(w, d);
            m.back = true;
            self.join(&mut m, e);
            if self.tl_on {
                self.tl_past(b, true);
            }
            self.leave(scr);
            self.exit_to(base);
            break;
        }
        if !self.unlike.is_empty() {
            self.stay_unlike(m.at);
        }
        self.forget(base);
        self.d.tail = tail;
        if self.tl_on {
            for _ in 0..ifs {
                self.room.tl.put(trail::K::Join, 0, self.room.p, 0, 0);
            }
        }
        self.div = old | div.unwrap_or(self.div);
        // Of the blocks behind a condition that never ends rustc tells, and of nothing behind them.
        if let Some(l) = self.lnt.as_mut().filter(|_| cond_ends) {
            l.told = true;
        }
        self.bind(m.out);
        self.merged(m, dst)
    }
    /// Makes a scrutinee safe to test repeatedly.
    pub(super) fn scrut(&mut self, e: E) -> E {
        let e = self.given(e);
        let e = match e.v() {
            J(..) => self.rv(e),
            M(..) if self.dr && self.nd(e.ty()) => self.own_temp(e, true),
            _ => e,
        };
        let v = match e.v() {
            S(r) if rk(r) == TMP => {
                let l = self.newlocal(e.ty(), 0);
                self.set(l, r);
                S(mk(LOC, l))
            }
            F(a, b) if rk(a) == TMP || rk(b) == TMP => {
                let l = self.newlocal(t::USIZE, 0);
                let l2 = self.newlocal(t::USIZE, 0);
                if self.on() && rk(a) == TMP {
                    self.kept.push((l, a));
                }
                self.set(l, a);
                self.set(l2, b);
                F(mk(LOC, l), mk(LOC, l2))
            }
            v => v,
        };
        // Load the tag of a payload enum once.
        self.tagc = NOTAG;
        let mut e = E::new(self.sh(e.ty()), v);
        while mods(e.ty()) == REF || mods(e.ty()) == MUTREF {
            let S(p) = self.pre(e).v() else { break };
            let p = if rk(p) == TMP {
                let l = self.newlocal(e.ty(), 0);
                self.set(l, p);
                mk(LOC, l)
            } else {
                p
            };
            if let Var(l) = e.v() {
                if self.b.locals[l as usize].flags & MEM != 0 {
                    break;
                }
            }
            return self.scrut_tag(E::new(e.ty(), S(p)));
        }
        e = self.scrut_tag(e);
        e
    }
    fn scrut_tag(&mut self, e: E) -> E {
        if self.incl {
            return e;
        } // a load would count as the first use of what `match e { _ => {} }` does not use
        let (ty, pl) = if mods(e.ty()) == 0 {
            (e.ty(), e.v())
        } else {
            let S(p) = e.v() else { return e };
            (self.der(e.ty()).1, L(p, 0))
        };
        let (L(p, o) | M(p, o), Some(a)) = (pl, self.adt_of(ty)) else {
            return e;
        };
        let a = self.g.adts[a];
        if !a.is_enum() || a.nvariants < 2 {
            return e;
        }
        let t = self.norm(ty, false);
        // For two variants one look is mostly enough.
        let (r, tt, disc) = if self.conc(t) {
            if a.nvariants == 2 && a.np != 0 || self.is_cenum(t) {
                return e;
            }
            let x = self.g.enc(t);
            if x.one != NONE {
                return e;
            }
            (self.tag_at(x.kind, p, o + x.off), Self::kty(x.kind), false)
        } else if a.nvariants > 2 {
            let (r, tt) = self.disc_at(t, p, o);
            (r, tt, true)
        } else {
            return e;
        };
        let l = self.newlocal(tt, 0);
        self.set(l, r);
        self.tagc = (p, o, mk(LOC, l), disc, t);
        e
    }
    /// Are `true => .., false => ..` all arms of the `match` at whose `{` the cursor is? 1, or 2 if `false` is first;
    /// else 0.
    fn two_arms(&self) -> u8 {
        let (g, a) = (self.g, self.p + 1);
        let of = |q: u32| {
            if g.tok(q + 1) != k::FATARROW {
                0
            } else if g.tok(q) == kw(s::TRUE) {
                1
            } else if g.tok(q) == kw(s::FALSE) {
                2
            } else {
                0
            }
        };
        let first = of(a);
        if first == 0 {
            return 0;
        }
        let end = self.p + self.t().payload();
        let b = g.skip_arm(a, end);
        if b < end && of(b) == 3 - first && g.skip_arm(b, end) == end {
            first
        } else {
            0
        }
    }
    /// A condition that is used once. Where there is something to drop after it, jumps out of it would come too early.
    fn rv_cond(&mut self, e: E) -> E {
        let e = self.given(e);
        if self.due() > 0 {
            self.rv(e)
        } else {
            e
        }
    }
    // This and others that are `inline(never)`: within `primary` they make every expression take more stack.
    #[inline(never)]
    pub(super) fn match_(&mut self, want: Ty, dst: Dst) -> E {
        self.p += 1;
        let (on, k0) = (self.p, self.pn.len());
        let ext = std::mem::take(&mut self.d.ext);
        let ns = std::mem::replace(&mut self.nostruct, true);
        if self.tl_on {
            self.tl.flush();
        }
        let e = match self.held_all(k::LC) {
            Some(e) => e,
            _ => self.expr(Ty::NONE, ND),
        };
        let sc = if self.tl_on {
            self.tl_val(e);
            self.tl_scrut(e.ty(), on, false);
            self.tl_scrut_ends(e.ty());
            self.room.tl.put(trail::K::Match, 0, self.room.p, 0, 0);
            self.tl.sc
        } else {
            trail::Sc::default()
        };
        let of = self.tl.at().max(1) - 1;
        self.nostruct = ns;
        // Is it a place that surely holds a value of its type? What is behind a pointer, or a static, may not.
        let valid =
            self.p == on + 1 && !matches!(e.v(), L(p, _) if rk(p) == OBJ) || !matches!(e.v(), L(p, _) if rk(p) != ADDR);
        // A `bool` with an arm for `true` and one for `false` branches like an `if`.
        let mut two = if (e.ty() == t::BOOL || self.sh(e.ty()) == t::BOOL) && self.t().kind() == k::LC {
            self.two_arms()
        } else {
            0
        };
        let e = if two != 0 { self.rv_cond(e) } else { self.scrut(e) };
        let base = self.due();
        let tail = std::mem::replace(&mut self.d.tail, u32::MAX);
        let tagc = self.tagc;
        let (div, mut all) = (self.div, true);
        if self.t().kind() != k::LC {
            self.err("expected `{`");
        }
        let end = self.p + self.t().payload();
        self.p += 1;
        let mut m = self.merge(want, dst);
        // As in `if_`.
        if m.want == Ty::NONE && want != Ty::NONE && self.is_var(want) && self.hint(want, 0) == Ty::NONE {
            m.hint = Ty::NONE;
        }
        m.out = self.label();
        let ns = std::mem::replace(&mut self.nostruct, false);
        if e.ty().is_local() && self.partly(e.ty()) {
            self.told_by_arms(e, end);
        }
        let mut last = 0;
        let (mut odd, mut lone) = (Ty::NONE, NONE);
        // The alternatives behind each of which guard and body are read once more: see `Again`.
        let mut again: Option<Box<Again>> = None;
        while self.p < end || again.is_some() {
            if again.is_none() && self.t() == k::HASH {
                if self.peek(1) == k::BANG && self.g.tok(self.p - 1).kind() == k::LC {
                    self.p = crate::collect::inner(self.g, self.p).0;
                    continue;
                }
                self.p = self.g.present(self.p, end, |q| self.g.cut_arm(q, end));
                continue;
            }
            let f = self.label();
            last = f;
            self.tl_back(sc);
            let mark = self.undo.len();
            self.bind_base = mark;
            self.tagc = tagc;
            (self.div, self.arm) = (false, true);
            (self.tl.guard_from, self.tl.guard_chained) = (NONE, self.tl.chained.len());
            let (b0, k1, first) = (self.pends(), self.pn.len(), self.p);
            let alts = if again.is_some() { None } else { self.guarded_alts() };
            if let Some((guard, nested)) = alts.filter(|a| self.let_ahead(a.0 + 1)) {
                self.eat(k::OR);
                again = Some(Box::new(Again { guard, nested, at: self.p, choice: vec![], names: None }));
            }
            if let Some(mut a) = again.take() {
                let from = self.tl.at();
                let more = self.next_alt(&mut a, e, f, mark);
                if self.tl_on {
                    self.tl.head(of, from);
                }
                if more {
                    again = Some(a);
                }
                self.pn.truncate(k1);
                let (g0, b1) = (self.due(), self.pends());
                self.tl.guard_of = of;
                let g = self.guard();
                self.alias(g, f);
                if self.due() > g0 && b1 > b0 {
                    let g1 = self.due();
                    self.matched(b0);
                    self.under(g0, g1);
                }
                self.matched(b0);
            } else if let Some((guard, nested)) = alts {
                // A failed guard resumes with the next alternative, so the guard is compiled once per
                // alternative; they all bind the same storage and share one body.
                let ok = self.label();
                self.eat(k::OR);
                let mut n = usize::MAX;
                let (mut at, mut choice) = (self.p, vec![]);
                if self.tl_on {
                    self.room.tl.put(trail::K::Alts, 1, self.room.p, 0, 0);
                }
                loop {
                    let next = self.label();
                    (self.tagc, self.arm) = (tagc, true);
                    if n != usize::MAX {
                        self.alt_lo = mark;
                        self.bind_base = mark;
                    }
                    (self.choosing, self.choice, self.chosen) = (nested, choice, 0);
                    let from = self.tl.at();
                    self.pat1(e, 0, next);
                    if self.tl_on {
                        self.tl.head(of, from);
                    }
                    self.choosing = false;
                    choice = std::mem::take(&mut self.choice);
                    self.alt_lo = usize::MAX;
                    let (new, old) = (self.undo.len() - mark, std::mem::take(&mut self.again).len());
                    if n == usize::MAX {
                        n = new;
                    } else if old != n || new != n {
                        self.not_in_all();
                    }
                    self.tagc = NOTAG;
                    while choice.last().is_some_and(|c| c.0 + 1 == c.1) {
                        choice.pop();
                    }
                    let more = if let Some(c) = choice.last_mut() {
                        c.0 += 1;
                        self.p = at;
                        true
                    } else {
                        let r = self.eat(k::OR);
                        at = self.p;
                        r
                    };
                    let q = std::mem::replace(&mut self.p, guard + 1);
                    self.tl.guard_of = of;
                    let g = self.guard();
                    self.alias(g, next);
                    if self.pends() > b0 {
                        self.commit(b0);
                    }
                    if !more {
                        self.alias(next, f);
                        break;
                    }
                    self.p = q;
                    if self.tl_on {
                        self.room.tl.put(trail::K::Alt, 1, self.room.p, 0, 0);
                        self.tl_back(sc);
                    }
                    self.jmp(ok);
                    self.bind(next);
                    if self.b.labels[next as usize].refs == 0 {
                        self.dead = true;
                    }
                    self.not_variant(next);
                }
                if self.tl_on {
                    self.room.tl.put(trail::K::AltEnd, 1, self.room.p, 0, 0);
                }
                self.bind(ok);
                if self.lnt.is_some() && self.pn.len() > k1 {
                    self.note_arm(on, first, k1, true);
                }
                self.pn.truncate(k1);
                if self.pends() > b0 {
                    self.enter(b0);
                }
            } else if two != 0 {
                if two != 3 {
                    let g = if two == 1 { self.unless(e) } else { self.when(e) };
                    self.alias(g, f);
                } else {
                    self.pnote(pat::pn::WILD, Ty::NONE, 0, 0);
                }
                two = 3;
                self.p += 1;
            } else {
                self.d.top = true;
                let from = self.tl.at();
                self.pattern(e, 0, f);
                if self.tl_on {
                    self.tl.head(of, from);
                }
                self.tagc = NOTAG;
                if self.pn.len() == k1 {
                    self.pnote(pat::pn::WILD, Ty::NONE, 0, 0);
                }
                if self.lnt.is_some() {
                    let guard = self.t() == kw(s::IF);
                    self.note_arm(on, first, k1, guard);
                }
                if self.eat(kw(s::IF)) {
                    self.pn.truncate(k1);
                    let (g0, b1) = (self.due(), self.pends());
                    self.tl.guard_of = of;
                    let g = self.guard();
                    self.alias(g, f);
                    // What a `let` in it binds goes before what the arm binds.
                    if self.due() > g0 && b1 > b0 {
                        let g1 = self.due();
                        self.matched(b0);
                        self.under(g0, g1);
                    }
                }
                self.matched(b0);
            }
            self.arm = false;
            let of_guard = std::mem::replace(&mut self.tl.guard_from, NONE);
            let chained = self.tl.guard_chained;
            self.want(k::FATARROW, "`=>`");
            let (w, d) = self.mw(&m);
            // As a statement, such a body ends with its block, whatever comes next.
            let start = self.p;
            let blk = self.is_blocklike(start)
                && !matches!(
                    self.g.tok(if self.t().kind() == k::LC {
                        start + self.t().payload() + 1
                    } else {
                        self.stmt_end(start)
                    }),
                    k::DOT | odd::QUEST
                );
            self.d.ext = ext;
            self.d.tail = self.due() as u32;
            self.next_branch(&m, 0);
            let b = self.tl.brief.len() as u32;
            let v = if !blk {
                self.expr(w, d)
            } else if self.t().kind() == k::LC {
                self.block(w, d)
            } else {
                self.primary(w, d)
            };
            all &= self.div;
            // Where `()` is wanted, `rustc` lets the arms have any type, if it is only one, and tells of the whole
            // match then.
            if want == t::UNIT && (odd != Ty::NONE || !m.any && self.valued(v.ty())) {
                self.odd_arm(&mut odd, &mut lone, start, v);
                self.dead = true;
            } else {
                self.join(&mut m, v);
            }
            self.leave(base);
            if self.tl_on {
                self.tl_past(b, true);
                self.tl_condition_ends(chained, mark, of_guard, true);
            } else {
                self.pop_scope(mark);
            }
            if self.tl_on {
                self.room.tl.put(trail::K::Arm, 0, self.room.p, 0, 0);
            }
            if !self.eat(k::COMMA)
                && !blk
                && self.p != end
                && !(self.is_blocklike(start) && self.g.tok(self.p - 1) == k::RC)
            {
                self.err("expected `,` or `}`");
            }
            if !self.dead {
                self.jmp(m.out);
            }
            self.bind(f);
            if self.b.labels[f as usize].refs == 0 {
                self.dead = true;
            }
            self.not_variant(f);
        }
        self.nostruct = ns;
        self.p = end + 1;
        if odd != Ty::NONE {
            mismatched(if lone == NONE { on - 1 } else { lone }, format!("expected `()`, found `{}`", self.tn(odd)));
        }
        self.covered(e, k0, on, valid);
        if self.tl_on {
            if self.tl.l.last().is_some_and(|e| e.k == trail::K::Arm) {
                self.tl.l.pop();
            }
            self.room.tl.put(trail::K::Join, 0, self.room.p, 0, 0);
        }
        if !self.dead {
            if valid {
                self.b.labels[last as usize].refs |= NOWAY;
            }
            self.raw(op::TRAP, 0, t::UNIT, 0, 0);
            self.dead = true;
        }
        self.d.tail = tail;
        self.div = div | all;
        if let Some(l) = self.lnt.as_mut().filter(|_| div) {
            l.told = true;
        }
        self.bind(m.out);
        self.merged(m, dst)
    }
    /// Is something in type `t` not known yet, other than which number it is?
    pub(super) fn partly(&self, t: Ty) -> bool {
        let t = self.sh(t);
        mods(t) == 0 && !matches!(self.lk_any(t), Lt::IntVar | Lt::FloatVar) && self.norm(t, false).is_local()
    }
    /// Nothing says yet of what type `e` is, or what is in that, which a `match` with its arms up to `end` looks at: a
    /// pattern of any arm tells it, also to the guards and bodies of the arms before. So they are read once ahead, up
    /// to the one that does.
    #[cold]
    #[inline(never)]
    fn told_by_arms(&mut self, e: E, end: u32) {
        let g = self.g;
        let (m, scope, notes, pends) = (self.mark(), self.undo.len(), self.pn.len(), self.pends());
        let (lent, old) = (self.lent.len(), (self.bind_base, self.tagc, self.div, self.arm, self.lnt.take()));
        let (mut q, mut first, mut named) = (self.p, true, false);
        // Nothing of it happens: it is read once more.
        let trail = std::mem::replace(&mut self.tl_on, false);
        while self.partly(e.ty()) {
            if g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG {
                q = crate::collect::inner(g, q).0;
            }
            q = g.present(q, end, |q| g.skip_arm(q, end));
            if q >= end {
                break;
            }
            // The first is read next anyway, and most others only name what is there, as in `Err(e)`: that tells
            // nothing, and to read them twice costs time.
            let (z, begins) = (g.skip_alts(q), std::mem::take(&mut first));
            if begins {
                named = z == q + 1;
            }
            if begins || !named && !self.arm_tells(q, z) {
                q = g.skip_arm(q, end);
                continue;
            }
            (self.p, self.bind_base, self.arm, self.d.top) = (q, scope, true, true);
            let fail = self.label();
            self.pattern(e, 0, fail);
            self.unpend(pends);
            self.pn.truncate(notes);
            self.pop_scope(scope);
            self.again.clear();
            self.lent.truncate(lent);
            if !self.raws.is_empty() || !self.unal.is_empty() {
                self.cut_notes(m.n);
            }
            self.rewind(&m);
            q = g.skip_arm(q, end);
        }
        self.tl_on = trail;
        (self.bind_base, self.tagc, self.div, self.arm, self.lnt) = old;
    }
    /// May the pattern at `q..end`, not of the first arm, say more than which variant it is and what the parts of that
    /// are called?
    fn arm_tells(&mut self, mut q: u32, end: u32) -> bool {
        let g = self.g;
        let mut inside = false;
        while q < end {
            let t = g.tok(q);
            let plain = match t.kind() {
                k::IDENT => {
                    !inside
                        || self.binds(t.payload()) && !matches!(g.tok(q + 1).kind(), k::PATH | k::LP | k::LC | k::BANG)
                }
                k::PATH => !inside,
                k::LP | k::LC => {
                    !inside && g.tok(q - 1).kind() == k::IDENT && {
                        inside = true;
                        true
                    }
                }
                k::RP | k::RC => {
                    inside = false;
                    true
                }
                k::KW => {
                    matches!(t.payload(), s::REF | s::MUT | s::UNDERSCORE)
                        || !inside && matches!(t.payload(), s::SELFTY | s::SELF | s::CRATE | s::SUPER)
                }
                _ => matches!(t, k::OR | k::COMMA | k::DOT2 | k::COLON),
            };
            if !plain {
                return true;
            }
            q += 1;
        }
        false
    }
    /// Is it known that `t` is neither `()` nor `!`?
    #[inline]
    fn valued(&self, t: Ty) -> bool {
        t != t::UNIT && {
            let t = self.sh(t);
            t != t::UNIT && t != t::NEVER && !self.is_var(t)
        }
    }
    /// The first arm of a match has a value, of type `odd`, where `()` is wanted; the next ones must have the same
    /// type.
    #[cold]
    fn odd_arm(&mut self, odd: &mut Ty, lone: &mut u32, start: u32, v: E) {
        let v = self.decay(v);
        if *odd == Ty::NONE {
            *odd = v.ty();
            let t = self.g.tok(start);
            *lone = if t.kind() == k::LC && t.payload() > 1 {
                crate::attr::start_of(self.g, start + t.payload())
            } else {
                start
            };
        } else if self.sh(v.ty()) != t::NEVER {
            self.must(*odd, v.ty());
            *lone = NONE;
        }
    }
    /// Compiles the condition of a guard; returns the label to go to if it fails.
    #[inline]
    pub(super) fn guard(&mut self) -> u32 {
        self.arm = false;
        if !self.lent.is_empty() {
            return self.guard_lent();
        }
        self.guard1()
    }
    /// In a guard, a variable that is bound by value is still where the matched value is: what the guard changes in it,
    /// the next arms see. Only where there may be a `Cell` in it can one tell; elsewhere the guard has the copy. Notes
    /// this for variable `name`, bound to `e`.
    #[inline(never)]
    pub(super) fn lend(&mut self, name: u32, e: E) {
        if !self.may_change(e.ty()) {
            return;
        }
        if self.pk {
            self.aligned(e);
        }
        let mut q = self.p;
        loop {
            let t = self.g.tok(q);
            match t.kind() {
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::FATARROW | k::EOF => return,
                k::KW if t == kw(s::IF) => break,
                _ => {}
            }
            q += 1;
        }
        let S(a) = self.addr_of(e) else { return };
        let i = self.scope[name as usize] - 1;
        let l = match self.lent.iter().find(|x| x.0 == i) {
            Some(x) => x.1,
            None => {
                let l = self.newlocal(t::USIZE, 0);
                self.room.lent.push((i, l, self.room.vars[i as usize]));
                l
            }
        };
        self.set(l, a);
    }
    fn may_change(&mut self, t: Ty) -> bool {
        if mods(t) != 0 || t.is_prim() {
            return false;
        }
        let t = self.norm(t, false);
        mods(t) == 0
            && !t.is_prim()
            && if t.is_local() {
                !matches!(self.lk(t), Lt::IntVar | Lt::FloatVar)
            } else {
                self.g.cells(t)
            }
    }
    #[cold]
    #[inline(never)]
    fn guard_lent(&mut self) -> u32 {
        let lent = std::mem::take(&mut self.lent);
        for &(i, l, own) in &lent {
            self.vars[i as usize] = E::new(own.ty(), L(mk(LOC, l), 0));
        }
        let f = self.guard1();
        self.tl.quiet += 1;
        for &(i, l, own) in &lent {
            self.vars[i as usize] = own;
            if !self.dead {
                let e = self.pre0::<false>(E::new(own.ty(), L(mk(LOC, l), 0)));
                self.assign(own, e);
            }
        }
        self.tl.quiet -= 1;
        f
    }
    fn guard1(&mut self) -> u32 {
        if self.tl_on {
            let from = self.tl.at();
            // Of several alternatives with a guard the last one stands for all.
            let first = self.tl.guard_from.min(self.tl.brief.len() as u32);
            let chained = self.tl.guard_chained;
            self.tl.chained.truncate(chained);
            let hold = self.tl.holds.len() as u32;
            self.tl.holds.push(vec![]);
            self.room.tl.put(trail::K::Guard, 0, self.room.p, hold, self.room.tl.guard_of);
            self.tl.fork = NONE;
            let f = self.guard0();
            let x = std::mem::replace(&mut self.tl.fork, NONE) != NONE;
            self.room.tl.put(trail::K::GuardEnd, x as u8, self.room.p, hold, from);
            (self.tl.guard_from, self.tl.guard_chained) = (first, chained);
            return f;
        }
        self.guard0()
    }
    fn guard0(&mut self) -> u32 {
        let start = self.p;
        if self.eat(kw(s::LET)) {
            return self.let_chain(start, true);
        }
        let m = self.due();
        self.d.tail = m as u32;
        let (old, b) = (self.term(NONE), self.tl.brief.len() as u32);
        let mut c = self.expr(t::BOOL, ND);
        if self.tl_on {
            self.tl_past(b, true);
        }
        self.d.term = old;
        if self.due() > m {
            c = self.rv(c);
            self.leave(m);
        }
        let f = self.unless(c);
        if self.t() == k::ANDAND {
            self.let_chain_on(start, true, m, vec![(f, m)])
        } else {
            f
        }
    }
    /// Is there a `let` in the guard at `q`?
    #[cold]
    fn let_ahead(&self, mut q: u32) -> bool {
        loop {
            let t = self.g.tok(q);
            match t.kind() {
                _ if t == kw(s::LET) => return true,
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::FATARROW | k::EOF | k::RC => return false,
                _ => {}
            }
            q += 1;
        }
    }
    /// The variables of such a guard at `q` have one place, so it is read once if a value matches at most one of the
    /// alternatives; else see `Again`.
    #[cold]
    pub(super) fn one_of(&mut self, q: u32, inner: bool) -> Option<(u32, bool)> {
        let mut l = self.alts(self.p, q);
        l.pop();
        (inner || !self.disjoint(&l)).then_some((q, inner))
    }
    /// Compiles the next alternative of `a` and goes to its guard; are there more?
    #[cold]
    #[inline(never)]
    fn next_alt(&mut self, a: &mut Again, e: E, f: u32, mark: usize) -> bool {
        self.p = a.at;
        (self.choosing, self.choice, self.chosen) = (a.nested, std::mem::take(&mut a.choice), 0);
        self.pat1(e, 0, f);
        self.choosing = false;
        a.choice = std::mem::take(&mut self.choice);
        self.again.clear();
        self.tagc = NOTAG;
        let mut l: Vec<(u32, Ty)> = self.undo[mark..]
            .iter()
            .map(|u| (u.0, self.vars[self.scope[u.0 as usize] as usize - 1].ty()))
            .collect();
        l.sort_unstable();
        if let Some(names) = &a.names {
            if !l.iter().map(|x| x.0).eq(names.iter().map(|x| x.0)) {
                self.not_in_all();
            }
            for (x, y) in l.iter().zip(names) {
                self.must(y.1, x.1);
            }
        } else {
            a.names = Some(l);
        }
        while a.choice.last().is_some_and(|c| c.0 + 1 == c.1) {
            a.choice.pop();
        }
        let more = if let Some(c) = a.choice.last_mut() {
            c.0 += 1;
            true
        } else {
            let r = self.eat(k::OR);
            a.at = self.p;
            r
        };
        self.p = a.guard + 1;
        more
    }
    /// Position of the guard if the arm at the cursor has a guard and alternatives, of which a value may match several;
    /// those not at the top?
    fn guarded_alts(&mut self) -> Option<(u32, bool)> {
        let (mut q, mut alts) = (self.p, false);
        loop {
            let t = self.g.tok(q);
            match t.kind() {
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::OR => alts |= q != self.p,
                k::FATARROW | k::EOF | k::RC => return None,
                k::KW if t == kw(s::IF) => {
                    let inner = self.ambiguous(self.p, q, false);
                    if (alts || inner) && self.let_ahead(q + 1) {
                        return self.one_of(q, inner);
                    }
                    return (alts || inner).then_some((q, inner));
                }
                _ => {}
            }
            q += 1;
        }
    }
    pub(super) fn is_blocklike(&self, p: u32) -> bool {
        let t = self.g.tok(p);
        t.kind() == k::LC
            || t.kind() == k::LIFE
            || t.kind() == k::KW
                && matches!(t.payload(), s::UNSAFE | s::IF | s::MATCH | s::LOOP | s::WHILE | s::FOR | s::TRY)
            || t == kw(s::CONST) && self.g.tok(p + 1).kind() == k::LC
    }
    /// A `break` has the value at the cursor, but what it leaves is a `while` or a `for`.
    #[cold]
    fn value_from_loop(&self) -> ! {
        let g = self.g;
        let label = Some(g.tok(self.p - 1)).filter(|t| t.kind() == k::LIFE);
        let start = self.p - 1 - label.is_some() as u32;
        let mut open = crate::around::opener(g, start);
        let found = loop {
            if open < 2 || g.tok(open).kind() == k::EOF {
                break None;
            }
            let words = crate::spans::head_words(g, open);
            let at = words.iter().position(|word| [s::WHILE, s::FOR].iter().any(|x| *word == kw(*x)));
            if let Some(at) = at {
                let word = open - 1 - at as u32;
                if label.is_none_or(|label| g.tok(word - 1) == k::COLON && g.tok(word - 2) == label) {
                    break Some((word, words[at]));
                }
            }
            open = crate::around::opener(g, open);
        };
        let kind = if found.is_some_and(|(_, word)| word == kw(s::FOR)) {
            "for"
        } else {
            "while"
        };
        let mut e = CompileError::new(start, format!("`break` with value from a `{kind}` loop"))
            .marking(crate::marks::Extent::Expr)
            .label("can only break with a value inside `loop` or breakable block");
        if let Some((word, _)) = found {
            let said = format!("you can't `break` with a value in a `{kind}` loop");
            let head = if label.is_some() { word - 2 } else { word };
            let end = crate::around::opener(g, start).max(word + 1);
            let _ = end;
            e = e.beside(head, crate::marks::Extent::Scrutinee, said);
        }
        let way = vec![crate::fail::Edit {
            from: start,
            to: crate::marks::behind(g, start, crate::marks::Extent::Expr, ""),
            is_behind: false,
            with: "break".into(),
        }];
        e.remark(crate::fail::Remark {
            level: "help",
            text: format!("use `break` on its own without a value inside this `{kind}` loop"),
            ways: vec![way],
            applicability: crate::fail::Applicability::MaybeIncorrect,
            ..crate::fail::Remark::default()
        })
        .raise()
    }
    /// Leaves loop or block `i` with the value at the cursor, if any; `whole`: a labelled block, with its own value.
    pub(super) fn break_(&mut self, i: usize, whole: bool) {
        let m = self.cx[i].sofar();
        // The first value may have breaks to the same label within, which tell the type and leave theirs in locals.
        let open = !m.any && m.want == Ty::NONE;
        self.div = false;
        let e = if whole && self.cx[i].label >= TRYBIKE {
            self.try_tail(i)
        } else if whole {
            let (w, mut d) = self.mw(&m);
            if open || self.dr && self.clash(d, self.cx[i].due) {
                d = ND;
            }
            self.block(w, d)
        } else if self.at_end() || self.t() == k::DOT {
            Self::unit()
        } else {
            let ns = std::mem::replace(&mut self.nostruct, false);
            if !self.cx[i].is_loop {
                self.value_from_loop();
            }
            let (w, mut d) = self.mw(&m);
            if open || self.dr && self.clash(d, self.cx[i].due) {
                d = ND;
            }
            let e = self.expr(w, d);
            self.nostruct = ns;
            e
        };
        self.break_with(i, e, whole);
    }
    pub(super) fn break_with(&mut self, i: usize, e: E, whole: bool) {
        let mut m = self.cx[i].sofar();
        let due = self.cx[i].due;
        if self.dr && self.clash(m.dst, due) && self.cls(e.ty()) == Cls::Agg {
            let e = self.temp(e);
            self.exit_cx(due, i);
            let e = self.pre0::<false>(e);
            self.join(&mut m, e);
        } else {
            self.join(&mut m, e);
            self.exit_cx(due, i);
        }
        self.cx[i].brk = m.out;
        self.cx[i].res = E::new(m.ty, if m.any { Done } else { Unit });
        self.cx[i].node = m.node;
        self.cx[i].slot = m.slot;
        self.cx[i].mem = m.mem;
        self.cx[i].never = m.never;
        let b = self.cx[i].brk;
        self.jmp(b);
        if self.tl_on {
            self.room.tl.put(trail::K::Break, whole as u8, self.room.p, i as u32, 0);
        }
        self.cx[i].broken |= !self.div;
        self.div = true;
    }
    /// `'a: { .. }`
    #[cold]
    #[inline(never)]
    pub(super) fn labelled(&mut self, label: u32, want: Ty, dst: Dst) -> E {
        let (due, tail, div) = (self.due(), self.d.tail, self.div);
        // Before edition 2024 the temporaries of its last expression live as long as those of the statement around it.
        let old = self.d.out;
        if !self.dr || self.y24(self.p) {
            self.d.tail = due as u32;
        } else if tail != drops::LABT {
            (self.d.out, self.d.tail) = ((self.cx.len() as u32 + 1, tail.min(due as u32)), drops::LABT);
        }
        let lab = self.d.tail == drops::LABT;
        let brk = self.label();
        let m = self.merge(want, dst);
        if self.tl_on {
            self.room.tl.put(trail::K::Block, 0, self.room.p, 0, 0);
        }
        self.cx.push(LoopCx {
            node: NONE,
            cond: false,
            due,
            broken: false,
            label,
            brk,
            cont: NONE,
            res: E::new(t::NEVER, Unit),
            dst: m.dst,
            slot: m.slot,
            want: m.want,
            hint: m.hint,
            is_loop: true,
            mem: false,
            never: false,
        });
        self.break_(self.cx.len() - 1, true);
        if self.tl_on {
            self.room.tl.put(trail::K::Exit, 0, self.room.p, 0, 0);
        }
        let c = self.cx.pop().unwrap();
        (self.dead, self.ghost) = (true, false);
        self.div = div | !c.broken;
        self.bind(c.brk);
        let e = self.merged(
            Merge {
                taken: vec![],
                out: c.brk,
                node: c.node,
                back: false,
                code: false,
                ty: c.res.ty(),
                want: c.want,
                hint: c.hint,
                dst: c.dst,
                slot: c.slot,
                any: c.res.v() != Unit,
                mem: c.mem,
                never: c.never,
                at: 0,
            },
            dst,
        );
        if !lab {
            self.leave(due);
        } else if tail != drops::LABT {
            self.outlive(self.cx.len());
        }
        (self.d.tail, self.d.out) = (tail, old);
        e
    }
    pub(super) fn enter_loop(&mut self, label: u32, want: Ty, dst: Dst, is_loop: bool) -> u32 {
        self.d.tail = u32::MAX;
        let id = self.b.loops.len() as u32;
        let p = self.pos();
        self.b.loops.push(LoopRange { start: p, end: 0, calls: 0 });
        self.loopstack.push(id);
        let head = self.label();
        if !self.dead {
            self.b.labels[head as usize].refs += 1;
            self.bind(head);
        }
        let (brk, cont) = (self.label(), if is_loop { head } else { self.label() });
        let m = if is_loop {
            self.merge(want, dst)
        } else {
            Merge {
                taken: vec![],
                out: 0,
                node: NONE,
                back: true,
                code: true,
                ty: t::NEVER,
                want: t::UNIT,
                hint: t::UNIT,
                dst: ND,
                slot: NOREF,
                any: false,
                mem: false,
                never: false,
                at: 0,
            }
        };
        if self.tl_on {
            let n = self.tl.nodes.len() as u32;
            self.room.tl.put(trail::K::Loop, 0, self.room.p, n, 0);
        }
        self.room.cx.push(LoopCx {
            node: NONE,
            cond: false,
            due: self.due(),
            broken: false,
            label,
            brk,
            cont,
            res: E::new(t::NEVER, Unit),
            dst: m.dst,
            slot: m.slot,
            want: m.want,
            hint: m.hint,
            is_loop,
            mem: false,
            never: false,
        });
        head
    }
    pub(super) fn exit_loop(&mut self) -> LoopCx {
        let id = self.loopstack.pop().unwrap() as usize;
        self.b.loops[id].end = self.pos();
        self.b.loops[id].calls = self.b.ncalls;
        if self.tl_on {
            let l = !self.cx.last().unwrap().is_loop;
            self.room.tl.put(trail::K::Back, l as u8, self.room.p, 0, 0);
        }
        self.cx.pop().unwrap()
    }
    pub(super) fn looplike(&mut self, label: u32, want: Ty, dst: Dst) -> E {
        let (m, tail) = (self.due(), self.d.tail);
        self.d.tail = m as u32;
        let b = self.tl.brief.len() as u32;
        let e = self.looplike1(label, want, dst);
        if self.tl_on {
            self.tl_past(b, true);
        }
        self.leave(m);
        self.d.tail = tail;
        e
    }
    fn looplike1(&mut self, label: u32, want: Ty, dst: Dst) -> E {
        let (t, div) = (self.t(), self.div);
        if t == kw(s::FOR) {
            self.gated("cannot use `for` loop");
        }
        self.p += 1;
        if t == kw(s::LOOP) {
            let head = self.enter_loop(label, want, dst, true);
            let m = self.due();
            let e = self.body(t::UNIT, ND);
            self.coerce(e, t::UNIT);
            self.leave(m);
            if !self.dead {
                self.jmp(head);
            }
            let c = self.exit_loop();
            (self.dead, self.ghost) = (true, false);
            self.div = div | !c.broken;
            self.bind(c.brk);
            return self.merged(
                Merge {
                    taken: vec![],
                    out: c.brk,
                    node: c.node,
                    back: false,
                    code: false,
                    ty: c.res.ty(),
                    want: c.want,
                    hint: c.hint,
                    dst: c.dst,
                    slot: c.slot,
                    any: c.res.v() != Unit,
                    mem: c.mem,
                    never: c.never,
                    at: 0,
                },
                dst,
            );
        }
        if t == kw(s::WHILE) {
            let head = self.enter_loop(label, t::UNIT, ND, false);
            let mark = self.undo.len();
            let cont = self.cx.last().unwrap().cont;
            self.alias(cont, head);
            let m = self.due();
            self.cx.last_mut().unwrap().cond = true;
            let (b, chained) = (self.tl.brief.len() as u32, self.tl.chained.len());
            let f = self.cond();
            if self.tl_on {
                self.room.tl.forks(trail::K::While, self.room.p);
            }
            self.cx.last_mut().unwrap().cond = false;
            let brk = self.cx.last().unwrap().brk;
            let scr = self.d.scr;
            if scr == m {
                self.alias(f, brk);
            }
            let e = self.body(t::UNIT, ND);
            self.coerce(e, t::UNIT);
            self.leave(scr);
            self.exit_to(m);
            if self.tl_on {
                self.tl_condition_ends(chained, mark, b, false);
            } else {
                self.pop_scope(mark);
            }
            if !self.dead {
                self.jmp(head);
            }
            self.exit_loop();
            (self.dead, self.ghost) = (true, false);
            if scr != m {
                self.bind(f);
                self.not_variant(f);
                self.leave(m);
                if !self.dead {
                    self.jmp(brk);
                }
            }
            self.bind(brk);
            self.div = div;
            return Self::unit();
        }
        if t != kw(s::FOR) {
            self.p -= 1;
            self.err("expected loop");
        }
        let pat = self.p;
        self.skip_to(kw(s::IN));
        self.p += 1;
        if self.t().kind() == k::LC && self.bare_body() {
            fail(self.p - 1, "missing expression to iterate on in `for` loop");
        }
        let ns = std::mem::replace(&mut self.nostruct, true);
        let mut close = 0;
        while self.t().kind() == k::LP && {
            let q = self.p + self.t().payload() + 1;
            self.g.tok(q).kind() == k::LC || close > 0 && self.g.tok(q) == k::RP
        } {
            self.p += 1;
            close += 1;
        }
        if close != 0 {
            self.nostruct = false;
        }
        let from = if self.macs { self.range_in() } else { vec![] };
        let at = self.p;
        if self.tl_on {
            self.tl.flush();
        }
        let a = self.binary(1, Ty::NONE, ND);
        let a = self.given(a);
        let mut a = self.rv(a);
        // `1.. {`: no end.
        if self.on()
            && self.t() == k::DOT2
            && (matches!(self.peek(1).kind(), k::LC | k::NTC) || close > 0 && self.peek(1) == k::RP)
        {
            self.range_from(&mut a, Ty::NONE);
        }
        if self.on() && self.t() != k::DOT2 && self.t() != k::DOT2EQ {
            self.range_out(from);
            if close == 1 && self.t() == k::COMMA {
                // Not `(a)`, but a tuple, which is an error: read it as that.
                (self.p, close, self.nostruct) = (at - 1, 0, true);
                a = self.binary(1, Ty::NONE, ND);
            }
            for _ in 0..close {
                self.want(k::RP, "`)`");
            }
            self.nostruct = ns;
            if self.lnt.is_some() {
                self.advise_for(pat - 1, at, a.ty());
            }
            return self.for_iter(label, pat, a, pat);
        }
        let i = self.newlocal(a.ty(), 0);
        if self.is_open(a.ty()) || self.wide(a.ty()) {
            self.b.locals[i as usize].flags |= MEM;
            self.put(Dst { p: mk(ADDR, i), off: 0 }, a);
        } else {
            if matches!(self.cls(a.ty()), Cls::Agg | Cls::Fat) {
                let e = CompileError::new(pat, "expected range");
                self.no_steps(a.ty(), pat, e);
            }
            let av = self.s(a);
            self.set(i, av);
        }
        let incl = self.t() == k::DOT2EQ;
        if !incl && self.t() != k::DOT2 {
            self.err("expected range");
        }
        self.p += 1;
        let wide = self.wide(a.ty());
        let b = self.binary(1, a.ty(), ND);
        let b = if self.sh(b.ty()) == t::NEVER {
            self.coerce(b, a.ty())
        } else {
            b
        };
        self.must(a.ty(), b.ty());
        if let Err(e) = guard(|| self.need_int_or_char(a.ty())) {
            self.no_steps(a.ty(), pat, e);
        }
        let mut bv = if wide {
            let l = self.memlocal(a.ty());
            self.put(l, b);
            l.p
        } else {
            self.s(b)
        };
        if !wide && self.b.cval(bv).is_none() {
            let l = self.newlocal(a.ty(), 0);
            self.set(l, bv);
            bv = mk(LOC, l);
        }
        self.range_out(from);
        for _ in 0..close {
            self.want(k::RP, "`)`");
        }
        self.nostruct = ns;
        let div = self.div;
        let iv = mk(LOC, i);
        let brk0 = self.label();
        let c = if wide {
            self.wide_end(if incl { op::LE } else { op::LT }, a.ty(), i, bv)
        } else {
            self.bin(if incl { op::LE } else { op::LT }, a.ty(), iv, bv)
        };
        self.br(false, c, brk0);
        let head = self.enter_loop(label, t::UNIT, ND, false);
        let brk = self.cx.last().unwrap().brk;
        self.alias(brk0, brk);
        let mark = self.undo.len();
        let end = std::mem::replace(&mut self.p, pat);
        self.bind_base = mark;
        // An immutable loop variable can be the counter itself.
        let pt = self.t();
        if pt.kind() == k::IDENT && self.peek(1) == kw(s::IN) && self.binds(pt.payload()) {
            self.bound_alone(self.p, pt.payload(), a.ty());
            let n = self.bsym(self.p, pt.payload());
            self.bound_at = self.p;
            self.push_var(n, a.ty(), Var(i));
            if self.tl_on {
                let q = self.bound_at;
                self.tl_let(q, a.ty(), trail::K::Let);
            }
        } else {
            if self.tl_on {
                self.tl_scrut(a.ty(), pat, false);
            }
            let k0 = self.pn.len();
            self.pattern(E::new(a.ty(), if wide { L(mk(ADDR, i), 0) } else { S(iv) }), 0, 0);
            if self.t() != kw(s::IN) {
                self.err("missing `in` in `for` loop");
            }
            self.irrefutable(a.ty(), k0, pat, exh::FOR);
        }
        self.p = end;
        let m = self.due();
        let e = self.body(t::UNIT, ND);
        self.coerce(e, t::UNIT);
        self.leave(m);
        self.pop_scope(mark);
        let cont = self.cx.last().unwrap().cont;
        self.bind(cont);
        if !self.dead && wide {
            if incl {
                let c = self.wide_end(op::EQ, a.ty(), i, bv);
                self.br(true, c, brk);
            }
            self.wide_step(a.ty(), i);
            if incl {
                self.jmp(head);
            } else {
                let c = self.wide_end(op::LT, a.ty(), i, bv);
                self.br(true, c, head);
            }
        } else if !self.dead {
            if incl {
                let c = self.e2(op::EQ, a.ty(), iv, bv);
                self.br(true, c, brk);
            }
            let one = self.imm(1);
            let mut n = self.e2(op::WADD, a.ty(), iv, one);
            if self.sh(a.ty()) == t::CHAR && self.b.cval(bv).is_none_or(|v| v > 0xd800) {
                n = self.next_char(n);
            }
            self.set(i, n);
            if incl {
                self.jmp(head);
            } else {
                let c = self.e2(op::LT, a.ty(), iv, bv);
                self.br(true, c, head);
            }
        }
        self.exit_loop();
        self.bind(brk);
        self.div = div;
        Self::unit()
    }
    /// `n`, or the first character behind the surrogates if that is the first of them.
    #[cold]
    fn next_char(&mut self, n: Ref) -> Ref {
        let first = self.imm(0xd800);
        let c = self.e2(op::EQ, t::CHAR, n, first);
        let c = self.cast(E::new(t::BOOL, S(c)), t::U32);
        let c = self.s(c);
        let gap = self.k1(op::SHL, t::U32, c, 11);
        self.e2(op::WADD, t::CHAR, n, gap)
    }
    fn need_int_or_char(&mut self, t: Ty) {
        if self.sh(t) != t::CHAR {
            self.need_num(t, false);
        }
    }
}
