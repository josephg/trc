//! `const { .. }` in a body: read with it, since their types are inferred together, but into a `Body` of its own, which
//! the evaluator runs.
use super::*;

pub struct IConst {
    pub c: ConstId,
    pub ty: Ty,
    pub tok: u32,
    pub body: Body,
    /// Nothing gets there: it need not have a value.
    pub off: bool,
    /// See `Fx::cmut`.
    pub cmut: bool,
}

impl Fx<'_> {
    /// The cursor is at `const`.
    pub(super) fn inline_const(&mut self, want: Ty) -> E {
        self.p += 1;
        let want = if self.unsized_(want) { Ty::NONE } else { want };
        let (longer, from) = (self.tl.longer.len(), self.tl.nodes.len());
        // What its value borrows is there for ever, as that of a constant: its end is an initialiser.
        let e = self.apart(want, false);
        if self.tl_on {
            self.tl.lasting(longer, from);
        }
        if let L(..) = e.v() {
            self.const_use(e, 3)
        } else {
            e
        }
    }
    /// `&expr`, the cursor at `expr`, where that is constant: rustc makes it a static of its own, so that the reference
    /// lives on.
    #[inline(never)]
    pub(super) fn promoted(&mut self, want: Ty) -> E {
        self.bhd = 1;
        let e = if !self.whole
            && matches!(self.t().kind(), k::INT | k::CHAR | k::BYTE)
            && !matches!(self.peek(1), k::DOT | k::LB)
        {
            self.unary::<false>(want, ND)
        } else {
            self.apart(want, true)
        };
        if std::mem::replace(&mut self.bhd, 0) == 2 {
            self.unsure = false;
            let e = self.pre(e);
            let e = self.deref(e);
            self.bhd = 2;
            return e;
        }
        if std::mem::take(&mut self.unsure) && matches!(e.v(), L(..)) && !self.settled(e.ty()) {
            return self.temp(e);
        }
        if self.wide(e.ty()) && matches!(e.v(), M(..)) {
            let h = self.halves(e);
            if let Some(v) = self.wval(h) {
                let o = self.g.obj(Obj {
                    unset: vec![],
                    bytes: v.to_le_bytes().to_vec(),
                    relocs: vec![],
                    align: 16,
                    cst: true,
                    own: None,
                    var: false,
                    val: true,
                });
                return E::new(e.ty(), L(mk(OBJ, o), 0));
            }
        }
        // Eight bytes do for any size it may turn out to have.
        if let S(r) = e.v() {
            if let Some(v) = self.b.cval(r) {
                let o = self.g.obj(Obj {
                    unset: vec![],
                    bytes: v.to_le_bytes().to_vec(),
                    relocs: vec![],
                    align: 8,
                    cst: true,
                    own: None,
                    var: false,
                    val: true,
                });
                return E::new(e.ty(), L(mk(OBJ, o), 0));
            }
        }
        e
    }
    /// The same for `&&expr`, the cursor at the `&&`.
    pub(super) fn promoted2(&mut self, want: Ty) -> E {
        let want = if want != Ty::NONE && !self.is_var(want) && mods(self.sh(want)) != 0 {
            want
        } else {
            Ty::NONE
        };
        let (at, longer, from) = (self.p, self.tl.longer.len(), self.tl.nodes.len());
        self.tl.flush();
        let events = self.tl.l.len();
        let e = self.apart(want, true);
        let e = if let L(..) = e.v() { self.pre(e) } else { e };
        // Both pointers lead to what is there for ever: nothing in the expression is a loan of a place that ends.
        if self.tl_on {
            self.tl.flush();
            self.tl.l.truncate(events);
            self.tl.lasting(longer, from);
            let n = self.tl.root(super::trail::El::Temp, e.ty());
            self.tl.made(n, at);
        }
        e
    }
    /// Is there a `ref`, and no `ref mut`, in the pattern `a..b`?
    pub(super) fn refs(&self, a: u32, b: u32) -> bool {
        let g = self.g;
        let mut r = false;
        for q in a..b {
            if g.tok(q) == kw(s::REF) {
                if g.tok(q + 1) == kw(s::MUT) {
                    return false;
                }
                r = true;
            }
        }
        r
    }
    /// The primary at the cursor, the last bracket of which is at `q`, if it is constant and a method is called on it,
    /// or something taken by `[..]` out of it: what borrows it then may live on, as in `[1, 2].iter()`.
    #[inline]
    pub(super) fn borrowed(&mut self, q: u32) -> Option<E> {
        let g = self.g;
        // Most have a variable in them. What is behind them is far away.
        let t = g.tok(q + 1);
        if t.kind() == k::IDENT
            && self.scope.get(t.payload() as usize).is_some_and(|v| *v != 0)
            && g.tok(q + 2) != k::PATH
            || t == kw(s::SELF) && g.tok(q + 2) != k::PATH
            || self.cmode
        {
            return None;
        }
        let e = q + g.tok(q).payload() + 1;
        // What is written to is no constant.
        if g.tok(e).kind() == k::LB && g.tok(e + g.tok(e).payload() + 1).wrapping_sub(k::EQ) <= k::OREQ - k::EQ {
            return None;
        }
        // `&*Align([1, 2])`: `deref` borrows the operand, and nobody can write to it as nothing follows.
        if self.lent_star == self.p && !matches!(g.tok(e).kind(), k::DOT | k::LB | k::LP) {
            let held = self.held_prim();
            if held.is_some() {
                self.lent_star = NONE;
            }
            return held;
        }
        if matches!(g.tok(e).kind(), k::DOT | k::LB)
            && (g.tok(e).kind() != k::DOT || matches!(g.tok(e + 2).kind(), k::LP | k::PATH | k::DOT))
            && self.mutp != self.p
        {
            self.held_prim()
        } else {
            None
        }
    }
    #[cold]
    #[inline(never)]
    fn held_prim(&mut self) -> Option<E> {
        let p = self.p;
        self.unsure = false;
        let end = self.ahead(|s| s.prom_primary(p));
        self.p = p;
        let end = end?;
        // A const does all this itself, and what has no fields is in no memory.
        self.hold(end)
    }
    /// The same for one that begins at `tk` with the path `d`, which has been read.
    #[inline(never)]
    fn held_path1(&mut self, tk: u32, d: &mut (Def, Def), call: bool) -> Option<E> {
        let q = std::mem::replace(&mut self.p, tk);
        let (n, m, own) = (self.targs.len(), self.tq.len(), self.pty);
        // What the path asked of types is asked again if it is read again.
        let mut asked = vec![];
        if !self.pending.is_empty() {
            self.pending.retain(|o| {
                let own = o.tk.token().is_some_and(|at| (tk..q).contains(&at));
                if own {
                    asked.push(*o);
                }
                !own
            });
        }
        let r = if call {
            self.borrowed(q)
        } else if self.cmode || self.mutp == tk {
            None
        } else {
            self.held_prim()
        };
        if r.is_none() {
            if self.targs.len() != n || self.tq.len() != m {
                self.targs.clear();
                self.tq.clear();
                if let P::Def(a, b) = self.path() {
                    *d = (a, b);
                }
            } else {
                self.pty = own;
                self.pending.append(&mut asked);
            }
            self.p = q;
        }
        r
    }
    #[inline]
    pub(super) fn held_path(&mut self, tk: u32, d: &mut (Def, Def)) -> Option<E> {
        match self.t().kind() {
            k::DOT if dk(d.1) == d::CONST => self.held_path1(tk, d, false),
            k::LP if matches!(dk(d.1), d::CTOR | d::VARIANT) => self.held_path1(tk, d, true),
            k::LC if !self.nostruct => self.held_path1(tk, d, true),
            _ => None,
        }
    }
    /// A scrutinee that is constant and ends at the token `t`, if the patterns have a `ref`.
    pub(super) fn held_all(&mut self, t: u32) -> Option<E> {
        if self.cmode
            || !matches!(
                self.t().kind(),
                k::INT
                    ..=k::BSTR
                        | k::LP
                        | k::LB
                        | k::IDENT
                        | k::LT
                        | k::NTO
                        | k::MACID
                        | k::LC
                        | k::MINUS
                        | k::BANG
                        | k::KW
                        | k::PATH
                        | k::SHL
            )
            || self.t().kind() == k::IDENT
                && self.scope.get(self.t().payload() as usize).is_some_and(|v| *v != 0)
                && self.peek(1) != k::PATH
        {
            return None;
        }
        let p = self.p;
        let ends = |s: &Self, q: &u32| s.g.tok(*q).kind() == t || t == k::SEMI && s.g.tok(*q) == kw(s::ELSE);
        self.unsure = false;
        let one = self.ahead(|s| s.prom_unary(p));
        let end = match one {
            Some(q) if !ends(self, &q) => self.ahead(|s| s.prom_expr(p)),
            _ => one,
        };
        self.p = p;
        let q = end.filter(|q| ends(self, q))?;
        if t == k::LC && self.g.tok(p - 1) == kw(s::MATCH) {
            if !self.refs(q + 1, q + self.g.tok(q).payload()) {
                return None;
            }
        }
        self.whole = end != one;
        self.hold(NONE)
    }
    /// `&K[0]` and `&K.x`, where the constant `K` is a pointer, are in what that points to, say a static, and no copy.
    pub(super) fn behind(&mut self, e: E) -> E {
        if std::mem::replace(&mut self.bhd, 0) != 1 {
            return e;
        }
        // One without a size can only be borrowed.
        if self.unsized_(e.ty()) {
            self.bhd = 2;
            let v = self.addr_of(e);
            return E::new(self.ptr_to(self.sh(e.ty()), REF), v);
        }
        let L(p, o) = e.v() else { return e };
        let mut q = p;
        while rk(q) == TMP && matches!(self.b.insts[ri(q)].op, op::ELEM | op::FIELD | op::PADD) {
            q = self.b.insts[ri(q)].a;
        }
        // `&b"ab"[0]`: in the text.
        if rk(q) != OBJ && (rk(q) != TMP || self.b.insts[ri(q)].op != op::LOAD) {
            return e;
        }
        self.bhd = 2;
        E::new(self.ptr_to(self.sh(e.ty()), REF), S(self.addr(p, o)))
    }
    fn hold(&mut self, end: u32) -> Option<E> {
        let old = std::mem::replace(&mut self.stop, end);
        let e = self.promoted(Ty::NONE);
        self.stop = old;
        self.bhd = 0;
        Some(e)
    }
    fn settled(&self, t: Ty) -> bool {
        let t = self.sh(t);
        if !t.is_local() {
            return !self.nd(t) && !self.g.cells(t);
        }
        if mods(t) != 0 {
            return true;
        }
        match self.lk(t) {
            Lt::IntVar | Lt::FloatVar => true,
            Lt::Array(e, _) => self.settled(e),
            Lt::Tuple(a) => !self.nd(t) && self.telems(a).all(|x| self.settled(x)),
            // Its own cells are those it has with any arguments.
            Lt::App(d, a) => {
                !self.nd(t) && self.telems(a).all(|x| self.settled(x)) && {
                    let l: Vec<Ty> = self
                        .telems(a)
                        .map(|x| {
                            let x = self.sh(x);
                            if x.is_local() {
                                t::I32
                            } else {
                                x
                            }
                        })
                        .collect();
                    !self.g.cells(self.g.intern_app(d, &l))
                }
            }
            _ => false,
        }
    }
    /// A constant number that is borrowed gets an address.
    #[inline]
    pub(super) fn fixed(&mut self, e: E) -> E {
        if let S(r) = e.v() {
            if matches!(rk(r), IMM | BIG) && !self.cmode && mods(self.sh(e.ty())) == 0 {
                return self.pinned(e, r);
            }
        }
        e
    }
    #[cold]
    #[inline(never)]
    fn pinned(&mut self, e: E, r: Ref) -> E {
        let v = self.b.cval(r).unwrap();
        let o = self.g.obj(Obj {
            unset: vec![],
            bytes: v.to_le_bytes().to_vec(),
            relocs: vec![],
            align: 8,
            cst: true,
            own: None,
            var: false,
            val: true,
        });
        E::new(e.ty(), L(mk(OBJ, o), 0))
    }
    /// May the operand of `&` at the cursor be promoted?
    #[inline]
    pub(super) fn promotable(&mut self) -> bool {
        match self.t().kind() {
            k::IDENT | k::KW
                if self.scope.get(self.t().payload() as usize).is_some_and(|v| *v != 0) && self.peek(1) != k::PATH =>
            {
                false
            }
            // `&*x` is `x` again, a place and no value: only a pointer to that can be promoted.
            k::STAR | k::LP | k::NTO if self.lends_on() => false,
            k::INT..=k::BSTR
            | k::MACID
            | k::STAR
            | k::LP
            | k::LB
            | k::LC
            | k::MINUS
            | k::BANG
            | k::AND
            | k::ANDAND
            | k::IDENT
            | k::KW
            | k::LT
            | k::SHL
            | k::PATH
            | k::NTO => {
                let p = self.p;
                self.unsure = false;
                let r = self.ahead(|s| s.prom_unary(p)).is_some();
                self.p = p;
                r
            }
            _ => false,
        }
    }
    /// May all who borrow the constant `c` get the same one? Not if something in its value can change or is to be
    /// dropped. Of a constant of a trait only its type is known.
    fn can_be_shared(&mut self, c: ConstId) -> bool {
        let g = self.g;
        crate::ceval::need(g, c);
        let k = &g.consts[c];
        if k.np == 0 {
            return k.scalar.peek() || k.holds.peek() == 0;
        }
        let of_trait = k.home.as_trait().is_some();
        let drops = |a: &Adt| a.drop.is_some();
        !(of_trait && (g.cells(k.ty.peek()) || self.nd(k.ty.peek())) || g.adt(k.ty.peek()).is_some_and(drops))
    }
    /// Is what is written at `q` a constant that has been read, or a part of one, as in `T::PAIR.0`, `(T::PAIR.1).0`
    /// and `T::LIST[1..]`? Or one of a list, `([1, 2][i])`?
    fn in_const(&mut self, mut q: u32) -> bool {
        let g = self.g;
        let mut open = 0;
        while matches!(g.tok(q).kind(), k::LP | k::NTO) {
            (q, open) = (q + 1, open + 1);
        }
        let of = self.tl.consts.iter().rev().find(|c| c.0 == q).copied();
        if of.is_some_and(|c| !self.can_be_shared(c.2)) {
            return false;
        }
        q = match of.map(|c| c.1) {
            Some(end) => end,
            None if open > 0 && g.tok(q).kind() == k::LB => {
                let p = self.p;
                self.unsure = false;
                let r = self.ahead(|s| s.prom_primary(q));
                self.p = p;
                self.unsure = false;
                let Some(end) = r else { return false };
                end
            }
            None => return false,
        };
        loop {
            q = match g.tok(q).kind() {
                k::RP | k::NTC if open > 0 => {
                    open -= 1;
                    q + 1
                }
                // A method makes something else.
                k::DOT if matches!(g.tok(q + 2).kind(), k::LP | k::PATH) || g.tok(q + 1) == kw(s::AWAIT) => {
                    return false
                }
                k::DOT => q + 2,
                k::LB => q + g.tok(q).payload() + 1,
                k::LP => return false,
                _ => return open == 0,
            };
        }
    }
    /// Is the operand at `q`, of type `ty`, a constant that is there for ever when it is borrowed?
    #[cold]
    pub(super) fn lasting_const(&mut self, q: u32, ty: Ty) -> bool {
        self.in_const(q) && !self.g.cells(ty) && !self.nd(ty)
    }
    /// Does rustc promote the value of a call of `f`, which has no arguments?
    #[cold]
    pub(super) fn promotable_fn(&self, f: FnId) -> bool {
        let x = &self.g.fns[f];
        self.g.in_core(x.module)
            && matches!(self.g.name(x.name), "size_of" | "align_of" | "min_value" | "max_value" | "null" | "null_mut")
            || x.sig != 0 && self.marked_promotable(f)
    }
    /// Is what the operand of `&` at `q` begins with there for ever, as in `&[][..]`, `&CONST[i]` and `&mut []`?
    pub(super) fn lasting(&mut self, q: u32, m: bool) -> bool {
        self.lasts_or_not(q, m) == Some(true)
    }
    /// The same; `None` if it is not known.
    pub(super) fn lasts_or_not(&mut self, q: u32, m: bool) -> Option<bool> {
        let t = self.g.tok(q);
        if t.kind() == k::LB && self.g.tok(q + 1).kind() == k::RB || !m && self.in_const(q) {
            return Some(true);
        }
        // An own `Deref` lends what it is called on: `(*CONST).f()`, `&*Tuple(&CONST)`.
        let (mut inner, mut groups) = (q, 0);
        while matches!(self.g.tok(inner).kind(), k::LP | k::NTO) {
            (inner, groups) = (inner + 1, groups + 1);
        }
        if self.g.tok(inner) == k::STAR && !m {
            return self.lent_lasts(inner + 1, groups);
        }
        let p = self.p;
        self.unsure = false;
        // `[x; 0]` has nothing in it either, whatever `x` is.
        let signs = matches!(t.kind(), k::MINUS | k::BANG | k::AND | k::ANDAND);
        let end = if m {
            None
        } else {
            self.ahead(|s| if signs { s.prom_unary(q) } else { s.prom_primary(q) })
        };
        let r = end.is_some_and(|end| !self.called_behind(end, p))
            || t.kind() == k::LB && self.prom_len(q, q + t.payload() + 1) == Some(0);
        self.p = p;
        // The next `&` would take it for its own.
        let unsure = std::mem::take(&mut self.unsure);
        (r || !unsure).then_some(r)
    }
    /// The same for what a `*` is of, at `q`, in so many `groups` that have nothing else.
    fn lent_lasts(&mut self, q: u32, groups: u32) -> Option<bool> {
        let g = self.g;
        let p = self.p;
        self.unsure = false;
        let end = self.ahead(|s| s.prom_unary(q));
        self.p = p;
        let unsure = std::mem::take(&mut self.unsure);
        let lasts = end.is_some_and(|end| {
            (end..end + groups).all(|q| matches!(g.tok(q).kind(), k::RP | k::NTC))
                && !self.called_behind(end + groups, p)
        });
        // A constant with a value that `prom_unary` knows nothing of.
        let lasts = lasts || self.in_const(q);
        (lasts || !unsure).then_some(lasts)
    }
    /// Is something called in what follows the constant that ends at `q`, as in `1.clone()` and `(|| 1)()`? Not the
    /// method whose name was read last, before the cursor `p`: the constant is what that borrows.
    fn called_behind(&self, mut q: u32, p: u32) -> bool {
        let g = self.g;
        while q < p {
            q = match g.tok(q).kind() {
                k::DOT if g.tok(q + 1).kind() == k::IDENT && matches!(g.tok(q + 2).kind(), k::LP | k::PATH) => {
                    let own = q + 2 == p || g.tok(q + 2) == k::PATH && g.skip_angles(q + 3) == p;
                    return !own;
                }
                k::DOT => q + 2,
                k::LB => q + g.tok(q).payload() + 1,
                k::LP => return true,
                _ => return false,
            };
        }
        false
    }
    /// Does the value of the operand that begins at `q`, of type `ty` and without lifetimes, end with its statement
    /// when a method borrows it? A constant does not.
    #[cold]
    #[inline(never)]
    pub(super) fn ends_soon(&mut self, q: u32, ty: Ty, m: bool) -> bool {
        let t = self.sh(ty);
        if self.cmode
            || t == t::NEVER
            || mods(t) != 0
            || self.is_var(t) && !matches!(self.lk_any(t), Lt::IntVar | Lt::FloatVar)
            || self.life_slots(t) != 0
        {
            return false;
        }
        self.lasts_or_not(q, m) == Some(false)
    }
    /// Is the operand that begins at `q`, of type `ty`, a constant that is promoted, and the method that is called at
    /// the cursor the first of it?
    #[cold]
    #[inline(never)]
    pub(super) fn lasting_recv(&mut self, q: u32, ty: Ty) -> bool {
        let g = self.g;
        let p = self.p;
        self.unsure = false;
        let end = self.ahead(|s| s.prom_primary(q));
        self.p = p;
        // Whatever is in a `const { .. }`: only its type could be against it.
        let plain = |me: &mut Self| {
            let mut ty = me.sh(ty);
            while let Lt::Array(el, _) = me.lk_any(ty) {
                ty = me.sh(el);
            }
            matches!(me.lk_any(ty), Lt::IntVar | Lt::FloatVar) || !ty.is_local() && !me.nd(ty) && !me.g.cells(ty)
        };
        let Some(mut e) = end.filter(|_| !self.unsure || plain(self)) else {
            return false;
        };
        while g.tok(e) == k::DOT && !matches!(g.tok(e + 2).kind(), k::LP | k::PATH) {
            e += 2;
        }
        g.tok(e) == k::DOT
            && (e + 2 == p
                || g.tok(e + 2) == k::PATH && matches!(g.tok(e + 3), k::LT | k::SHL) && g.skip_angles(e + 3) == p)
    }
    /// Reads ahead with `f`. What that asks of types is asked again when it is read for good; here not all of them are
    /// found.
    fn ahead<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = std::mem::take(&mut self.pending);
        let r = f(self);
        self.pending = old;
        r
    }
    /// The end of the operand at `q`, if it is constant. Its type goes to `pt`, or `!` if it is not known: for those
    /// that are not numbers an operator is a call.
    fn prom_unary(&mut self, q: u32) -> Option<u32> {
        let g = self.g;
        let p = q;
        let mut q = match g.tok(q).kind() {
            // Attributes on an argument that a macro passes on.
            k::HASH => {
                let after = self.prom_there(q);
                return if after > q { self.prom_unary(after) } else { None };
            }
            k::MINUS | k::BANG => return self.prom_unary(q + 1).filter(|_| self.number()),
            k::AND | k::ANDAND if g.tok(q + 1) != kw(s::MUT) => {
                let e = self.prom_unary(q + 1);
                self.pt = t::NEVER;
                return e.filter(|_| !self.unsure);
            }
            k::STAR => return self.prom_lent_on(q),
            _ => self.prom_primary(q)?,
        };
        let mut first = true;
        loop {
            q = match g.tok(q).kind() {
                k::DOT
                    if matches!(g.tok(q + 1).kind(), k::INT | k::FLOAT)
                        || g.tok(q + 1).kind() == k::IDENT && !matches!(g.tok(q + 2).kind(), k::LP | k::PATH) =>
                {
                    self.pt = self.prom_field(self.pt, g.tok(q + 1));
                    q + 2
                }
                // `Index::index` is a call.
                k::LB if mods(self.pt) == 0 && self.adt_of(self.pt).is_some() => return None,
                k::LB => {
                    let (el, n) = if mods(self.pt) != 0 {
                        (t::NEVER, None)
                    } else {
                        match self.lk_any(self.pt) {
                            Lt::Array(e, n) => (e, n.number()),
                            _ => (t::NEVER, None),
                        }
                    };
                    let n = if first { self.prom_len(p, q).or(n) } else { n };
                    let end = q + g.tok(q).payload();
                    // It must be known to be within.
                    let lit = g.tok(q + 1).kind() == k::INT && q + 2 == end;
                    let i = if lit {
                        g.tok(q + 1).payload() as i128
                    } else {
                        let known = self.prom_val(q + 1).filter(|e| e.0 == end);
                        if known.is_none() {
                            // For rustc this may be a constant: it works out `[1, 2][0 + 1]`, and `CONST[i]` always is
                            // one.
                            let of_const = first && crate::mac::path_start(g.tok(p));
                            self.unsure |= of_const || self.prom_expr(q + 1) == Some(end);
                        }
                        known?.1
                    };
                    if n.map_or(!lit, |n| i as u128 >= n as u128) {
                        return None;
                    }
                    self.pt = self.sh(el);
                    end + 1
                }
                k::DOT | k::LP | k::MACID | k::ODD => return None,
                _ => return Some(q),
            };
            first = false;
        }
    }
    /// The `*` at `q` of a constant pointer, where all that is done with it is to lend it on: `&*&1`, `&&(*"a")`. A
    /// value that is read through a pointer is not promoted.
    fn prom_lent_on(&mut self, q: u32) -> Option<u32> {
        let g = self.g;
        let mut to = q + 1;
        while matches!(g.tok(to).kind(), k::LP | k::NTO) {
            to += 1;
        }
        if !matches!(g.tok(to).kind(), k::AND | k::STR) {
            return None;
        }
        let (mut amp, mut groups) = (q - 1, 0);
        while matches!(g.tok(amp).kind(), k::LP | k::NTO) {
            (amp, groups) = (amp - 1, groups + 1);
        }
        if !matches!(g.tok(amp), k::AND | k::ANDAND) {
            return None;
        }
        let end = self.prom_unary(q + 1)?;
        self.pt = t::NEVER;
        let whole = (end..end + groups).all(|q| matches!(g.tok(q).kind(), k::RP | k::NTC));
        (whole && g.tok(end + groups) != k::DOT).then_some(end)
    }
    /// Is the operand of the single `&` in front of the cursor a `*x`, maybe in parentheses?
    fn lends_on(&self) -> bool {
        let mut q = self.p;
        while matches!(self.g.tok(q).kind(), k::LP | k::NTO) {
            q += 1;
        }
        self.g.tok(q) == k::STAR && self.g.tok(self.p - 1) != k::ANDAND
    }
    /// Has the last operand the type of a number, a `bool` or a `char`?
    fn number(&self) -> bool {
        (t::BOOL..t::STR).contains(&self.pt) || is_float(self.pt)
    }
    /// The type of field `f`, a name, number or two numbers, of `t`, also behind a reference.
    fn prom_field(&mut self, t: Ty, f: u32) -> Ty {
        let g = self.g;
        if f.kind() == k::FLOAT {
            let l = g.tok_text(f);
            return l
                .split('.')
                .fold(t, |t, n| n.parse().map_or(t::NEVER, |n| self.prom_field(t, tok(k::INT, n))));
        }
        let mut t = self.sh(t);
        while mods(t) != 0 {
            let (k, i) = self.der(t);
            if k > MUTREF {
                return t::NEVER;
            }
            t = self.sh(i);
        }
        let r = match self.lk_any(t) {
            Lt::Tuple(s) if f.kind() == k::INT && f.payload() < s.len() => self.telem(s, f.payload()),
            _ => {
                let Some(a) = self.adt_of(t) else { return t::NEVER };
                let (i, l) = self.prom_fields(a);
                let Some(x) = (if f.kind() == k::INT {
                    l.get(f.payload() as usize)
                } else {
                    l.iter().find(|x| x.name == f.payload())
                }) else {
                    return t::NEVER;
                };
                if i == 0 {
                    x.ty
                } else {
                    let gv = self.app_args(t);
                    let r = self.inst(x.ty, gv);
                    self.norm(r, false)
                }
            }
        };
        self.sh(r)
    }
    /// How many elements the constant operand `p..q` has, if it is an array that shows it.
    fn prom_len(&mut self, p: u32, q: u32) -> Option<u32> {
        let g = self.g;
        let (t, end) = (g.tok(p), q - 1);
        if t.kind() != k::LB || p + t.payload() != end {
            return None;
        }
        let (mut n, mut i, mut last) = (0, p + 1, k::COMMA);
        while i < end {
            last = g.tok(i);
            if last == k::HASH {
                return None;
            }
            if last == k::SEMI {
                return self
                    .prom_val(i + 1)
                    .filter(|e| e.0 == end)
                    .and_then(|e| u32::try_from(e.1).ok());
            }
            n += (last == k::COMMA) as u32;
            i += if matches!(last.kind(), k::LP | k::LB | k::LC | k::NTO) {
                last.payload() + 1
            } else {
                1
            };
        }
        Some(n + (last != k::COMMA) as u32)
    }
    fn prom_expr(&mut self, q: u32) -> Option<u32> {
        let g = self.g;
        let range = |q: u32| matches!(g.tok(q), k::DOT2 | k::DOT2EQ);
        let q = if range(q) { q } else { self.prom_ops(q)? };
        if !range(q) {
            return Some(q);
        }
        let e = if matches!(g.tok(q + 1).kind(), k::RP | k::RB | k::RC | k::NTC | k::COMMA | k::SEMI | k::EOF)
            || self.nostruct && g.tok(q + 1).kind() == k::LC
        {
            Some(q + 1)
        } else {
            self.prom_ops(q + 1)
        };
        self.pt = t::NEVER;
        e
    }
    fn prom_ops(&mut self, q: u32) -> Option<u32> {
        let g = self.g;
        let binary = |t: u32| {
            matches!(
                t.kind(),
                k::PLUS
                    | k::MINUS
                    | k::STAR
                    | k::SLASH
                    | k::PCT
                    | k::AND
                    | k::OR
                    | k::XOR
                    | k::SHL
                    | k::SHR
                    | k::EQEQ
                    | k::NE
                    | k::LT
                    | k::GT
                    | k::LE
                    | k::GE
            )
        };
        let mut lhs = q;
        let mut e = self.prom_cast(q)?;
        if !binary(g.tok(e)) {
            return Some(e);
        }
        while binary(g.tok(e)) {
            let (o, ty) = (g.tok(e), self.pt);
            if !self.number() || matches!(o, k::SLASH | k::PCT) && !is_float(ty) && !self.prom_div(lhs, e, ty) {
                return None;
            }
            lhs = e + 1;
            e = self.prom_cast(lhs)?;
            if !self.number() {
                return None;
            }
            if matches!(o, k::EQEQ | k::NE | k::LT | k::GT | k::LE | k::GE) {
                self.pt = t::BOOL;
            }
            // Not a constant any more, see `prom_div`.
            if matches!(o, k::STAR | k::SLASH | k::PCT) {
                lhs = NONE;
            }
        }
        Some(e)
    }
    fn number_or_open(&self, t: Ty) -> bool {
        let t = self.sh(t);
        is_int(t) || t.is_local() && matches!(self.lk_any(t), Lt::IntVar)
    }
    /// Does a closure stand here, maybe in parentheses?
    fn closure_at(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::LP {
            q += 1;
        }
        if self.g.tok(q) == kw(s::MOVE) {
            q += 1;
        }
        matches!(self.g.tok(q), k::OR | k::OROR)
    }
    /// An operand and the casts behind it.
    fn prom_cast(&mut self, q: u32) -> Option<u32> {
        let mut e = self.prom_unary(q)?;
        while self.g.tok(e) == kw(s::AS) {
            let from = self.pt;
            self.p = e + 1;
            let to = self.ty();
            // The address of something is not known.
            if to.is_prim()
                && !self.number()
                && !(mods(from) == 0 && self.adt_of(from).is_some_and(|a| self.g.adts[a].is_enum()))
            {
                return None;
            }
            // What `_` stands for is not known yet; for an integer it does not matter, and from a closure it is a
            // pointer to a fn.
            if !self.closure_at(q) && to.is_local() && !self.number_or_open(from) && self.is_var(self.sh(to)) {
                return None;
            }
            (self.pt, e) = (self.sh(to), self.p);
        }
        Some(e)
    }
    /// The end and the value of the operand at `q`, if it is just a constant or a literal, of an integer type.
    fn prom_val(&mut self, q: u32) -> Option<(u32, i128)> {
        let g = self.g;
        let t = g.tok(q);
        match t.kind() {
            k::LP | k::NTO => {
                let end = q + t.payload();
                return self.prom_val(q + 1).filter(|e| e.0 == end).map(|e| (end + 1, e.1));
            }
            k::INT => return Some((q + 1, t.payload() as i128)),
            k::INTBIG => return int_lit(g.lit(t.payload()), 0).map(|(v, _)| (q + 1, v as i128)),
            k::MINUS if matches!(g.tok(q + 1).kind(), k::INT | k::INTBIG) => {
                return self.prom_val(q + 1).map(|e| (e.0, -e.1))
            }
            k::MACID => return self.val_mac(q),
            _ if !crate::mac::path_start(t)
                || matches!(t.kind(), k::IDENT | k::KW)
                    && self.var_at(q, t.payload()) != 0
                    && g.tok(q + 1) != k::PATH =>
            {
                return None
            }
            _ => {}
        }
        self.p = q;
        let (v, ty) = match self.path() {
            P::Mac => return self.val_mac(q),
            P::MinMax(ty, max) => (
                match (ty, max) {
                    (t::I128, false) => i128::MIN,
                    (t::I128 | t::U128, true) => i128::MAX,
                    (_, false) => {
                        if is_signed(ty) {
                            -1i128 << (g.layout(ty).size * 8 - 1)
                        } else {
                            0
                        }
                    }
                    _ => u64::MAX as i128 >> (64 - g.layout(ty).size * 8 + is_signed(ty) as u32),
                },
                ty,
            ),
            P::Def(_, v) if dk(v) == d::CONST && !g.consts[ConstId::of(v)].kind.is_static() => {
                let c = &g.consts[ConstId::of(v)];
                if c.np == 0 {
                    if self.kclo && crate::ceval::active(g, ConstId::of(v)) {
                        return None;
                    }
                    crate::ceval::need(g, ConstId::of(v));
                    if !c.scalar.peek() {
                        return self.no_path();
                    }
                    (c.val.peek() as i128, c.ty.peek())
                } else {
                    let own = self.pty;
                    let (a, ty) = self.const_args(ConstId::of(v), own, q);
                    if !self.conc(a) {
                        return self.no_path();
                    }
                    let x = &g.kinsts[crate::ceval::inst(g, ConstId::of(v), a) as usize];
                    if !x.scalar {
                        return self.no_path();
                    }
                    (x.val as i128, self.sh(ty))
                }
            }
            _ => return self.no_path(),
        };
        self.targs.clear();
        self.tq.clear();
        is_int(ty).then_some((self.p, if is_signed(ty) { v } else { v as u64 as i128 }))
    }
    /// What the path just read had in angle brackets is not for the next one.
    fn no_path<T>(&mut self) -> Option<T> {
        self.targs.clear();
        self.tq.clear();
        None
    }
    fn val_mac(&mut self, q: u32) -> Option<(u32, i128)> {
        self.in_mac(q, |s, a, e| s.prom_val(a).filter(|r| r.0 == e))
            .map(|((_, v), after)| (after, v))
    }
    /// May the integer `lhs..o`, of type `ty`, be divided by what follows the `/` at `o`? That must be a number that is
    /// known, and if it is -1 the first as well.
    fn prom_div(&mut self, lhs: u32, o: u32, ty: Ty) -> bool {
        let Some((e, v)) = self.prom_val(o + 1) else {
            return false;
        };
        // Something may bind closer.
        if v == 0 || matches!(self.g.tok(e).kind(), k::DOT | k::LB | k::LP) || self.g.tok(e) == kw(s::AS) {
            return false;
        }
        if v != -1 {
            return true;
        }
        let least = -1i128 << (self.g.layout(ty).size * 8 - 1);
        lhs != NONE && self.prom_val(lhs).is_some_and(|(e, v)| e == o && v != least)
    }
    /// Behind the attributes at `q`, and what they leave out.
    #[cold]
    fn prom_there(&mut self, q: u32) -> u32 {
        let p = std::mem::replace(&mut self.p, q);
        self.elem();
        std::mem::replace(&mut self.p, p)
    }
    /// Expressions up to the closing bracket at `end`; their types go to `out`.
    fn prom_list(&mut self, mut q: u32, end: u32, out: &mut Vec<Ty>) -> Option<u32> {
        let ns = std::mem::replace(&mut self.nostruct, false);
        while q < end {
            if self.g.tok(q) == k::HASH {
                q = self.prom_there(q);
                continue;
            }
            let e = self.prom_expr(q).filter(|e| *e == end || self.g.tok(*e) == k::COMMA);
            q = match e {
                Some(e) => e + (e != end) as u32,
                _ => {
                    self.nostruct = ns;
                    return None;
                }
            };
            out.push(self.pt);
        }
        self.nostruct = ns;
        Some(end + 1)
    }
    /// A block of constants, of which the last is its value.
    fn prom_block(&mut self, q: u32) -> Option<u32> {
        let end = q + self.g.tok(q).payload();
        // An item: a `#[derive]` of it was dealt with when that was read.
        if self.g.tok(q + 1).kind() == k::HASH {
            return None;
        }
        let ns = std::mem::replace(&mut self.nostruct, false);
        let mut e = self.prom_expr(q + 1);
        while let Some(q) = e.filter(|q| self.g.tok(*q) == k::SEMI) {
            e = self.prom_expr(q + 1);
        }
        self.nostruct = ns;
        e.filter(|e| *e == end).map(|e| e + 1)
    }
    /// What `f` makes of the expansion `s..e` of the call of a macro whose path begins at `q`, and the end of the call.
    fn in_mac<R>(&mut self, q: u32, f: impl FnOnce(&mut Self, u32, u32) -> Option<R>) -> Option<(R, u32)> {
        let p = std::mem::replace(&mut self.p, q);
        let (s, e, after) = self.expand();
        self.p = p;
        self.early.push((q, (s, e, after)));
        self.x.depth += 1;
        let ns = std::mem::replace(&mut self.nostruct, false);
        let r = if s == e { None } else { f(self, s, e) };
        self.nostruct = ns;
        self.x.depth -= 1;
        r.map(|r| (r, after))
    }
    fn prom_mac(&mut self, q: u32) -> Option<u32> {
        self.in_mac(q, |s, a, e| s.prom_expr(a).filter(|r| *r == e)).map(|r| r.1)
    }
    /// Has the fn the attribute `rustc_promotable`?
    #[cold]
    fn marked_promotable(&self, f: FnId) -> bool {
        let q = self.g.fns[f].sig - 1;
        crate::attr::attr_of(self.g, q, "rustc_promotable") != crate::attr::head_of(self.g, q)
    }
    /// A closure that captures nothing is a constant.
    #[cold]
    fn prom_closure(&mut self, q: u32) -> Option<u32> {
        let g = self.g;
        let after = |q: u32| {
            q + if matches!(g.tok(q).kind(), k::LP | k::LB | k::LC | k::NTO) {
                g.tok(q).payload()
            } else {
                0
            } + 1
        };
        let from = q + (g.tok(q) == kw(s::MOVE)) as u32;
        let mut e = from + 1;
        if g.tok(from) == k::OR {
            while g.tok(e) != k::OR {
                if g.tok(e).kind() == k::EOF {
                    return None;
                }
                e = after(e);
            }
            e += 1;
        }
        let params = from..e;
        while !matches!(g.tok(e).kind(), k::COMMA | k::SEMI | k::RP | k::RB | k::RC | k::NTC | k::EOF) {
            e = if g.tok(e) == k::PATH && g.tok(e + 1) == k::LT {
                g.skip_angles(e + 1)
            } else {
                after(e)
            };
        }
        let own = |n: u32| params.clone().any(|q| g.tok(q) == tok(k::IDENT, n));
        // A name in a text with `{name}` counts, too.
        let taken = |s: &Self, q: u32| match g.tok(q).kind() {
            k::IDENT | k::KW => {
                let n = g.tok(q).payload();
                g.tok(q - 1) != k::DOT && g.tok(q + 1) != k::PATH && s.var_at(q, n) != 0 && !own(n)
            }
            k::STR => g.lit_str(q).split('{').skip(1).any(|x| {
                let x = &x[..x.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(x.len())];
                g.syms
                    .find(x)
                    .is_some_and(|n| s.scope.get(n as usize).is_some_and(|v| *v != 0) && !own(n))
            }),
            _ => false,
        };
        if (params.end..e).any(|q| taken(self, q)) {
            return None;
        }
        self.pt = t::NEVER;
        Some(e)
    }
    fn prom_primary(&mut self, q: u32) -> Option<u32> {
        let g = self.g;
        let t = g.tok(q);
        let end = q + t.payload();
        match t.kind() {
            k::OR | k::OROR => self.prom_closure(q),
            k::KW if t.payload() == s::MOVE && matches!(g.tok(q + 1), k::OR | k::OROR) => self.prom_closure(q),
            k::INT..=k::BYTE => {
                self.pt = match t.kind() {
                    k::FLOAT => t::F64,
                    k::CHAR => t::CHAR,
                    _ => t::I32,
                };
                Some(q + 1)
            }
            k::LC => self.prom_block(q),
            k::KW if t.payload() == s::SUPER && g.tok(q + 1) != k::PATH => None, // `super let`
            k::KW if t.payload() == s::UNSAFE && g.tok(q + 1).kind() == k::LC => self.prom_block(q + 1),
            // Whatever is in it. What type it has is not known yet, but what the borrow depends on is seen later.
            k::KW if t.payload() == s::CONST && g.tok(q + 1).kind() == k::LC => {
                let e = self.prom_block(q + 1);
                if e.is_none() {
                    (self.unsure, self.pt) = (true, t::NEVER);
                    return Some(q + 2 + g.tok(q + 1).payload());
                }
                e
            }
            // These choose nothing.
            k::KW if t.payload() == s::LOOP && g.tok(q + 1).kind() == k::LC && g.tok(q + 2) == kw(s::BREAK) => {
                let end = q + 1 + g.tok(q + 1).payload();
                self.prom_expr(q + 3)
                    .filter(|e| *e + (g.tok(*e) == k::SEMI) as u32 == end)
                    .map(|_| end + 1)
            }
            k::KW if t.payload() == s::MATCH => {
                let ns = std::mem::replace(&mut self.nostruct, true);
                let e = self.prom_expr(q + 1);
                self.nostruct = ns;
                let q = e.filter(|e| {
                    g.tok(*e).kind() == k::LC && g.tok(*e + 1) == kw(s::UNDERSCORE) && g.tok(*e + 2) == k::FATARROW
                })?;
                let end = q + g.tok(q).payload();
                self.prom_expr(q + 3)
                    .filter(|e| *e + (g.tok(*e) == k::COMMA) as u32 == end)
                    .map(|_| end + 1)
            }
            // An item in a block.
            k::MACID if t.payload() == s::MACRO_RULES => None,
            k::MACID => self.prom_mac(q),
            k::STR | k::BSTR => {
                self.pt = t::NEVER;
                Some(q + 1)
            }
            k::LP | k::NTO => {
                let mut l = vec![];
                let e = self.prom_list(q + 1, end, &mut l);
                if t.kind() == k::LP && (l.len() != 1 || g.tok(end - 1) == k::COMMA) {
                    self.pt = self.tuple(&l);
                }
                e
            }
            k::LB => {
                self.pt = t::NEVER;
                let a = if g.tok(q + 1) == k::HASH {
                    self.prom_there(q + 1)
                } else {
                    q + 1
                };
                if a >= end {
                    return Some(end + 1);
                }
                let e = self.prom_expr(a)?;
                let el = self.pt;
                if g.tok(e) != k::SEMI && e != end {
                    self.prom_list(e + 1, end, &mut vec![])?;
                }
                // One that is not known must not be asked for anyway.
                if el != t::NEVER {
                    let n = self.prom_len(q, end + 1).filter(|n| *n < Len::END);
                    self.pt = if let Some(n) = n {
                        self.newlt(Lt::Array(el, Len::of(n)))
                    } else {
                        t::NEVER
                    };
                }
                Some(end + 1)
            }
            k::KW if matches!(t.payload(), s::TRUE | s::FALSE) => {
                self.pt = t::BOOL;
                Some(q + 1)
            }
            _ if crate::mac::path_start(t) => {
                if matches!(t.kind(), k::IDENT | k::KW) && self.var_at(q, t.payload()) != 0 && g.tok(q + 1) != k::PATH {
                    return None;
                }
                self.p = q;
                let (td, vd) = match self.path() {
                    P::Def(a, b) => (a, b),
                    P::MinMax(ty, _) | P::Par(_, ty) => {
                        self.pt = self.sh(ty);
                        return Some(self.p);
                    }
                    P::SizeOf(_) if g.tok(self.p).kind() == k::LP && g.tok(self.p + 1) == k::RP => {
                        self.pt = t::USIZE;
                        return Some(self.p + 2);
                    }
                    P::Mac => return self.prom_mac(q),
                    _ => return self.no_path(),
                };
                let (q, u) = (self.p, g.tok(self.p));
                // `S { .. }` is the struct, also if there is a fn or a const of that name.
                let vd = if u.kind() == k::LC
                    && !self.nostruct
                    && matches!(dk(vd), d::FN | d::CONST)
                    && matches!(dk(td), d::TYPE | d::ALIAS)
                {
                    Def::NONE
                } else {
                    vd
                };
                if dk(vd) == d::CONST {
                    let c = &g.consts[ConstId::of(vd)];
                    let own = self.pty;
                    if c.kind.is_static() || self.kclo && c.np == 0 && crate::ceval::active(g, ConstId::of(vd)) {
                        self.targs.clear();
                        self.tq.clear();
                        return None;
                    }
                    // Until then its type may just be written, by a thread for another crate.
                    crate::ceval::need(g, ConstId::of(vd));
                    self.pt = if c.np == 0 || c.ty.peek().is_prim() {
                        c.ty.peek()
                    } else {
                        let ty = self.const_args(ConstId::of(vd), own, q).1;
                        let ty = self.norm(ty, false);
                        self.sh(ty)
                    };
                    self.targs.clear();
                    self.tq.clear();
                    return (c.ty.peek() != t::UNIT
                        && (!self.nd(c.ty.peek()) && !g.cells(c.ty.peek())
                            || c.np == 0 && !c.scalar.peek() && c.holds.peek() == 0))
                        .then_some(q);
                }
                let (td, vd) = if u.kind() == k::LC && !self.nostruct {
                    (self.unalias(td), braced(td, vd))
                } else {
                    (Def::NONE, vd)
                };
                let own = self.pty;
                self.pt = t::NEVER;
                let adt = match dk(vd) {
                    // Those that rustc marks as `rustc_promotable`.
                    d::FN if u.kind() == k::LP && g.tok(q + 1) != k::RP && g.in_core(g.fns[FnId::of(vd)].module) => {
                        self.targs.clear();
                        self.tq.clear();
                        let f = &g.fns[FnId::of(vd)];
                        if g.name(f.name) != "new"
                            || !matches!(self.adt_of(f.ret), Some(a)
                                if matches!(g.name(g.adts[a].name), "RawWakerVTable" | "RangeInclusive"))
                        {
                            return None;
                        }
                        return self.prom_list(q + 1, q + u.payload(), &mut vec![]);
                    }
                    d::FN if u.kind() == k::LP && g.tok(q + 1) == k::RP && g.in_core(g.fns[FnId::of(vd)].module) => {
                        self.targs.clear();
                        self.tq.clear();
                        self.pt = match g.name(g.fns[FnId::of(vd)].name) {
                            "size_of" | "align_of" => t::USIZE,
                            "min_value" | "max_value" => g.fns[FnId::of(vd)].ret,
                            "null" | "null_mut" => t::NEVER,
                            _ => return None,
                        };
                        return Some(q + 2);
                    }
                    // As it says itself: only a library may.
                    d::FN
                        if u.kind() == k::LP
                            && g.tok(q + 1) == k::RP
                            && g.fns[FnId::of(vd)].sig != 0
                            && self.marked_promotable(FnId::of(vd)) =>
                    {
                        self.targs.clear();
                        self.tq.clear();
                        self.pt = g.fns[FnId::of(vd)].ret;
                        return Some(q + 2);
                    }
                    // A unit struct may have a `Fn` trait, or a `Deref` to a fn, and so may the enum of a unit variant.
                    d::CTOR if u.kind() == k::LP && g.adts[AdtId::of(vd)].kind == Form::Unit => return self.no_path(),
                    d::VARIANT if u.kind() == k::LP && g.variants[di(vd)].kind == Form::Unit => return self.no_path(),
                    d::VARIANT => g.variants[di(vd)].adt,
                    d::CTOR => AdtId::of(vd),
                    // What an opaque type stands for is not known to constants.
                    d::FN if u.kind() != k::LP => {
                        let _: Option<()> = self.no_path();
                        return (g.fns[FnId::of(vd)].opaques.is_none()).then_some(q);
                    }
                    _ if td.is_some() && dk(td) == d::TYPE => match g.tys[td.ty()] {
                        Tk::Struct(a) | Tk::App(a, ..) => a,
                        _ => return self.no_path(),
                    },
                    _ => return self.no_path(),
                };
                if g.adts[adt].drop.is_some() {
                    self.targs.clear();
                    self.tq.clear();
                    return None;
                }
                let end = q + u.payload();
                let mut l = vec![];
                let kind = dk(vd) == d::CTOR || u.kind() == k::LC;
                // Its own arguments are found from what is in it.
                let me = if g.adts[adt].np == 0 {
                    g.adts[adt].ty
                } else if kind {
                    self.ctor(adt.def(), own).0
                } else {
                    t::NEVER
                };
                self.targs.clear();
                self.tq.clear();
                let r = match u.kind() {
                    k::LP => {
                        let r = self.prom_list(q + 1, end, &mut l);
                        if me.is_local() {
                            for (i, x) in l.iter().enumerate() {
                                self.prom_arg(me, tok(k::INT, i as u32), *x);
                            }
                        }
                        r
                    }
                    k::LC if td.is_some() || dk(vd) == d::VARIANT && !self.nostruct => {
                        let mut q = q + 1;
                        while q < end {
                            if g.tok(q) == k::HASH {
                                q = self.prom_there(q);
                                continue;
                            }
                            if g.tok(q) == k::DOT2 {
                                self.prom_expr(q + 1).filter(|e| *e == end)?;
                                break;
                            }
                            let f = g.tok(q);
                            if g.tok(q + 1) != k::COLON {
                                return None;
                            }
                            q = self.prom_expr(q + 2)?;
                            if me.is_local() {
                                let x = self.pt;
                                self.prom_arg(me, f, x);
                            }
                            if q < end {
                                if g.tok(q) != k::COMMA {
                                    return None;
                                }
                                q += 1;
                            }
                        }
                        Some(end + 1)
                    }
                    _ => Some(q),
                };
                self.pt = me;
                r
            }
            _ => None,
        }
    }
    /// Field `f` of the generic struct `me` is given something of type `x`.
    fn prom_arg(&mut self, me: Ty, f: u32, x: Ty) {
        let t = self.prom_field(me, f);
        if x != t::NEVER && self.is_var(t) {
            self.unify(t, x);
        }
    }
    /// The block, or if `one` the operand, at the cursor, read as a constant.
    #[cold]
    #[inline(never)]
    pub(super) fn apart(&mut self, want: Ty, one: bool) -> E {
        use std::mem::{replace, take};
        let g = self.g;
        let tk = self.p;
        let want = if want == Ty::NONE && !one {
            self.newvar(false)
        } else {
            want
        };
        // In a branch that is not taken it must have one.
        let off = self.dead
            && (self.cold == NONE
                || self.b.insts[(self.cold as usize).min(self.b.insts.len())..]
                    .iter()
                    .any(|i| matches!(i.op, op::JMP | op::RET | op::RETG | op::TRAP)));
        let mut inner = self.pool.pop().unwrap_or_default();
        inner.clear();
        let outer = replace(&mut self.b, inner);
        let flow = (
            self.block_start,
            self.last_call,
            self.last_side,
            self.dead,
            self.div,
            self.nostruct,
            (self.cmode, self.kctx),
            self.holes,
            std::mem::replace(&mut self.cold, NONE),
            std::mem::take(&mut self.cmut),
        );
        let saved =
            (self.ret, self.rdst, self.gret, take(&mut self.loopstack), take(&mut self.cx), self.tagc, self.bind_base);
        let up = (self.incl, self.fast, self.vbase, self.dr, take(&mut self.d), self.other_body());
        (
            self.block_start,
            self.last_call,
            self.last_side,
            self.dead,
            self.div,
            self.nostruct,
            (self.cmode, self.kctx),
        ) = (0, 0, 0, false, false, one && flow.5, (true, true));
        (self.ret, self.rdst, self.gret, self.tagc, self.incl, self.fast, self.dr) =
            (Ty::NONE, ND, NOREF, NOTAG, false, 0, self.bdr || self.tl_on && !one);
        self.whalf.0 = NOREF;
        self.d.el.0 = NOREF;
        if self.dr {
            self.reset_drops();
        }
        // Variables are not to be seen in here, macros are.
        let mac = g.nsym.peek();
        let mark = self.undo.len();
        let mut hid: Vec<(u32, u32)> = vec![];
        for i in 0..mark {
            let n = self.undo[i].0;
            if n as usize != mac && !hid.iter().any(|h| h.0 == n) {
                hid.push((n, replace(&mut self.scope[n as usize], 0)));
            }
        }
        let prom = (replace(&mut self.prom, one), take(&mut self.over));
        let odds = self.odds.len();
        let (ty, known) = self.const_expr(want, one, !one);
        if self.odds.len() > odds {
            self.settle_odds(odds);
        }
        let over = replace(&mut self.over, prom.1);
        self.prom = prom.0;
        let ty = if one { ty } else { want };
        for (n, v) in hid {
            self.scope[n as usize] = v;
        }
        let plain = known.filter(|_| !self.gener && self.b.insts.iter().all(|i| i.op == op::NOP));
        if plain.is_none() {
            self.store_init(ty);
            if self.bdr {
                self.elab();
            }
        }
        let body = replace(&mut self.b, outer);
        self.whalf.0 = NOREF;
        (self.ret, self.rdst, self.gret, self.loopstack, self.cx, self.tagc, self.bind_base) = saved;
        let cmut = self.cmut;
        (
            self.block_start,
            self.last_call,
            self.last_side,
            self.dead,
            self.div,
            self.nostruct,
            (self.cmode, self.kctx),
            self.holes,
            self.cold,
            self.cmut,
        ) = flow;
        self.this_body(up.5);
        (self.incl, self.fast, self.vbase, self.dr, self.d) = (up.0, up.1, up.2, up.3, up.4);
        if over && !self.dead {
            self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
            self.tell(pn::EXPLICIT);
            self.dead = true;
        }
        // A part of a constant keeps its place in it, and with that the alignment of the whole.
        if let Some((p, o)) = self.within.take() {
            if body.insts.iter().all(|i| !matches!(i.op, op::CALL | op::TRAP)) && !over {
                self.pool.push(body);
                return E::new(ty, L(p, o));
            }
        }
        if let Some(v) = plain {
            self.pool.push(body);
            return E::new(ty, S(self.imm(v)));
        }
        let np = self.psc.len() as u32;
        let c = g.new_const(Konst {
            name: if one { s::REF } else { s::UNDERSCORE },
            module: self.module,
            self_ty: Ty::NONE,
            tok: tk,
            ty: Told::new(Ty::NONE),
            state: Told::new(ValueIs::Evaluating),
            kind: ConstKind::Const,
            unsaf: false,
            val: Told::new(0),
            obj: Told::new(0),
            scalar: Told::new(false),
            holds: Told::new(0),
            import: ExternalBits::NONE,
            igt: 0,
            home: HomeBits::OWN,
            np,
            b0: 0,
            nb: 0,
            vis: Told::new(0),
            tls: false,
        });
        self.iconsts.push(IConst { c, ty, tok: tk, body, off, cmut });
        let l: Vec<Ty> = (0..np).map(|i| Ty::param(i)).collect();
        let a = self.intern_tuple(&l);
        let r = self.raw(op::ACADDR, Mode::NONE, t::USIZE, c.bits(), a.bits());
        self.roots.push((r, ty));
        E::new(ty, L(r, 0))
    }
    /// An operator on numbers that are known overflows, in a constant.
    #[cold]
    #[inline(never)]
    pub(super) fn fails(&mut self, why: impl FnOnce(&Self) -> String) {
        if !self.prom {
            let m = why(self);
            self.err(m);
        }
        self.over = true;
    }
    /// Types are known now. Those outside of generic fns get their values, the others are kept for the instances.
    #[cold]
    #[inline(never)]
    pub(super) fn finish_consts(&mut self) {
        let g = self.g;
        for mut c in std::mem::take(&mut self.iconsts) {
            let ty = self.norm(c.ty, true);
            if ty.is_local() {
                fail(c.tok, "type annotations needed");
            }
            std::mem::swap(&mut self.b, &mut c.body);
            self.b.ltres = std::mem::take(&mut c.body.ltres);
            self.p = c.tok;
            self.unsolved();
            self.settle_calls();
            let k = &g.consts[c.c];
            k.ty.set(ty);
            if k.np != 0 {
                self.b.settle(g);
            }
            c.body.ltres = std::mem::take(&mut self.b.ltres);
            if k.np != 0 {
                g.kbodies.row(c.c).set(self.b.keep(g));
            }
            std::mem::swap(&mut self.b, &mut c.body);
            if k.np == 0 && !c.off {
                c.body.ltres.clone_from(&self.b.ltres);
                crate::ceval::settle_value(g, c.c, &mut c.body, c.cmut, self.opqs);
            }
            k.state.set(ValueIs::Known);
            self.pool.push(c.body);
        }
        crate::ceval::later(g);
    }
}
impl<'g> Fx<'g> {
    /// How many parameters struct `a` has, and its fields.
    fn prom_fields(&self, a: AdtId) -> (u32, &'g [Field]) {
        let g = self.g;
        crate::ceval::fields(g, a);
        let a = &g.adts[a];
        (a.np as u32, g.fields.slice(a.fields as usize, a.nfields as usize))
    }
}
