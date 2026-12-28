//! Blocks, statements and `let`, and which names are there until where.
use super::*;

impl<'g> Fx<'g> {
    pub fn pop_scope(&mut self, mark: usize) {
        if self.coro.out != Ty::NONE {
            self.scope_ends(mark);
        }
        if self.tl_on && self.undo.len() > mark {
            self.tl_dead(mark);
        }
        while self.undo.len() > mark {
            let (s, o) = self.undo.pop().unwrap();
            self.scope[s as usize] = o;
        }
    }
    #[cold]
    fn name_local(&mut self, v: V) {
        let l = match v {
            Var(l) => l as usize,
            L(r, _) | M(r, _) if rk(r) == ADDR => ri(r),
            // A parameter that is given by its address.
            L(r, _) if rk(r) == LOC && self.b.params.iter().any(|p| (p & 0x3fff_ffff) as usize == ri(r)) => {
                return self.room.named.push((ri(r) as u32, self.room.bound_at));
            }
            _ => return,
        };
        self.room.named.push((l as u32, self.room.bound_at));
        if self.cmode {
            self.b.locals[l].flags |= NAMED;
        }
    }
    /// The place `p` is a temporary for the value of the expression that ends before the cursor.
    #[cold]
    pub(crate) fn name_temp(&mut self, p: Ref) {
        if matches!(rk(p), LOC | ADDR) && self.p < crate::X0 {
            let start = crate::attr::start_of(self.g, self.p);
            let is_base = self.g.tok(start) == k::DOT2;
            self.temps.push((ri(p) as u32, start + is_base as u32));
        }
    }
    /// The address `v` that a `&` to a value of type `t` gives in a constant: nobody may write through that, unless
    /// there is a cell in it.
    pub(super) fn not_written(&mut self, v: V, t: Ty) -> V {
        let (g, t) = (self.g, self.sh(t));
        let has_none = if t.is_local() {
            mods(t) != 0 || matches!(self.lk(t), Lt::IntVar | Lt::FloatVar)
        } else {
            !g.hasp(t) && !g.hasj(t) && !g.cells(t)
        };
        match v {
            S(p) if rk(p) != OBJ && has_none => {
                // A value of its own, as others may write through what `p` was made of.
                let zero = self.imm(0);
                let own = self.e2(op::WADD, t::USIZE, p, zero);
                self.u(own);
                self.raw(op::NOP, Note::Unwritable.into(), t::USIZE, own, 0);
                S(own)
            }
            _ => v,
        }
    }
    /// A temporary that nothing extends is borrowed at `at` in a constant, by `&mut` if `m`: it is gone in the end,
    /// unless it is promoted, as all are that can be.
    #[cold]
    pub(super) fn brief(&mut self, e: E, at: V, m: bool) {
        if matches!(e.v(), L(..) | Var(_) | F(..)) {
            return;
        }
        if let S(p) = at {
            if rk(p) == ADDR {
                self.b.locals[ri(p)].flags |= if m { BRIEF | NAMED } else { BRIEF };
            }
        }
    }
    /// Where the local that is at `r` got its name, or else `or`.
    #[cold]
    pub(super) fn named_at(&self, r: Ref, or: u32) -> u32 {
        if matches!(rk(r), LOC | ADDR) {
            self.named.iter().rev().find(|n| n.0 as usize == ri(r)).map_or(or, |n| n.1)
        } else {
            or
        }
    }
    /// Where the name of local `i` is.
    pub(crate) fn name_of_local(&self, i: usize) -> Option<u32> {
        self.named.iter().rev().find(|n| n.0 as usize == i).map(|n| n.1)
    }
    pub(super) fn push_var(&mut self, sym: u32, ty: Ty, v: V) {
        if self.cmode | self.kctx || self.g.growing.peek() {
            self.name_local(v);
        }
        if let Some(l) = &mut self.room.lnt {
            l.var(self.room.vars.len(), sym);
        }
        if self.telling {
            self.room.let_types.push((self.room.bound_at, ty));
        }
        self.vars.push(E::new(ty, v));
        self.room.undo.push((sym, self.room.scope[sym as usize]));
        self.scope[sym as usize] = self.vars.len() as u32;
    }

