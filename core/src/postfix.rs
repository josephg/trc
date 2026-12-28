//! What stands behind an expression: fields, indexes, and the pointers that these go through.
use super::*;

impl<'g> Fx<'g> {
    pub(super) fn deref(&mut self, e: E) -> E {
        let (_, inner) = self.deref_ty(e.ty());
        if self.tl_on {
            self.tl_deref(e.ty());
        }
        let e = match e.v() {
            F(..) => e,
            L(p, _) => self.pointer_in(e, p),
            _ => self.rv(e),
        };
        match e.v() {
            // As another type than it has: that goes on being a pointer, see `ir::PAST`.
            S(p) if rk(p) == ADDR && self.b.locals[ri(p)].ty != inner && self.der(self.sh(e.ty())).0 > MUTREF => {
                E::new(inner, L(self.e1(op::PADD, t::UNIT, p, 0), 0))
            }
            S(p) => E::new(inner, L(p, 0)),
            F(a, b) => E::new(inner, F(a, b)),
            _ if self.is_open_ptr(e.ty()) => {
                let v = self.unpack(e).v();
                E::new(inner, v)
            }
            _ => E::new(inner, L(self.imm(8), 0)),
        }
    }
    /// Reads the pointer in the place `e` at `p`, to go on to what it leads to.
    #[inline]
    pub(crate) fn pointer_in(&mut self, e: E, p: Ref) -> E {
        if rk(p) == TMP && !self.b.gcalls.is_empty() {
            self.step_through(e, p)
        } else {
            self.rv(e)
        }
    }
    /// The same if there were calls. If the place was found by `Deref` or
    /// `Index`, a change there calls the other fn of these, too.
    #[cold]
    #[inline(never)]
    fn step_through(&mut self, e: E, mut p: Ref) -> E {
        let r = self.rv(e);
        while rk(p) == TMP {
            let i = &self.b.insts[ri(p)];
            match i.op {
                op::ELEM | op::PADD | op::FIELD => p = i.a,
                op::CALL | op::CALLG => break,
                _ if self.d.through.contains(&p) => break,
                _ => return r,
            }
        }
        if let (TMP, S(q) | F(q, _)) = (rk(p), r.v()) {
            self.d.through.push(q);
        }
        r
    }
    /// Strips references (not raw pointers) off a place.
    pub(super) fn autoderef(&mut self, mut e: E) -> E {
        loop {
            let t = self.sh(e.ty());
            e.set_ty(t);
            if mods(t) == 0 {
                return e;
            }
            if self.der(t).0 > MUTREF {
                return e;
            }
            e = self.deref(e);
        }
    }
    /// `want`: what is expected of the whole; `st`: where it begins.
    pub(super) fn postfix<const DR: bool>(&mut self, mut e: E, want: Ty, st: u32) -> E {
        let ext = DR && std::mem::take(&mut self.d.extm);
        // A place in brackets goes on with what is in there.
        if matches!(self.t().kind(), k::DOT | k::LB)
            && !(self.is_place(e) && matches!(self.g.tok(self.p - 1).kind(), k::RP | k::NTC))
        {
            self.begin(e);
        }
        // The number was `0.`, with the dot of the next field or method in it.
        let mut dotted = false;
        loop {
            let t = if std::mem::take(&mut dotted) {
                self.p -= 1;
                k::DOT
            } else {
                self.t().kind()
            };
            match t {
                k::DOT => {
                    if self.p == self.stop {
                        return e;
                    }
                    self.p += 1;
                    let t = self.t();
                    self.p += 1;
                    if t.kind() == k::INT {
                        if DR {
                            self.d.extm = ext && self.only_fields(self.p);
                        }
                        e = self.field(e, t.payload(), true);
                        if DR {
                            self.d.extm = false;
                        }
                    } else if t.kind() == k::IDENT {
                        let at = self.p - 1;
                        self.targs.clear();
                        if self.t() == k::PATH && self.at_lt(1) {
                            self.p += 1;
                            let n = self.binds.len();
                            let was = self.tl.pend.take();
                            self.targs = self.targ_list();
                            self.tl.pend = was;
                            if self.binds.len() != n {
                                self.err("associated item constraints are not allowed here");
                            }
                        }
                        if self.t().kind() == k::LP {
                            self.st = at;
                            if want != Ty::NONE {
                                self.expect_call(want);
                            }
                            let from = e.ty();
                            self.tl.recv = st;
                            e = self.method(e, t.payload());
                            self.tl.recv = NONE;
                            self.mwant = Ty::NONE;
                            if self.lnt.is_some() {
                                self.advise_pointer(at, from);
                                self.advise_double(at, from, e.ty());
                            }
                        } else {
                            if DR {
                                self.d.extm = ext && self.only_fields(self.p);
                            }
                            e = self.field(e, t.payload(), false);
                            if DR {
                                self.d.extm = false;
                            }
                        }
                    } else if t.kind() == k::FLOAT {
                        if DR {
                            self.d.extm = ext && self.only_fields(self.p);
                        }
                        (e, dotted) = self.two_fields(e, t.payload());
                        if DR {
                            self.d.extm = false;
                        }
                    } else if t == kw(s::AWAIT) {
                        e = self.suspend(e);
                    } else if t == kw(s::YIELD) {
                        self.g.needs(self.p - 1, crate::mac::YIELDF);
                        e = self.yield_(Some(e));
                    } else {
                        self.p -= 1;
                        self.no_member(e.ty());
                    }
                    if !self.is_place(e) {
                        self.begin(e);
                    }
                }
                k::LB => {
                    if self.p == self.stop {
                        return e;
                    }
                    if DR {
                        self.d.extm = ext && self.only_fields(self.p);
                    }
                    e = self.index(e, st);
                }
                k::LP => {
                    if want != Ty::NONE && !self.at_var() {
                        self.expect_call(want);
                    }
                    e = self.call_val(e);
                    self.mwant = Ty::NONE;
                    self.begin(e);
                }
                k::ODD if self.t() == odd::QUEST && self.on() => {
                    self.p += 1;
                    e = self.question(e);
                    self.begin(e);
                }
                _ => return e,
            }
        }
    }
    /// Is what ends before the cursor just the name of a variable? For rustc the parameters and the result of what that
    /// holds are only related by subtyping, so what is expected of the one tells nothing of the other.
    fn at_var(&self) -> bool {
        let g = self.g;
        let mut q = self.p - 1;
        while g.tok(q).kind() == k::RP {
            q -= 1;
        }
        if g.tok(q).kind() != k::IDENT || matches!(g.tok(q - 1), k::DOT | k::PATH) {
            return false;
        }
        // `(x)`, not `f(x)`.
        let n = self.p - 1 - q;
        n == 0
            || (1..=n).all(|i| g.tok(q - i).kind() == k::LP)
                && !matches!(g.tok(q - n - 1).kind(), k::IDENT | k::RP | k::RB | k::GT | k::BANG)
    }
    /// Is it a place, and not a value?
    #[inline]
    pub(super) fn is_place(&self, e: E) -> bool {
        match e.v() {
            Var(_) | L(..) => true,
            F(..) => mods(self.sh(e.ty())) == 0,
            _ => false,
        }
    }
    /// See `cut`.
    #[inline]
    pub(super) fn begin(&mut self, e: E) {
        self.cut = (
            self.pos(),
            match e.v() {
                S(a) | F(a, _) | M(a, _) if rk(a) == LOC => a,
                _ => NOREF,
            },
        );
    }
    /// Has anything come since `t0` that may change what address `r` is loaded from?
    pub(super) fn stale(&self, mut r: Ref, (cut, var): (u32, Ref), t0: u32) -> bool {
        if rk(r) != TMP || (ri(r) as u32) < cut {
            return r == var && r != NOREF && self.b.locals[ri(r)].last_mod > t0;
        }
        if self.last_side > t0 {
            return true;
        }
        while rk(r) == TMP && ri(r) as u32 >= cut {
            let i = &self.b.insts[ri(r)];
            if !matches!(i.op, op::LOAD | op::PADD | op::FIELD | op::ELEM | op::OR | op::WADD) {
                return false;
            }
            r = i.a;
        }
        rk(r) == LOC && self.b.locals[ri(r)].last_mod > t0
    }
    /// `r` again, with the loads that are part of the place. An index in it was read before.
    #[cold]
    pub(super) fn again(&mut self, r: Ref, cut: (u32, Ref), t0: u32) -> Ref {
        if r == cut.1 && r != NOREF && self.b.locals[ri(r)].last_mod > t0 {
            self.need_safe = true;
        }
        if rk(r) != TMP || (ri(r) as u32) < cut.0 {
            return r;
        }
        let i = self.b.insts[ri(r)];
        match i.op {
            op::LOAD | op::PADD | op::FIELD | op::ELEM => {
                let a = self.again(i.a, cut, t0);
                if i.op == op::ELEM {
                    self.hz(i.b, ri(r) as u32);
                    self.e2(i.op, i.ty, a, i.b)
                } else {
                    self.e1(i.op, i.ty, a, i.b)
                }
            }
            // A variable that was copied because it changes.
            op::OR | op::WADD if rk(i.a) == LOC && i.b == self.imm(0) => self.e2(i.op, i.ty, i.a, i.b),
            _ => r,
        }
    }
    /// The method call with the arguments at the cursor is told what is expected of it, unless something follows that
    /// makes another type of it.
    #[inline]
    fn expect_call(&mut self, want: Ty) {
        let u = self.g.tok(self.p + self.t().payload() + 1);
        if !(matches!(u.kind(), k::DOT | k::LB | k::LP | k::DOT2 | k::DOT2EQ)
            || u == odd::QUEST
            || u == kw(s::AS)
            || u < 64 && PREC[u as usize] >= 3)
        {
            self.mwant = want;
        }
    }
    /// Place of component `i` of a tuple-like whose layout may not be known yet.
    pub(super) fn sub(&mut self, p: Ref, off: u32, agg: Ty, i: u32, ty: Ty) -> E {
        let e = self.sub1(p, off, agg, i, ty);
        if self.pk {
            if let L(q, o) = e.v() {
                self.in_packed((p, off), agg, (q, o), ty);
            }
        }
        if self.dr {
            let L(q, o) = e.v() else { unreachable!() };
            self.note_field((p, off), agg, i, ty, (q, o));
        }
        e
    }
    #[inline]
    pub(super) fn sub1(&mut self, p: Ref, off: u32, agg: Ty, i: u32, ty: Ty) -> E {
        let n = self.norm(agg, false);
        if self.conc(n) && matches!(self.g.itself(n), Some(Tk::Tuple(..))) {
            return E::new(ty, L(p, off + self.g.field_off(n, i) as u32));
        }
        let q = self.addr(p, off);
        E::new(ty, L(self.e1(op::FIELD, agg, q, i), 0))
    }
    /// Where `e` is, and the metadata of a place without a size, or `NOREF`.
    #[inline]
    pub(super) fn base(&mut self, e: E) -> ((Ref, u32), Ref) {
        if let F(a, m) = e.v() {
            ((a, 0), m)
        } else {
            (self.place(e), NOREF)
        }
    }
    /// The place of a field of type `ty` at `p + o`, of a value with metadata `m`, which is that of its last field.
    #[inline]
    pub(super) fn part_v(&mut self, of: Ty, ty: Ty, p: Ref, o: u32, m: Ref) -> V {
        if self.foreign && (self.lacking(ty) || self.may_lack(ty)) {
            self.thin_v(of);
        }
        if m != NOREF {
            return self.end_v(of, ty, p, o, m);
        }
        L(p, o)
    }
    /// May the last field, of type `ty`, have no size in some instance? Pointers to extern types are thin, so that this
    /// need not be a second body.
    #[cold]
    pub(super) fn may_lack(&mut self, ty: Ty) -> bool {
        let old = self.openp;
        if let Some(f) = self.cur.filter(|_| !self.wide) {
            self.openp = self.relaxed_of(f);
        }
        let r = self.open_base(self.sh(ty));
        self.openp = old;
        r
    }
    /// The last field of a value of type `of` is wanted, which has no size: if it ends in an extern type its place
    /// cannot be told.
    #[cold]
    fn thin_v(&mut self, of: Ty) {
        let of = self.norm(of, false);
        let open = !self.conc(of);
        // The library has none.
        let mut end = if open {
            of
        } else {
            self.g.thin_end(of).unwrap_or(Ty::NONE)
        };
        if open {
            for _ in 0..200 {
                if mods(end) != 0 || end.is_local() || end.is_prim() {
                    break;
                }
                let t = self.g.tail_type(end);
                if t == t::UNIT {
                    break;
                }
                end = t;
            }
        }
        if crate::inside() || end == Ty::NONE || open && self.kctx {
            return;
        }
        if self.cmode || self.kctx {
            self.err(crate::ceval::NO_OFFSET);
        }
        let Some(f) = self.g.core_fn_at("intrinsics_", "no_offset") else {
            self.err("unsupported: the place of an extern type in a struct without the core of Rust")
        };
        let ok = self.label();
        if open {
            let c = self.raw(op::SIZEOF, Mode::NONE, of, intr::THIN as u32, 0);
            self.br(false, c, ok);
        }
        let (gv, base) = (self.ltl.len() as u32, self.args.len());
        self.ltl.push(end);
        self.call_end(f, base, ND, gv, t::UNIT);
        self.bind(ok);
    }
    #[cold]
    fn end_v(&mut self, of: Ty, ty: Ty, p: Ref, o: u32, m: Ref) -> V {
        let t = self.sh(ty);
        if mods(t) == 0 && (self.unsized_(t) || self.wide && self.open_base(t)) {
            let a = self.addr(p, o);
            let pack = if self.pk {
                self.adt_of(of)
                    .map_or(u8::MAX, |a| self.g.field_align(u8::MAX, self.g.adts[a].repr))
            } else {
                u8::MAX
            };
            let a = self.end_at(t, pack, a, m);
            F(a, m)
        } else {
            L(p, o)
        }
    }
    pub(super) fn place(&mut self, e: E) -> (Ref, u32) {
        match e.v() {
            M(..) if self.dr && self.nd(e.ty()) => {
                let e = self.own_temp(e, true);
                self.place(e)
            }
            L(p, o) | M(p, o) => (p, o),
            _ => match self.addr_of(e) {
                S(p) => (p, 0),
                _ => self.err("not a sized place"),
            },
        }
    }
    /// `e.0.1`, where `0.1` is one token. In `e.0. x` that is `0.`: is it, so that more must follow?
    #[cold]
    fn two_fields(&mut self, mut e: E, sym: u32) -> (E, bool) {
        let text = self.g.tok_text(tok(k::FLOAT, sym));
        let numbers = text.strip_suffix('.').unwrap_or(&text);
        for i in numbers.split('.') {
            let Ok(n) = i.parse() else {
                self.p -= 1;
                self.err("unexpected token after `.`")
            };
            if i != format!("{n}") {
                self.p -= 1;
                self.err("no such field");
            }
            e = self.field(e, n, true);
        }
        (e, numbers.len() < text.len())
    }
    pub(super) fn field(&mut self, e: E, name: u32, idx: bool) -> E {
        if self.tl_on && self.tl.pend.is_none() && mods(self.sh(e.ty())) != 0 {
            self.room.tl.temp(self.room.p, e.ty());
        }
        let given = e;
        let was = e.ty();
        let e = self.autoderef(e);
        if e.ty() != was {
            self.behind = self.p;
        }
        let ty = e.ty();
        if mods(ty) == 0 {
            if let Some(a) = self.adt_of(ty) {
                if self.g.ready.peek() < 3 {
                    self.g.early(a);
                }
                let a = self.g.adts[a];
                if idx == (a.kind == Form::Tuple) && !a.is_enum() {
                    let i = if idx {
                        if name < a.nfields {
                            name
                        } else {
                            a.nfields
                        }
                    } else {
                        self.g
                            .fields
                            .slice(a.fields as usize, a.nfields as usize)
                            .iter()
                            .position(|f| f.name == name)
                            .map_or(a.nfields, |x| x as u32)
                    };
                    if i < a.nfields {
                        let f = &self.g.fields[(a.fields + i) as usize];
                        // One that is private does not hide those behind `Deref`.
                        if !self.g.open(f.vis) && f.vis != self.module && !self.g.sees(f.vis & !LEAK, self.module) {
                            if let Some(x) = self.over_deref(e) {
                                self.behind = self.p;
                                if self.base_of.0 != self.p {
                                    self.base_of = (self.p, given);
                                }
                                return self.field(x, name, idx);
                            }
                        }
                        self.see_field(f, self.p - 1);
                        if self.lnt.is_some() {
                            self.saw_field(a.tok);
                        }
                        if a.repr & crate::attr::UNION != 0 {
                            if self.tl_on {
                                let fty = self.tl_type(ty, a.fields + i);
                                self.tl_field(ty, a.fields + i, fty);
                            }
                            let (p, o) = self.place(e);
                            return self.union_field(ty, p, o, a.fields + i);
                        }
                        let ((p, o), m) = self.base(e);
                        let of = ty;
                        let (ty, p, o) = self.fplace(ty, p, o, a.fields + i);
                        let v = self.part_v(of, ty, p, o, m);
                        if self.tl_on {
                            self.tl_field(of, a.fields + i, ty);
                        }
                        return E::new(ty, v);
                    }
                }
            }
            if idx {
                if let Lt::Tuple(s) = self.lk(ty) {
                    if name < s.len() {
                        if self.lnt.is_some() {
                            self.saw_field(NONE);
                        }
                        let et = self.telem(s, name);
                        if self.tl_on {
                            self.tl_field(ty, trail::PART | name, et);
                        }
                        let ((p, o), m) = self.base(e);
                        let r = self.sub(p, o, ty, name, et);
                        if let (true, L(p, o)) = (m != NOREF, r.v()) {
                            let v = self.part_v(ty, et, p, o, m);
                            return E::new(et, v);
                        }
                        return r;
                    }
                }
            }
        }
        if self.learn(ty) {
            return self.field(e, name, idx);
        }
        self.st = self.p - 1;
        if let Some(x) = self.over_deref(e) {
            self.behind = self.p;
            if self.base_of.0 != self.p {
                self.base_of = (self.p, given);
            }
            return self.field(x, name, idx);
        }
        let given = if self.base_of.0 == self.p {
            self.base_of.1
        } else {
            given
        };
        self.p -= 1;
        self.untold(ty, self.p);
        self.no_such_part(given, ty, name, idx)
    }
    /// In a constant: a value of type `ty` is made of something else. If there are none, that is an error as it runs.
    #[cold]
    pub(crate) fn never_read(&mut self, ty: Ty) {
        let ty = self.sh(ty);
        if !self.dead && !self.of_lib() && self.conc(ty) && mods(ty) == 0 && self.g.lx(ty).un {
            self.raw(op::TRAP, Trap::NoValue.into(), t::UNIT, 0, 0);
        }
    }
    /// Field `fi` of the union of type `ty` at `p + off`. To read it is unsafe, not to assign to it or to a field of
    /// it, nor to take its raw address.
    #[cold]
    fn union_field(&mut self, ty: Ty, p: Ref, off: u32, fi: u32) -> E {
        let tk = self.p - 1;
        // A closure takes all of it.
        let (p, off) = if self.incl {
            self.note_all(p, off, ty);
            (self.addr(p, off), 0)
        } else {
            (p, off)
        };
        let (ty, p, o) = self.fplace(ty, p, off, fi);
        let mut e = E::new(ty, L(p, o));
        // Only what is written, or a variable, counts as the union itself, not what a reference or box leads to.
        let direct = self.behind != tk + 1;
        self.ufld.0 = if direct { self.p } else { 0 };
        if self.cmode && !matches!(self.t(), k::EQ | k::DOT) {
            self.never_read(ty);
        }
        if self.uns {
            return e;
        }
        self.note_risk(tk, fallen::Kind::Union, ty);
        self.see_field(&self.g.fields[fi as usize], tk);
        let g = self.g;
        let raw = self.rawp < self.p
            && (self.rawp..self.p)
                .all(|q| matches!(g.tok(q).kind(), k::IDENT | k::DOT | k::INT) || g.tok(q) == kw(s::SELF));
        let mut q = self.p;
        loop {
            match g.tok(q).kind() {
                k::DOT
                    if matches!(g.tok(q + 1).kind(), k::IDENT | k::INT)
                        && g.tok(q + 2).kind() != k::LP
                        && g.tok(q + 2) != k::PATH =>
                {
                    q += 2
                }
                _ => break,
            }
        }
        if if raw {
            matches!(g.tok(q).kind(), k::DOT | k::LB)
        } else {
            g.tok(q) != k::EQ
        } {
            self.risky(UREAD, tk);
        }
        while self.p < q {
            let (t, name) = (self.sh(e.ty()), g.tok(self.p + 1).payload());
            if mods(t) != 0 {
                self.risky(UREAD, tk);
            }
            // Not a field behind a `Deref`.
            let has = match self.adt_of(t) {
                Some(a) => {
                    let a = g.adts[a];
                    a.kind == Form::Tuple && name < a.nfields
                        || a.kind == Form::Named
                            && g.fields
                                .slice(a.fields as usize, a.nfields as usize)
                                .iter()
                                .any(|f| f.name == name)
                }
                None => true,
            };
            if !has {
                self.risky(UREAD, tk);
            }
            let idx = g.tok(self.p + 1).kind() == k::INT;
            self.p += 2;
            e = self.field(e, name, idx);
        }
        self.ufld.0 = if direct { q } else { 0 };
        if !raw {
            self.uasg = q;
        }
        e
    }
    #[inline]
    pub(super) fn index(&mut self, e: E, st: u32) -> E {
        if self.tl_on {
            return self.index_said(e, st);
        }
        self.index0(e, st)
    }
    #[cold]
    #[inline(never)]
    fn index_said(&mut self, e: E, st: u32) -> E {
        let p = self.tl.pend.take();
        let n = self.tl.l.len();
        let lb = self.p;
        // A value without a place, which the index is read behind.
        let val = (self.tl.val, self.tl.val_tk);
        let ext = self.d.extm;
        let r = self.index0(e, st);
        self.tl_index((p, val), ext, e.ty(), r.ty(), n, lb);
        r
    }
    fn index0(&mut self, e: E, st: u32) -> E {
        let lb = self.p;
        let mut e = self.autoderef(e);
        if self.learn(e.ty()) {
            e = self.autoderef(e);
        }
        let ty = e.ty();
        let end = self.p + self.t().payload();
        self.p += 1;
        let ns = std::mem::replace(&mut self.nostruct, false);
        let (el, len) = match if mods(ty) == 0 { self.lk(ty) } else { Lt::Var } {
            Lt::Array(el, n) => (el, Some(n)),
            Lt::Slice(el) => (el, None),
            _ if self.on() => {
                self.p -= 1;
                self.nostruct = ns;
                let e = self.over_index(e, lb);
                self.begin(e);
                return e;
            }
            Lt::Var => self.untold_of(lb - 1, lb - 1),
            _ => {
                let m = format!("cannot index into a value of type `{}`", self.tn(ty));
                self.err(m)
            }
        };
        if len.is_some() {
            let (p, o) = self.place(e);
            e.set_v(L(p, o));
            if self.incl {
                self.note_all(p, o, ty);
                let a = self.addr(p, o);
                e.set_v(L(a, 0));
            }
        }
        if self.telling {
            self.results.push((lb, ty));
        }
        let (t0, cut) = (self.pos(), self.cut);
        self.d.extm = false;
        let parts = |s: &mut Self, v: V| match (v, len) {
            (L(p, o), Some(n)) => {
                let l = s.len_val(n);
                (p, o, l)
            }
            (F(p, l), _) => (p, 0, l),
            _ => {
                let z = s.imm(0);
                (z, 0, z)
            }
        };
        // Range index?
        let from = if self.macs { self.range_in() } else { vec![] };
        let (end0, end) = (end, from.last().map_or(end, |x| x.1));
        let mut lo = None;
        if !matches!(self.t(), k::DOT2 | k::DOT2EQ) {
            let w = if self.t().kind() == k::LP && self.has_comma(self.p + 1, self.p + self.t().payload()) {
                Ty::NONE
            } else {
                t::USIZE
            };
            let i = self.binary(1, w, ND);
            if self.on() && !self.prim(i.ty()) && self.sh(i.ty()) != t::NEVER {
                let i = self.rv(i);
                self.hzv(e.v(), t0);
                let (p, off, ln) = parts(self, e.v());
                let p = self.addr(p, off);
                self.nostruct = ns;
                self.range_out(from);
                if self.p != end0 {
                    self.err("expected `]`");
                }
                self.p += 1;
                let st = self.mkslice(el);
                self.st = lb;
                let e = self.index_by(E::new(st, F(p, ln)), i);
                self.begin(e);
                return e;
            }
            let given = self.sh(i.ty());
            if !given.is_local() && given != t::USIZE && self.prim(given) && given != t::NEVER {
                self.wrong_index(ty, given, lb + 1);
            }
            let i = self.coerce(i, t::USIZE);
            lo = Some(self.s(i));
        }
        let r = if self.t() == k::DOT2 || self.t() == k::DOT2EQ {
            self.gated("cannot call non-const operator");
            let incl = self.t() == k::DOT2EQ;
            self.p += 1;
            let t1 = self.pos();
            let mut hi = None;
            if self.p < end {
                let i = self.expr(t::USIZE, ND);
                let i = self.coerce(i, t::USIZE);
                hi = Some(self.s(i));
            }
            if let Some(l) = lo {
                self.hz(l, t1);
            }
            self.hzv(e.v(), t0);
            let (p, off, ln) = parts(self, e.v());
            let base = self.addr(p, off);
            let mut h = hi.unwrap_or(ln);
            self.st = lb;
            if hi.is_some() {
                self.chk(if incl { op::CHKIDX } else { op::CHKLE }, h, ln, pn::END);
            }
            if incl {
                let one = self.imm(1);
                h = self.bin(op::WADD, t::USIZE, h, one);
            }
            let mut v = (base, h);
            if let Some(l) = lo {
                self.chk(op::CHKLE, l, h, if hi.is_some() { pn::ORDER } else { pn::START });
                v.1 = self.bin(op::WSUB, t::USIZE, h, l);
                v.0 = self.e2(op::ELEM, el, base, l);
            }
            let e = E::new(self.mkslice(el), F(v.0, v.1));
            self.begin(e);
            e
        } else {
            let i = lo.unwrap();
            // The index comes first, then what lies between the variable and the element.
            if self.pos() > t0 {
                match e.v() {
                    L(p, o) if self.stale(p, cut, t0) => {
                        let p = self.again(p, cut, t0);
                        e.set_v(L(p, o));
                    }
                    F(p, l) if self.stale(p, cut, t0) => {
                        let (p, l) = (self.again(p, cut, t0), self.again(l, cut, t0));
                        e.set_v(F(p, l));
                    }
                    _ => {}
                }
            }
            self.cut = cut;
            let (p, off, ln) = parts(self, e.v());
            self.st = st;
            self.chk(op::CHKIDX, i, ln, pn::INDEX);
            let ne = self.norm(el, false);
            let (p, o) = match self.b.cval(i) {
                Some(c) if self.conc(ne) => {
                    let o = (c as u64).wrapping_mul(self.g.layout(ne).size as u64);
                    if o < 1 << 30 {
                        (p, off + o as u32)
                    } else {
                        (self.e2(op::ELEM, ne, p, i), off)
                    }
                }
                _ => (self.e2(op::ELEM, ne, p, i), off),
            };
            self.d.el = (p, o, ne);
            E::new(el, L(p, o))
        };
        self.nostruct = ns;
        self.range_out(from);
        if self.p != end0 {
            self.err("expected `]`");
        }
        self.p += 1;
        r
    }
    pub(super) fn chk(&mut self, o: u8, a: Ref, b: Ref, kind: u32) {
        if let (Some(x), Some(y)) = (self.b.cval(a), self.b.cval(b)) {
            if (x as u64) < y as u64 || o == op::CHKLE && x == y {
                return;
            }
            if kind == pn::INDEX && !self.cmode {
                self.doubt(o, t::USIZE, x, y);
            }
        } else if kind == pn::INDEX && !self.cmode {
            self.may_miss(a, b);
        }
        self.e2(o, t::USIZE, a, b);
        self.tell(kind);
    }
    pub(super) fn group_skip(&mut self) -> u32 {
        self.p += self.t().payload() + 1;
        self.p
    }