    // ---- blocks and statements
    #[inline]
    pub(crate) fn block(&mut self, want: Ty, dst: Dst) -> E {
        let want =
            if !want.is_prim() && want != Ty::NONE && self.unsized_(want) && !matches!(self.lk_any(want), Lt::Slice(_))
            {
                Ty::NONE
            } else {
                want
            };
        if self.inner {
            self.block_items(want, dst)
        } else {
            self.block_(want, dst)
        }
    }
    /// A block that may have items in it: their names hide variables around it.
    #[cold]
    fn block_items(&mut self, want: Ty, dst: Dst) -> E {
        let m = self.g.names.get(0, BLOCK | self.p).ty;
        if m.is_none() {
            return self.block_(want, dst);
        }
        let (old, mark) = (std::mem::replace(&mut self.module, di(m) as u32), self.undo.len());
        for i in 0..mark {
            let sym = self.undo[i].0;
            if self.scope[sym as usize] != 0 && !matches!(dk(self.g.names.get(self.module, sym).val), 0 | d::IMPORT) {
                self.room.undo.push((sym, self.room.scope[sym as usize]));
                self.scope[sym as usize] = 0;
            }
        }
        // So do parameters of the fn behind items of the same name.
        let mut hid = vec![];
        for i in 0..self.psc.len() {
            let (sym, _, c) = self.psc[i];
            if sym != s::SELFTY
                && sym != opaque::NONAME
                && self.lookup(self.module, sym, (c != cgen::NO_CONST) as usize).is_some()
            {
                self.psc[i].0 = opaque::NONAME;
                hid.push((i, sym));
            }
        }
        let (from, outer) = (self.room.p, std::mem::replace(&mut self.room.tl.block, self.room.module));
        let r = self.block_(want, dst);
        self.tl.block = outer;
        if self.tl_on {
            self.room.tl.mods.push((from, self.room.p, self.room.module));
        }
        for (i, sym) in hid {
            self.psc[i].0 = sym;
        }
        self.pop_scope(mark);
        self.module = old;
        r
    }
    #[inline(never)]
    fn block_(&mut self, want: Ty, dst: Dst) -> E {
        if self.dr {
            self.block1::<true>(want, dst)
        } else {
            self.block1::<false>(want, dst)
        }
    }
    pub(super) fn block1<const DR: bool>(&mut self, want: Ty, dst: Dst) -> E {
        // `end`, `want` and `dst` change while the expansions of macros that are statements are read in place: `up` is
        // their number.
        let mut end = self.p + self.t().payload();
        let open = self.p;
        let close = end; // `end` stops before statements at the end that a `cfg` cuts out
        let (mut want, mut dst, mut up) = (want, dst, 0);
        if self.t().kind() != k::LC {
            self.err("expected `{`");
        }
        self.p += 1;
        let mark = self.undo.len();
        let ns = std::mem::replace(&mut self.nostruct, false);
        let mut r = Self::unit();
        let (mut tail, mut tk) = (false, close);
        let div = std::mem::take(&mut self.div);
        let (m, ext, under, term) = if DR {
            (self.due(), std::mem::take(&mut self.d.ext), self.d.tail, self.d.term)
        } else {
            (0, false, 0, Default::default())
        };
        let mut s0 = m;
        let y24 = DR && self.y24(open);
        let mut passing = self.tl.brief.len() as u32;
        if self.g.lines {
            self.ends.push((m as u32, m as u32, close));
        }
        // In a coroutine: the first local of the statement, and where that begins.
        let mut own = (usize::MAX, 0);
        loop {
            if self.coro.out != Ty::NONE {
                if own.0 != usize::MAX && !matches!(self.g.tok(own.1), x if x == kw(s::LET) || x == kw(s::SUPER)) {
                    self.temps_end(own.0);
                }
                own = (self.b.locals.len(), self.p);
            }
            if self.p >= end {
                if up == 0 {
                    break;
                }
                if self.p != end {
                    self.err("unexpected token");
                }
                let f = self.leave_mac(1);
                (self.p, end, want, dst) = (f.after, f.end, f.want, f.dst);
                up -= 1;
                continue;
            }
            if self.cmode {
                let m = (self.pos(), self.p);
                self.marks.push(m);
            }
            if self.tl_on {
                self.tl.flush();
                self.tl_unused();
                self.room.tl.passed(&mut passing, self.room.p);
                if self.div {
                    self.room.tl.put(trail::K::Stop, 0, self.room.p, 0, 0);
                }
            }
            if DR {
                self.end_stmt(s0);
                s0 = self.due();
                let last = self.is_last(end) && (up == 0 || self.up.last().unwrap().last);
                self.d.ext = ext && last;
                if last && y24 {
                    self.term(end);
                } else {
                    self.d.term.st = 0;
                }
                self.d.tail = if !last || y24 {
                    s0 as u32
                } else if under == drops::LABT {
                    under
                } else {
                    under.min(m as u32)
                };
            }
            if self.g.lines {
                let i = self.pos();
                self.line(self.p, i);
                if let Some(x) = self.ends.last_mut() {
                    x.1 = s0 as u32;
                }
            }
            let (t, at) = (self.t(), self.p);
            if let Some(l) = &mut self.room.lnt {
                if !matches!(t, k::SEMI | k::HASH) {
                    l.statement(self.g, at, self.room.div);
                }
            }
            if matches!(t, k::SEMI | k::HASH) {
                if t == k::SEMI {
                    self.p += 1;
                } else {
                    end = self.attr_stmt(end);
                }
                continue;
            }
            if t == kw(s::LET) {
                let at = self.p;
                self.let_::<DR>();
                if self.huge {
                    self.too_big(at);
                }
                if DR {
                    s0 = self.due();
                }
                continue;
            }
            if t == kw(s::SUPER) && self.peek(1) == kw(s::LET) {
                self.super_let(m, ext, under);
                passing = self.tl.brief.len() as u32;
                if DR {
                    s0 = self.due();
                }
                continue;
            }
            if ((t.kind() == k::KW || t == UNI) && is_among(t, ITEMS | 1 << s::PUB | 1 << s::UNSAFE | 1 << s::ASYNC)
                || t == tok(k::IDENT, s::AUTO)
                || t == GENI)
                && self.g.item_at(at)
            {
                if up != 0 && at >= self.g.mac.xitems.load(std::sync::atomic::Ordering::Relaxed) || !self.inner {
                    self.no_item_here(at);
                }
                if t == kw(s::USE) {
                    self.local_use(at + 1);
                }
                self.p = self.g.skip_item(at);
                continue;
            }
            if self.is_blocklike(self.p) {
                let last = (want != Ty::NONE || dst.p != NOREF) && {
                    let q = self.stmt_end(self.p);
                    if self.g.tok(q) == k::HASH && self.off_from(q, end) {
                        end = q;
                    }
                    q == end
                };
                let (w, d) = if !last {
                    (Ty::NONE, ND)
                } else if want == t::UNIT {
                    (want, ND)
                } else {
                    (want, dst)
                };
                let m0 = self.mark();
                let (longer, brief) = (self.tl.longer.len(), self.tl.brief.len());
                let mut e = self.primary(w, d);
                if self.t() == k::HASH && self.off_from(self.p, end) {
                    end = self.p;
                }
                if self.t() == k::DOT || self.t() == odd::QUEST {
                    e = self.postfix::<DR>(e, Ty::NONE, at);
                    e = self.binary_since::<DR>(e, 1, w, (s0, longer, brief), at);
                    if self.t().wrapping_sub(k::EQ) <= k::OREQ - k::EQ {
                        self.rewind(&m0);
                        e = self.expr1::<DR>(w, d);
                    }
                } else {
                    if self.p == end {
                        if up != 0 && self.stmt_value::<DR>(e, up) {
                            continue;
                        }
                        r = e;
                        tail = true;
                        tk = at;
                        break;
                    }
                    if self.t() != k::SEMI {
                        let ty = self.sh(e.ty());
                        if ty != t::UNIT && ty != t::NEVER && !self.unify(ty, t::UNIT) {
                            let m = format!("expected `()`, found `{}`", self.tn(ty));
                            mismatched(self.value_at(at).unwrap_or(self.p), m);
                        }
                        continue;
                    }
                    self.p += 1;
                    self.discard::<DR>(e);
                    continue;
                }
                if self.p == end {
                    if up != 0 && self.stmt_value::<DR>(e, up) {
                        continue;
                    }
                    r = e;
                    tail = true;
                    tk = at;
                    break;
                }
                self.want(k::SEMI, "`;`");
                self.discard::<DR>(e);
                continue;
            }
            // A block that is a fragment of a macro ends the statement as one that is written there.
            if t.kind() == k::NTO {
                let close = at + t.payload();
                if close + 1 != end
                    && !matches!(self.g.tok(close + 1), k::SEMI | k::DOT | odd::QUEST)
                    && self.g.is_block(at + 1, close)
                {
                    let e = self.primary(Ty::NONE, ND);
                    let ty = self.sh(e.ty());
                    if ty != t::UNIT && ty != t::NEVER && !self.unify(ty, t::UNIT) {
                        let m = format!("expected `()`, found `{}`", self.tn(ty));
                        mismatched(at + 1, m);
                    }
                    continue;
                }
            }
            // A call, or a path to one: core has macros, so there always are some.
            if self.macs && (t.kind() == k::MACID || t == k::PATH || self.peek(1) == k::PATH) {
                match self.mac_stmt(end, up, want, dst) {
                    0 => {}
                    1 => continue,
                    e => {
                        end = e;
                        up += 1;
                        if !self.up.last().unwrap().last {
                            (want, dst) = (Ty::NONE, ND);
                        }
                        continue;
                    }
                }
            }
            // Only the tail expression sees the expected type; for others it could cause wrong coercions.
            let is_tail = want != Ty::NONE && want != t::UNIT || dst.p != NOREF;
            let is_tail = is_tail && self.is_tail(end);
            let e = if is_tail {
                self.expr1::<DR>(want, dst)
            } else {
                self.expr1::<DR>(Ty::NONE, ND)
            };
            if self.p == end {
                if up != 0 && self.stmt_value::<DR>(e, up) {
                    continue;
                }
                r = e;
                tail = true;
                tk = at;
                break;
            }
            if t.kind() == k::NTO && self.t() != k::SEMI && self.is_whole_block(at) {
                let ty = self.sh(e.ty());
                if ty != t::UNIT && ty != t::NEVER && !self.unify(ty, t::UNIT) {
                    let m = format!("expected `()`, found `{}`", self.tn(ty));
                    mismatched(at, m);
                }
            } else {
                self.want(k::SEMI, "`;` or `}`");
                if self.telling && self.p == end {
                    self.room.given_up.push((self.room.p - 1, e.ty()));
                }
            }
            self.discard::<DR>(e);
        }
        if up != 0 {
            let f = self.leave_mac(up);
            (want, dst) = (f.want, f.dst);
        }
        if self.tl_on {
            if tail {
                self.tl_coerce(want);
                self.tl_value(r.ty());
                self.tl_ends(r.ty());
                if y24 {
                    self.room.tl.passed(&mut passing, self.room.p);
                } else {
                    self.tl.rest = passing;
                }
            } else {
                self.tl.flush();
                self.tl_unused();
                self.room.tl.passed(&mut passing, self.room.p);
                if self.div {
                    self.room.tl.put(trail::K::Stop, 0, self.room.p, 0, 0);
                }
            }
        }
        if DR && !tail {
            self.end_stmt(s0);
            s0 = self.due();
        }
        if tail {
            self.gives(r, want);
            // The value of a block is not the place its tail names: copy unless the consumer is about to.
            let place = matches!(r.v(), L(..))
                || matches!(r.v(), M(p, _) if rk(p) == OBJ || DR && self.due() > m && self.through(p));
            r = self.pre(r);
            if place && (dst.p == NOREF || DR && self.due() > m) {
                if let M(..) = r.v() {
                    if dst.p == NOREF {
                        r = self.temp(r);
                        let v = self.pre(r).v();
                        r.set_v(v);
                    } else {
                        if want != Ty::NONE && self.convertible(want) {
                            r = self.coerce(r, want);
                        }
                        self.put(dst, r);
                        r.set_v(Done);
                    }
                }
            }
            if let J(..) = r.v() {
                r = self.rv(r);
            }
            if want != Ty::NONE && mods(self.sh(r.ty())) != 0 && !self.unsized_(want) {
                self.p = tk;
                r = self.coerce(r, want);
            }
        } else if self.div {
            r = Self::never();
        }
        if DR {
            if y24 {
                self.leave(m);
            } else if s0 > m {
                self.leave_to(m, s0);
            }
            (self.d.tail, self.d.term) = (under, term);
            if !ext && self.due() > m {
                self.end_super(m);
            }
        }
        if self.g.lines {
            self.ends.pop();
        }
        self.pop_scope(mark);
        self.nostruct = ns;
        self.div |= div;
        // What the statements in it said of `told` was only for them.
        if let Some(l) = self.lnt.as_mut().filter(|_| div) {
            l.told = true;
        }
        (self.p, self.tail) = (close + 1, tk);
        r
    }
    /// Reads attributes in front of a statement and skips it if they cut it out; else skips only them. Returns the end
    /// of the block, or where the statement ends if all after it is cut out: then its value is that of the block.
    #[cold]
    #[inline(never)]
    fn attr_stmt(&mut self, end: u32) -> u32 {
        let (g, off) = (self.g, |r: &crate::attributes::Attributes| r.cut_out());
        if g.tok(self.p + 1) == k::BANG && g.tok(self.p - 1).kind() == k::LC {
            let (q, r) = crate::collect::inner(g, self.p);
            if off(&r) {
                fail(self.p, "unsupported: `#![cfg]` here");
            }
            self.p = q;
            return end;
        }
        // Before an empty statement they mean nothing, if that is all of a `$s:stmt`.
        if self.p >= crate::load::X0 {
            let mut q = self.p;
            while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
                q += 2 + g.tok(q + 1).payload();
            }
            // A single token has no group around it: that one was not written where the attributes were.
            let is_given = g.ctx(q).is_none() || g.ctx(q) != g.ctx(self.p);
            if g.tok(q) == k::SEMI && is_given || g.tok(q).kind() == k::NTO && g.tok(q + 1) == k::SEMI {
                self.p = q;
                return end;
            }
        }
        let (q, r) = crate::collect::stmt_attrs(g, self.p);
        if q >= end || g.tok(q) == k::SEMI {
            fail(q - 1, "expected statement after outer attribute");
        }
        if off(&r) {
            if g.belongs_to_operand(q, end) {
                g.needs(self.p, crate::mac::EXPRA);
                self.err("`cfg` is not supported in this position");
            }
            self.p = g.cut_stmt(q, end);
            return end;
        }
        if r.foreign() {
            self.derived_macs(self.p, q);
        }
        self.p = q;
        let e = g.skip_stmt(q, end);
        if e >= end || self.off_from(e, end) {
            e
        } else {
            end
        }
    }
    /// Does a `cfg` cut out all statements from `z` to `end`? The one before them is the last one then.
    #[cold]
    fn off_from(&self, mut z: u32, end: u32) -> bool {
        let g = self.g;
        if z >= end {
            return false;
        }
        while z < end {
            if g.tok(z) != k::HASH {
                return false;
            }
            let (q, r) = crate::collect::stmt_attrs(g, z);
            if !r.cut_out() {
                return false;
            }
            z = g.skip_stmt(q, end);
        }
        true
    }
    /// Was the statement at `q`, which ended at the cursor, a fragment of a macro that is a block, `if` or the like?
    /// That needs no `;`.
    #[cold]
    fn is_whole_block(&self, mut q: u32) -> bool {
        if q + self.g.tok(q).payload() + 1 != self.p {
            return false;
        }
        while self.g.tok(q).kind() == k::NTO {
            q += 1;
        }
        self.is_blocklike(q) && self.g.tok(self.stmt_end(q)).kind() == k::NTC
    }
    /// Is the cursor in a fragment of a macro that begins a statement?
    #[cold]
    /// Before the brackets of a macro's arguments that begin at the cursor.
    pub(crate) fn unwrapped(&self) -> u32 {
        let mut q = self.p;
        while self.g.tok(q - 1).kind() == k::NTO {
            q -= 1;
        }
        q
    }
    pub(super) fn starts_stmt(&self) -> bool {
        let mut q = self.p - 1;
        while self.g.tok(q).kind() == k::NTO {
            q -= 1;
        }
        q + 1 != self.p && matches!(self.g.tok(q).kind(), k::LC | k::SEMI)
    }
    /// Force side effects of a pending bool.
    pub(super) fn discard<const DR: bool>(&mut self, e: E) {
        if self.lnt.is_some() {
            self.unused_value(e);
        }
        if let L(p, o) = e.v() {
            if !self.dead && mods(e.ty()) == 0 {
                self.unowned(p, o, e.ty());
            }
        }
        if self.incl {
            self.note_value(e);
        }
        if DR {
            return self.drop_unused(e);
        }
        if let J(..) = e.v() {
            self.rv(e);
        }
    }
    /// Is the static just read all that `&raw` takes the address of, also as a fragment? Then it is not used.
    #[cold]
    pub(super) fn raw_static(&self) -> bool {
        let mut q = self.p;
        while self.g.tok(q).kind() == k::NTC {
            q += 1;
        }
        self.rawp < self.p
            && !matches!(self.g.tok(q).kind(), k::DOT | k::LB)
            && !(self.rawp..self.p)
                .any(|q| !matches!(self.g.tok(q).kind(), k::IDENT | k::PATH | k::KW | k::NTO | k::NTC))
    }
    pub(super) fn is_tail(&self, end: u32) -> bool {
        let mut q = self.p;
        while q < end {
            let t = self.g.tok(q);
            match t.kind() {
                k::LP | k::LB | k::LC => q += t.payload(),
                k::SEMI => return false,
                _ => {}
            }
            q += 1;
        }
        true
    }
    /// The same, when a block-like expression at the cursor may be a statement without `;`.
    pub(super) fn is_last(&self, end: u32) -> bool {
        if self.is_blocklike(self.p) {
            let q = self.stmt_end(self.p);
            return q == end
                || matches!(self.g.tok(q), k::DOT | odd::QUEST) && self.is_tail(end)
                || self.g.tok(q) == k::HASH && self.off_from(q, end);
        }
        self.is_tail(end)
    }
    /// End of the block-like expression starting at `q`. In a head, a `{` where an operand is due opens a
    /// nested block; any other one is the body.
    pub(super) fn stmt_end(&self, mut q: u32) -> u32 {
        if self.g.tok(q).kind() == k::LIFE {
            q += 2;
        }
        loop {
            let t = self.g.tok(q);
            if t.kind() != k::LC {
                q += 1;
            }
            let mut due = t.kind() == k::KW && matches!(t.payload(), s::IF | s::MATCH | s::WHILE | s::FOR);
            if t == kw(s::FOR) {
                q = self.pat_end(q, kw(s::IN));
            }
            loop {
                let t = self.g.tok(q);
                match t.kind() {
                    k::LC => {
                        q += t.payload() + 1;
                        if !due {
                            break;
                        }
                        due = false;
                    }
                    k::LP | k::LB | k::NTO => {
                        q += t.payload() + 1;
                        due = false;
                    }
                    k::EOF | k::RC => return q,
                    k::KW => match t.payload() {
                        // Not in `as *const T`, `&raw const` and `as unsafe fn()`.
                        x if matches!(x, s::IF | s::MATCH | s::WHILE | s::FOR | s::LOOP | s::TRY)
                            || matches!(x, s::UNSAFE | s::CONST) && self.g.tok(q + 1).kind() == k::LC =>
                        {
                            q = self.stmt_end(q);
                            due = false;
                        }
                        s::LET => q = self.pat_end(q, k::EQ),
                        // A type, whose `<` is none of an operator.
                        s::AS => {
                            q += 1;
                            while matches!(self.g.tok(q).kind(), k::STAR | k::AND | k::LIFE)
                                || self.g.tok(q) == kw(s::CONST)
                                || self.g.tok(q) == kw(s::MUT)
                            {
                                q += 1;
                            }
                            if self.g.tok(q).kind() == k::IDENT {
                                q += 1;
                                while self.g.tok(q) == k::PATH && self.g.tok(q + 1).kind() == k::IDENT {
                                    q += 2;
                                }
                                if self.at_lt(q - self.p) {
                                    q = self.g.skip_angles(q);
                                }
                            }
                            due = false;
                        }
                        x => {
                            q += 1;
                            due = !matches!(x, s::AWAIT | s::TRUE | s::FALSE | s::SELF | s::SELFTY | s::UNDERSCORE);
                        }
                    },
                    k::ODD => q += 1,
                    // Arguments of generics.
                    k::PATH if self.at_lt(q + 1 - self.p) => {
                        q = self.g.skip_angles(q + 1);
                        due = false;
                    }
                    x => {
                        q += 1;
                        due = !(k::IDENT..=k::BSTR).contains(&x);
                    }
                }
            }
            if self.g.tok(q) != kw(s::ELSE) {
                return q;
            }
            q += 1;
        }
    }
    /// Position after the next `t` outside brackets.
    pub(super) fn pat_end(&self, mut q: u32, t: u32) -> u32 {
        loop {
            let x = self.g.tok(q);
            match x.kind() {
                k::LP | k::LB | k::LC => q += x.payload(),
                k::EOF | k::RC => return q,
                _ => {}
            }
            q += 1;
            if x == t {
                return q;
            }
        }
    }
    pub(super) fn let_<const DR: bool>(&mut self) {
        let passing = self.tl.brief.len() as u32;
        self.p += 1;
        let pat = self.p;
        // Fast path: `let [mut] name`.
        let mut q = self.p;
        if self.g.tok(q) == kw(s::MUT) {
            q += 1;
        }
        let nt = self.g.tok(q);
        let simple = nt.kind() == k::IDENT
            && matches!(self.g.tok(q + 1), k::EQ | k::COLON | k::SEMI)
            && self.binds(nt.payload());
        if simple {
            self.p = q + 1;
        } else {
            while !(self.at_eq() || matches!(self.t(), k::COLON | k::SEMI)) {
                if self.past_arguments(pat) {
                    continue;
                }
                if matches!(self.t().kind(), k::LP | k::LC | k::LB) {
                    self.p += self.t().payload();
                } else if matches!(self.t().kind(), k::EOF | k::RC) {
                    if self.g.tok(pat + 1) == k::LT {
                        fail(pat + 1, "generic args in patterns require the turbofish syntax");
                    }
                    self.err("expected `=`, `:` or `;`");
                }
                self.p += 1;
            }
        }
        let pe = self.p;
        let mut ty = Ty::NONE;
        // `let _: str` asks for no room: that type, if a place is named and not read.
        let mut place = Ty::NONE;
        if self.eat(k::COLON) {
            if !simple {
                let at = self.p;
                ty = self.ty_unsized();
                if ty >= t::STR && mods(ty) == 0 && self.lacking(ty) {
                    // Nor for `let _: str = *s;` and `let ref x: str = *s;`, which only name one, nor for `let (a, _):
                    // (u8, str);`, where only `a` gets room.
                    if self.at_eq() && self.reads_as_place(self.p + 1, k::SEMI) {
                        place = std::mem::replace(&mut ty, Ty::NONE);
                    } else if self.t() != k::SEMI {
                        ty = self.with_size(ty, at);
                    }
                } else {
                    ty = self.with_size(ty, at);
                }
            } else {
                ty = self.ty();
            }
        }
        let told = if self.tl_on && ty != Ty::NONE {
            self.tl_named(pe + 1)
        } else {
            0
        };
        if self.eat(k::SEMI) {
            if !simple {
                let end = std::mem::replace(&mut self.p, pat);
                let n = self.vars.len();
                let t = self.let_names(DR);
                self.p = end;
                if ty != Ty::NONE {
                    self.must(ty, t);
                    for i in n..self.vars.len() {
                        self.with_size(self.vars[i].ty(), pat);
                    }
                }
                return;
            }
            if ty == Ty::NONE || ty.is_local() {
                if ty == Ty::NONE {
                    ty = self.newvar(false);
                }
                let l = self.newlocal(ty, 0);
                self.newlocal(t::USIZE, 0);
                let n = self.bsym(q, nt.payload());
                self.bound_at = q;
                self.push_var(n, ty, Var(l));
                if self.tl_on {
                    let q = self.bound_at;
                    self.tl_let(q, ty, trail::K::Unset);
                }
                self.fast = 0;
                self.room.late.push((self.room.vars.len() as u32 - 1, l));
                if DR {
                    self.declare(ty, Var(l), false);
                }
                return;
            }
            let v = self.storage(ty);
            let n = self.bsym(q, nt.payload());
            self.bound_at = q;
            self.push_var(n, ty, v);
            if self.tl_on {
                let q = self.bound_at;
                self.tl_let(q, ty, trail::K::Unset);
                self.room.tl.told(self.room.tl.nodes.len() as u32 - 1, told);
            }
            if DR {
                self.declare(ty, v, false);
            }
            return;
        }
        if !self.at_eq() {
            self.err("expected `=`");
        }
        self.p += 1;
        let m = if DR { self.due() } else { 0 };
        let old = if DR { self.begin_let() } else { (0, 0) };
        if DR && !simple {
            self.d.under = self.binds_by_ref(pat, pe);
        }
        let l = self.newlocal(ty, 0);
        self.newlocal(t::USIZE, 0);
        let d = Dst { p: mk(ADDR, l), off: 0 };
        let init = std::mem::replace(&mut self.room.tl.init, (self.room.p, self.room.undo.len() as u32));
        // Without values that need drop only the trail asks which temporaries live on, and few initialisers have some.
        let asks = !DR && self.tl_on && self.may_borrow(self.p);
        if asks {
            (self.dr, self.d.ext) = (true, true);
            self.d.under = !simple && self.binds_by_ref(pat, pe);
        }
        let from = self.p;
        let e = match if !simple && self.refs(pat, pe) {
            self.held_all(k::SEMI)
        } else {
            None
        } {
            Some(e) => e,
            _ if asks => self.expr1::<true>(ty, d),
            _ => self.expr1::<DR>(ty, d),
        };
        if asks {
            self.dr = false;
            (self.d.ext, self.d.under, self.d.extm) = (false, false, false);
        }
        let e = self.coerce(e, ty);
        if self.lnt.is_some() && ty == Ty::NONE {
            self.unit_let(pat, pe, e.ty());
        }
        let own_init = std::mem::replace(&mut self.tl.init, init);
        if place != Ty::NONE {
            self.must(place, e.ty());
        }
        if !simple && nt == kw(s::UNDERSCORE) && pe == pat + 1 {
            self.dropped_at_once(pat, e.ty());
        }
        if self.tl_on {
            if simple {
                self.tl_ends(e.ty());
            } else {
                self.tl_val(e);
                self.tl_scrut(e.ty(), from, false);
                if self.binds_by_ref(pat, pe) {
                    self.tl.kept_by_let(own_init);
                } else {
                    self.tl_scrut_ends(e.ty());
                }
                // No variable has the type then, so it is told also if it names no lifetime: `let _: fn(&u8) = f;`.
                let tells = self.g.tok(pe) == k::COLON && self.life_slots(ty) != 0;
                self.tl.told_scrut(if tells { pe + 1 } else { told });
            }
        }
        if e.v() == Done || matches!(e.v(), M(p, 0) | L(p, 0) if p == d.p) {
            let x = &mut self.b.locals[l as usize];
            x.ty = e.ty();
            x.flags |= MEM;
        }
        let end = self.p;
        if simple && self.sh(e.ty()) == t::NEVER {
            // Never there, so it needs no room.
            let (ty, p) = (self.given(e).ty(), self.imm(8));
            self.b.locals[l as usize].ty = t::NEVER;
            let n = self.bsym(q, nt.payload());
            self.bound_at = q;
            self.push_var(n, ty, L(p, 0));
            if self.tl_on {
                self.tl_let(q, ty, trail::K::Let);
            }
            if DR {
                self.end_let(m, old);
            }
        } else if simple {
            let e = if self.incl {
                let e = self.lent_on(e, ty);
                self.note_value(e);
                e
            } else {
                e
            };
            let (ty, v) = self.settle(e, l);
            if q == pat {
                self.bound_alone(q, nt.payload(), ty);
            }
            let n = self.bsym(q, nt.payload());
            self.bound_at = q;
            if self.telling {
                self.named_values.push(NamedValue { tok: q, ty });
            }
            self.push_var(n, ty, v);
            if self.tl_on {
                self.tl_let(q, ty, trail::K::Let);
                self.room.tl.told(self.room.tl.nodes.len() as u32 - 1, told);
            }
            if DR {
                self.end_let_of(m, old, ty, v);
                self.declare(ty, v, true);
            }
        } else {
            let e = if DR && self.nd(e.ty()) {
                let by_ref = self.binds_by_ref(pat, pe);
                match e.v() {
                    Done => self.let_scrut(E::new(e.ty(), M(d.p, 0)), by_ref),
                    M(..) => self.let_scrut(e, by_ref),
                    _ => e,
                }
            } else {
                e
            };
            let (ty, v) = if e.v() == Done {
                (e.ty(), L(d.p, 0))
            } else {
                let e = self.scrut(e);
                (e.ty(), e.v())
            };
            if self.alts(pat, pe).len() > 2 {
                fail(pat, "`let` bindings require top-level or-patterns in parentheses");
            }
            self.tagc = NOTAG;
            self.p = pat;
            self.bind_base = self.undo.len();

            let b0 = if DR {
                self.d.top = true;
                self.pends()
            } else {
                0
            };
            let other = if self.g.tok(end) == kw(s::ELSE) {
                self.label()
            } else {
                0
            };
            let k0 = self.pn.len();
            self.pattern(E::new(ty, v), 0, other);
            if self.p != pe {
                self.err("expected `=`");
            }
            if other != 0 {
                if self.lnt.is_some() {
                    self.lone_let(pat, self.pn.len() == k0);
                }
                if self.lnt.is_some() && self.pn.len() > k0 {
                    self.note_arm(pat, pat, k0, false);
                    self.note_arms(pat, ty, true);
                }
                self.pn.truncate(k0);
            } else {
                self.irrefutable(ty, k0, pat, exh::LET);
            }
            if other != 0 {
                self.tl.let_from = Some(passing);
                let mark = self.bind_base;
                self.commit(b0);
                let sch = if DR {
                    let s = self.due_now();
                    self.end_let(m, old);
                    s
                } else {
                    vec![]
                };
                self.enter(b0);
                self.p = end;
                self.let_else(pat, other, mark, m, sch);
                return;
            }
            if DR {
                self.commit(b0);
                self.end_let(m, old);
                self.enter(b0);
            }
            self.p = end;
        }
        if self.t() != k::SEMI && simple {
            if self.lnt.is_some() {
                self.lone_let(pat, true);
            }
            let sch = if DR { self.due_now()[..m].to_vec() } else { vec![] };
            self.let_else(pat, 0, self.undo.len() - 1, m, sch);
            return;
        }
        self.want(k::SEMI, "`;`");
    }
    /// Is what is written from `q` to the token `end` a place: `*x`, `x[..]`, `x.y`, in parentheses or not?
    #[cold]
    fn reads_as_place(&self, mut q: u32, end: u32) -> bool {
        let (g, star) = (self.g, self.g.tok(q) == k::STAR);
        if g.tok(q).kind() == k::LP {
            let behind = g.tok(q + g.tok(q).payload() + 1);
            if behind == end || behind == kw(s::ELSE) {
                return self.reads_as_place(q + 1, k::RP);
            }
        }
        while g.tok(q) == k::STAR {
            q += 1;
        }
        let (mut last, mut is_field) = (0, false);
        while g.tok(q) != end && (g.tok(q) != kw(s::ELSE) || last == 0) {
            if last == 0 && star && g.tok(q).kind() == k::LC {
                last = k::LC;
                q += g.tok(q).payload() + 1;
                continue;
            }
            if last == k::PATH && g.tok(q) == k::LT {
                q = g.skip_angles(q);
                continue;
            }
            is_field = last == k::DOT && matches!(g.tok(q).kind(), k::IDENT | k::INT);
            last = g.tok(q).kind();
            if !matches!(last, k::IDENT | k::KW | k::STR | k::BSTR | k::DOT | k::PATH | k::LP | k::LB) && !is_field {
                return false;
            }
            q += if matches!(last, k::LP | k::LB) {
                g.tok(q).payload() + 1
            } else {
                1
            };
        }
        star || last == k::LB || is_field
    }
    /// Declares what the pattern at the cursor binds, without values, and returns its type.
    #[cold]
    fn let_names(&mut self, dr: bool) -> Ty {
        let n = self.vars.len();
        self.let_alts(dr, false, n)
    }
    /// `alt`: is it part of an alternative? The variables from `old` on are those of the alternatives before it.
    #[cold]
    fn let_alts(&mut self, dr: bool, alt: bool, old: usize) -> Ty {
        self.eat(k::OR);
        // Is there another one?
        let mut q = self.p;
        while !matches!(
            self.g.tok(q).kind(),
            k::OR | k::COMMA | k::RP | k::RC | k::RB | k::COLON | k::SEMI | k::NTC | k::EOF
        ) {
            if matches!(self.g.tok(q).kind(), k::LP | k::LB | k::LC | k::NTO) {
                q += self.g.tok(q).payload();
            }
            q += 1;
        }
        if self.g.tok(q) != k::OR {
            return self.let_name(dr, alt, old);
        }
        let from = if alt { old } else { self.vars.len() };
        let ty = self.let_name(dr, true, old);
        while self.eat(k::OR) {
            let t = self.let_name(dr, true, from);
            self.must(ty, t);
        }
        if crate::mistakes::unbound(self.g, self.p).is_some() {
            self.not_in_all();
        }
        ty
    }
    fn let_name(&mut self, dr: bool, alt: bool, old: usize) -> Ty {
        let t = self.t();
        self.p += 1;
        if t == kw(s::UNDERSCORE) {
            return self.newvar(false);
        }
        if t.kind() == k::LP {
            let end = self.p + t.payload() - 1;
            let (mut l, mut comma) = (vec![], false);
            while self.p < end {
                l.push(self.let_alts(dr, alt, old));
                comma = self.eat(k::COMMA);
                if !comma && self.p != end {
                    self.err("expected `,` or `)`");
                }
            }
            self.p += 1;
            return if l.len() == 1 && !comma {
                l[0]
            } else if l.is_empty() {
                t::UNIT
            } else {
                self.tuple(&l)
            };
        }
        if t == k::AND || t == k::ANDAND {
            let to = if self.eat(kw(s::MUT)) { MUTREF } else { REF };
            let ty = self.let_name(dr, alt, old);
            let ty = self.ptr_to(ty, to);
            return if t == k::AND { ty } else { self.ptr_to(ty, REF) };
        }
        if t.kind() == k::LB {
            let end = self.p + t.payload() - 1;
            let (of, mut n) = (self.newvar(false), 0);
            while self.p < end && self.t() != k::DOT2 {
                let t = self.let_alts(dr, alt, old);
                self.must(of, t);
                n += 1;
                if !self.eat(k::COMMA) && self.p != end {
                    self.err("expected `,` or `]`");
                }
            }
            if self.p == end {
                self.p += 1;
                return self.array_of(of, n);
            }
        }
        if alt && matches!(t, x if x == kw(s::TRUE) || x == kw(s::FALSE)) {
            return t::BOOL;
        }
        if t.kind() == k::NTO && {
            self.p -= 1;
            let x = self.nt_kind();
            self.p += 1;
            x
        } == fr::PATH
            || t.kind() != k::LP && matches!(self.t().kind(), k::PATH | k::LC | k::LP)
        {
            self.p -= 1;
            return self.let_fields(dr, alt, old);
        }
        let by = if t == kw(s::REF) {
            if self.eat(kw(s::MUT)) {
                MUTREF
            } else {
                REF
            }
        } else {
            0
        };
        let n = if t == kw(s::MUT) || by != 0 {
            self.p += 1;
            self.g.tok(self.p - 1)
        } else {
            t
        };
        if t == k::DOT2
            && !matches!(
                self.t().kind(),
                k::INT | k::INTBIG | k::FLOAT | k::CHAR | k::MINUS | k::IDENT | k::PATH | k::KW
            )
        {
            fail(self.p - 1, "`..` patterns are not allowed here");
        }
        if n.kind() != k::IDENT
            || self.g.marks_of(n.payload()) & 1 != 0
                && matches!(dk(self.scoped(self.module, n.payload(), 1)), d::CONST | d::CTOR | d::VARIANT)
            || !matches!(self.t().kind(), k::COMMA | k::RP | k::RC | k::RB | k::COLON | k::SEMI | k::AT | k::OR)
        {
            self.err("a pattern of this kind needs an initialiser");
        }
        let of = self.newvar(false);
        let ty = if by != 0 { self.ptr_to(of, by) } else { of };
        let n = self.bsym(self.p - 1, n.payload());
        let known = self.scope[n as usize] as usize;
        if alt && known > old {
            let t = self.vars[known - 1].ty();
            self.must(t, ty);
        } else {
            let l = self.newlocal(ty, 0);
            self.newlocal(t::USIZE, 0);
            self.bound_at = self.p - 1;
            self.push_var(n, ty, Var(l));
            if self.tl_on {
                let q = self.bound_at;
                self.tl_let(q, ty, trail::K::Unset);
            }
            self.fast = 0;
            self.room.late.push((self.room.vars.len() as u32 - 1, l));
            if dr {
                self.declare(ty, Var(l), false);
            }
        }
        if self.eat(k::AT) {
            let t = self.let_name(dr, alt, old);
            self.must(of, t);
        }
        of
    }
    /// The same for the pattern of a struct.
    #[cold]
    fn let_fields(&mut self, dr: bool, alt: bool, old: usize) -> Ty {
        let start = self.p;
        let P::Def(td, vd) = self.path() else {
            fail(start, "a pattern of this kind needs an initialiser")
        };
        let (nx, td) = (self.t().kind(), self.unalias(td));
        let x = match (nx == k::LC && dk(td) == d::TYPE && di(td) >= t::NPRIM as usize).then(|| self.g.tys[td.ty()]) {
            Some(Tk::Struct(a)) => a.def(),
            _ => vd,
        };
        if dk(x) != d::CTOR && !(alt && dk(x) == d::VARIANT) || !matches!(nx, k::LP | k::LC) {
            fail(start, "a pattern of this kind needs an initialiser");
        }
        let (ty, fields, n, kind) = self.ctor(x, Ty::NONE);
        let gv = self.app_args(ty);
        let end = self.p + self.t().payload();
        if nx == k::LP {
            self.open_ctor(x);
        } else {
            self.open_rest(x, end);
        }
        self.p += 1;
        let (mut cnt, mut seen) = (0, vec![]);
        while self.p < end {
            let r = self.rest_at(self.p, false);
            if r != 0 {
                self.p += r;
                if self.p != end {
                    self.err("a pattern of this kind needs an initialiser");
                }
                cnt = n;
                break;
            }
            let i = if nx == k::LP {
                cnt
            } else {
                let q = self.p + (self.t() == kw(s::MUT)) as u32;
                let nt = self.g.tok(q);
                if self.g.tok(q + 1) == k::COLON {
                    self.p = q + 2;
                }
                if nt.kind() == k::INT && kind == Form::Tuple {
                    nt.payload()
                } else {
                    self.g
                        .fields
                        .slice(fields as usize, n as usize)
                        .iter()
                        .position(|f| f.name == nt.payload() && nt.kind() == k::IDENT)
                        .map_or(n, |x| x as u32)
                }
            };
            if i >= n {
                self.no_such_field(fields, n);
            }
            if seen.contains(&i) {
                self.err(format!("field `{}` bound multiple times in the pattern", self.g.tok_text(self.t())));
            }
            seen.push(i);
            let f = &self.g.fields[(fields + i) as usize];
            self.see_field(&f, self.p);
            let t = self.let_alts(dr, alt, old);
            let want = self.inst(f.ty, gv);
            self.must(want, t);
            cnt += 1;
            if !self.eat(k::COMMA) && self.p != end {
                self.err("expected `,`");
            }
        }
        if cnt != n {
            self.unnamed_fields(start, fields, n, &|i| seen.contains(&i));
        }
        self.p += 1;
        ty
    }
    /// The `else` of a `let` at the cursor and the `;` after it; `pat`: where its pattern is, `other`: where the
    /// pattern goes if it does not match, `sch`: what was due then, since `m`. The names bound since `mark` are not
    /// known in it.
    #[cold]
    fn let_else(&mut self, pat: u32, other: u32, mark: usize, m: usize, sch: Vec<drops::Sch>) {
        if self.t() != kw(s::ELSE) {
            fail(self.p, "expected `;`");
        }
        let (mut q, end) = (pat, self.p);
        // To the `:` before a type, behind which the `=` may be a part of `>=`.
        while !matches!(self.g.tok(q), k::EQ | k::COLON) {
            let t = self.g.tok(q);
            if t == k::LT {
                // Behind generic arguments it may be, too.
                q = self.g.skip_angles(q);
                if matches!(self.g.tok(q), k::GE | k::SHREQ) {
                    break;
                }
                continue;
            }
            if t == k::OR {
                self.err("`let` bindings require top-level or-patterns in parentheses");
            }
            q += if matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO) {
                t.payload()
            } else {
                0
            } + 1;
        }
        if self.g.tok(end - 1).kind() == k::RC {
            self.err("right curly brace `}` before `else` in a `let...else` statement not allowed");
        }
        while q < end {
            let t = self.g.tok(q);
            if matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO) {
                q += t.payload();
            }
            if matches!(t, k::ANDAND | k::OROR) && {
                let u = self.g.tok(q - 1);
                matches!(u.kind(), k::IDENT..=k::BSTR | k::RP | k::RB | k::RC | k::NTC)
                    && (u.kind() != k::KW || matches!(u.payload(), s::SELF | s::AWAIT | s::TRUE | s::FALSE))
            } {
                self.err("a `&&` or `||` expression cannot be directly assigned in `let...else`");
            }
            q += 1;
        }
        let on = self.label();
        if self.tl_on {
            self.room.tl.put(trail::K::Else, 0, self.room.p, 0, 0);
            // The values without a name in what did not match end before the block; `over` says it of the other way at
            // the end of the statement.
            if let Some(from) = self.tl.let_from.take() {
                self.tl_past(from, false);
            }
        }
        if !self.dead {
            self.jmp(on);
        }
        (self.dead, self.ghost) = (true, false);
        self.bind(other);
        self.not_variant(other);
        let sch = if self.dr { self.due_was(m, sch) } else { sch };
        let names: Vec<(u32, u32)> = self.undo[mark..].iter().map(|u| (u.0, self.scope[u.0 as usize])).collect();
        for i in (mark..self.undo.len()).rev() {
            let (n, v) = self.undo[i];
            self.scope[n as usize] = v;
        }
        self.p += 1;
        self.tagc = NOTAG;
        let (div, open) = (self.div, self.p);
        let e = self.body(Ty::NONE, ND);
        if self.is_var(e.ty()) {
            self.unify(e.ty(), t::NEVER);
        }
        if self.sh(e.ty()) != t::NEVER {
            fail(open, "`else` clause of `let...else` does not diverge");
        }
        self.div = div;
        // The type of `Err(..)?` is only `!` because nothing else would do.
        if !self.dead {
            self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
        }
        for (n, v) in names {
            self.scope[n as usize] = v;
        }
        if self.dr {
            self.due_again(sch);
        }
        (self.dead, self.ghost) = (true, false);
        if self.tl_on {
            self.room.tl.put(trail::K::Join, 0, self.room.p, 0, 0);
        }
        self.bind(on);
        self.want(k::SEMI, "`;`");
    }
    /// Moves a value into fresh local `l` (and l+1), returning its variable place.
    pub(super) fn settle(&mut self, e: E, l: u32) -> (Ty, V) {
        let e = self.rv(e);
        let c = self.cls(e.ty());
        let x = &mut self.b.locals[l as usize];
        // `Done`: all of it is in `l` already, both words of a string too.
        x.ty = if c == Cls::Fat && !matches!(e.v(), Done) {
            t::USIZE
        } else {
            e.ty()
        };
        let v = match e.v() {
            S(r) => {
                self.set(l, r);
                Var(l)
            }
            F(a, b) => {
                if self.unsized_(e.ty()) {
                    self.no_size(e.ty(), self.p - 1);
                }
                self.set(l, a);
                self.set(l + 1, b);
                Var(l)
            }
            Done => L(mk(ADDR, l), 0),
            M(..) | L(..) => {
                x.flags |= MEM;
                self.put(Dst { p: mk(ADDR, l), off: 0 }, e);
                L(mk(ADDR, l), 0)
            }
            _ => Unit,
        };
        (e.ty(), v)
    }
    pub(super) fn storage(&mut self, ty: Ty) -> V {
        match self.cls(ty) {
            Cls::Unit => Unit,
            Cls::Agg => {
                let d = self.memlocal(ty);
                L(d.p, 0)
            }
            c => {
                let l = self.newlocal(if c == Cls::Fat { t::USIZE } else { ty }, 0);
                self.newlocal(t::USIZE, 0);
                Var(l)
            }
        }
    }
}