    /// Reads attributes in front of an element of a list, and skips it if they cut it out, and so on.
    #[cold]
    #[inline(never)]
    pub(crate) fn elem(&mut self) {
        while self.t() == k::HASH {
            let (q, r) = crate::collect::attrs(self.g, self.p);
            self.p = q;
            if matches!(self.t().kind(), k::RP | k::RB | k::RC | k::COMMA) {
                self.err("expected something after this attribute");
            }
            if r & crate::collect::OFF == 0 {
                return;
            }
            loop {
                // The parameters of a closure may have commas between them.
                if self.t() == k::OR
                    && (self.p == q
                        || !matches!(
                            self.g.tok(self.p - 1).kind(),
                            k::IDENT | k::INT..=k::BSTR | k::RP | k::RB | k::RC | k::NTC
                        ) && self.g.tok(self.p - 1) != kw(s::SELF))
                {
                    self.p += 1;
                    while !matches!(self.t().kind(), k::OR | k::EOF) {
                        self.p += if matches!(self.t().kind(), k::LP | k::LB | k::LC | k::NTO) {
                            self.t().payload()
                        } else {
                            0
                        } + 1;
                    }
                }
                match self.t().kind() {
                    k::RP | k::RB | k::RC | k::EOF => return self.g.cut_elem(q, self.p),
                    k::COMMA => {
                        self.p += 1;
                        break;
                    }
                    k::LP | k::LB | k::LC | k::NTO => self.p += self.t().payload() + 1,
                    k::PATH if self.at_lt(1) => self.p = self.g.skip_angles(self.p + 1),
                    _ => self.p += 1,
                }
            }
            self.g.cut_elem(q, self.p);
        }
    }
}
