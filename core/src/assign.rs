//! Destructuring assignment: `(a, s.b[i], _) = e`. As rustc has it: the value is taken apart into fresh variables, as
//! by a `let`; then these are assigned one by one, each place being evaluated just before.
use super::*;

/// A part of the value on its way: where its place is written, from `tk` to `end`, its type, and the variable that
/// holds it. `node`: where it was, in the trail.
struct Leaf {
    tk: u32,
    end: u32,
    ty: Ty,
    v: V,
    node: u32,
}
/// `place`: the value is still elsewhere, and what no part of the pattern takes stays there.
struct Parts {
    l: Vec<Leaf>,
    place: bool,
}

impl Fx<'_> {
    /// Is the group that begins at `q`, itself or what is in it, a pattern when something is assigned to it? `(x)` is
    /// not.
    pub(super) fn takes_apart(&self, q: u32) -> bool {
        let end = q + self.g.tok(q).payload();
        if self.g.tok(q).kind() == k::NTO {
            let c = if self.g.tok(q + 1).kind() == k::NTO {
                q + 1
            } else {
                self.ctor_group(q + 1)
            };
            return if matches!(self.g.tok(q + 1).kind(), k::LP | k::LB) {
                q + 1 + self.g.tok(q + 1).payload() + 1 == end && self.takes_apart(q + 1)
            } else {
                c != 0 && c + self.g.tok(c).payload() + 1 == end && (c != q + 1 || self.takes_apart(c))
            };
        }
        let t = self.g.tok(q + 1);
        self.g.tok(q).kind() != k::LP
            || q + 1 == end
            || matches!(t.kind(), k::LP | k::LB | k::DOT2)
            || t == kw(s::UNDERSCORE)
            || self.has_comma(q + 1, end)
            || t.kind() == k::NTO && q + 1 + t.payload() + 1 == end && self.takes_apart(q + 1)
    }
    /// Is `a..b`, the expansion of a macro, a pattern when something is assigned to it?
    pub(super) fn apart_in(&self, a: u32, b: u32) -> bool {
        let t = self.g.tok(a);
        if t == kw(s::UNDERSCORE) || a == b {
            return a + 1 == b;
        }
        let c = if matches!(t.kind(), k::LP | k::LB | k::NTO) {
            a
        } else {
            self.ctor_group(a)
        };
        c != 0 && c + self.g.tok(c).payload() + 1 == b && (c != a || self.takes_apart(a))
    }
    /// Is `a..b` the path of a unit struct or variant?
    pub(super) fn unit_at(&mut self, mut a: u32, mut b: u32) -> bool {
        while self.g.tok(a).kind() == k::NTO && a + self.g.tok(a).payload() + 1 == b {
            (a, b) = (a + 1, b - 1);
        }
        if a == b
            || (a..b).any(|q| !matches!(self.g.tok(q).kind(), k::IDENT | k::KW | k::PATH))
            || self.g.tok(a).kind() == k::IDENT && self.scope[self.g.tok(a).payload() as usize] != 0
        {
            return false;
        }
        let m = self.mark();
        self.p = a;
        let r = matches!(self.path(), P::Def(_, v) if self.p == b && matches!(dk(v), d::CTOR | d::VARIANT)
            && { let own = self.pty; self.ctor(v, own).3 == Form::Unit });
        self.rewind(&m);
        r
    }
    /// The assignment whose left side, a pattern, is at `tk..eq`.
    #[cold]
    pub(super) fn destructure(&mut self, tk: u32, eq: u32) -> E {
        self.p = eq + 1;
        let dr = self.dr;
        if self.g.tok(tk) == kw(s::UNDERSCORE) {
            let e = self.expr(Ty::NONE, ND);
            if self.tl_on && matches!(e.v(), L(..) | Var(_)) {
                self.tl.pend = None;
            }
            // A place is not even read.
            if !matches!(e.v(), L(..) | Var(_)) {
                self.dropped_at_once(tk, e.ty());
                if dr {
                    self.drop_unused(e);
                } else {
                    self.rv(e);
                }
            }
            return Self::unit();
        }
        let m0 = self.due();
        // As the `let` that it stands for keeps what it borrows; all of that ends with the statement.
        let old = if dr { self.begin_let() } else { (0, 0) };
        let longer = self.tl.longer.len();
        let e = self.expr(Ty::NONE, ND);
        self.tl.not_longer(longer);
        let e = self.given(e);
        if self.tl_on {
            self.tl_val(e);
            self.tl_scrut(e.ty(), eq + 1, false);
        }
        let mut out = Parts { l: vec![], place: matches!(e.v(), L(..)) };
        let e = if dr && self.nd(e.ty()) && matches!(e.v(), M(..)) {
            self.let_scrut(e, false)
        } else {
            self.scrut(e)
        };
        self.tagc = NOTAG;
        let end = std::mem::replace(&mut self.p, tk);
        let b0 = self.pends();
        self.take_apart(e, eq, &mut out);
        if self.p != eq {
            self.err("invalid left-hand side of assignment");
        }
        if dr {
            self.commit(b0);
            self.end_let(m0, old);
            self.enter(b0);
        }
        for x in out.l {
            self.p = x.tk;
            let pl = self.binary(1, Ty::NONE, ND);
            if self.tl_on {
                self.tl.val = x.node;
                self.tl.take_as(trail::K::Set);
            }
            if !matches!(pl.v(), Var(_) | L(..) | F(..) | Unit) || self.p != x.end {
                self.not_assignable(x.tk, eq, 70);
            }
            let pl = self.own(pl);
            let path = if dr { self.path_at(pl) } else { NONE };
            let r = self.pre(E::new(x.ty, x.v));
            let mut r = self.coerce(r, pl.ty());
            if dr {
                r = self.drop_old(pl, path, r);
            }
            self.assign(pl, r);
            if dr {
                self.filled(path);
            }
        }
        if dr {
            self.leave(m0);
        }
        self.p = end;
        Self::unit()
    }
    /// What begins at `start` is no place, which the assignment `sign` needs.
    #[cold]
    pub(super) fn not_assignable(&self, start: u32, sign: u32, code: u16) -> ! {
        CompileError::new(sign, "invalid left-hand side of assignment")
            .with_code(code)
            .beside(start, crate::marks::Extent::UpTo(sign), "cannot assign to this expression")
            .raise()
    }
    /// What is assigned to at `tk` is only one variant of several: that is told if all types are right.
    #[cold]
    fn one_of_several(&mut self, tk: u32) {
        self.others.push(CompileError::new(tk, "refutable pattern in assignment"));
    }
    /// Is what is at the cursor, up to `end`, the path of a unit struct or variant? Then that is checked, and nothing
    /// is left to do.
    fn unit_pat(&mut self, e: E, end: u32) -> bool {
        let tk = self.p;
        if self.g.tok(end - 1).kind() != k::IDENT
            && self.g.tok(end - 1) != kw(s::SELFTY)
            && !matches!(self.g.tok(end - 1), k::GT | k::SHR)
            || (tk..end).any(|q| matches!(self.g.tok(q).kind(), k::DOT | k::LP | k::LB | k::LC | k::STAR))
        {
            return false;
        }
        if let P::Def(_, vd) = self.path() {
            if self.p == end && matches!(dk(vd), d::CTOR | d::VARIANT) {
                let own = self.pty;
                let (ty, _, _, kind) = self.ctor(vd, own);
                if kind == Form::Unit {
                    if dk(vd) == d::VARIANT && self.g.adts[self.g.variants[di(vd)].adt].nvariants > 1 {
                        self.one_of_several(tk);
                    }
                    self.must(e.ty(), ty);
                    return true;
                }
            }
        }
        self.p = tk;
        self.tl.pend = None;
        false
    }
    /// The same for a part of what the pattern around is for.
    fn take_part(&mut self, el: trail::El, e: E, end: u32, out: &mut Parts) {
        let pp = self.tl.pp;
        if self.tl_on {
            self.tl.part(el);
        }
        self.take_apart(e, end, out);
        self.tl.pp = pp;
    }
    /// Takes `e` apart as the pattern at the cursor says, which is all there is up to `end`.
    fn take_apart(&mut self, e: E, end: u32, out: &mut Parts) {
        let tk = self.p;
        let t = self.t();
        if t == kw(s::UNDERSCORE) && tk + 1 == end {
            self.p += 1;
            return;
        }
        let close = |s: &Self, q: u32| q + s.g.tok(q).payload();
        match t.kind() {
            // What `recover.rs` leaves out.
            k::LC if self.telling && close(self, tk) + 1 == end => self.p = end,
            k::NTO if close(self, tk) + 1 == end => {
                self.p += 1;
                self.take_apart(e, end - 1, out);
                self.p = end;
            }
            k::MACID | k::IDENT | k::KW | k::PATH
                if {
                    let q = self.mac_at();
                    self.g.tok(q).kind() == k::MACID && close(self, q + 2) + 1 == end
                } =>
            {
                let (a, b, _) = self.expand();
                self.x.depth += 1;
                self.p = a;
                self.take_apart(e, b, out);
                self.x.depth -= 1;
                self.p = end;
            }
            k::LP | k::LB if close(self, tk) + 1 == end && self.takes_apart(tk) => {
                let end = end - 1;
                self.p += 1;
                if t.kind() == k::LP && self.p != end && !self.is_rest(self.p, end) && !self.has_comma(self.p, end) {
                    self.take_apart(e, end, out);
                    self.p = end + 1;
                    return;
                }
                let l = self.parts(end);
                let rest = l.iter().position(|q| self.is_rest(q.0, q.1));
                if let Some(second) = l.iter().skip(rest.map_or(l.len(), |r| r + 1)).find(|q| self.is_rest(q.0, q.1)) {
                    super::pat::second_rest(second.0, t.kind() == k::LP);
                }
                if t.kind() == k::LP && rest.is_none() && self.is_var(e.ty()) {
                    let s = self.fresh(l.len() as u32);
                    let t = if l.is_empty() {
                        t::UNIT
                    } else {
                        self.newlt(Lt::Tuple(Elems::own(s, l.len() as u32)))
                    };
                    self.unify(e.ty(), t);
                }
                if t.kind() == k::LB && rest.is_none() && self.is_var(e.ty()) {
                    let element = self.newvar(false);
                    let array = self.newlt(Lt::Array(element, Len::of(l.len() as u32)));
                    self.unify(e.ty(), array);
                }
                self.learn(e.ty());
                let e = e.typed(self.sh(e.ty()));
                let (n, known) = match self.lk_any(e.ty()) {
                    Lt::Tuple(l) if t.kind() == k::LP => (l.len(), true),
                    Lt::Array(_, n) if t.kind() == k::LB => {
                        (self.known_len(n, l.len() as u32, rest.is_none(), self.p), true)
                    }
                    _ if t.kind() == k::LP && l.is_empty() => {
                        self.must(e.ty(), t::UNIT);
                        (0, true)
                    }
                    _ if t.kind() == k::LP && e.ty() == t::UNIT => (0, true),
                    _ => (0, false),
                };
                if !known {
                    if self.is_var(e.ty()) {
                        fail(tk, "type annotations needed");
                    }
                    if t.kind() == k::LP {
                        self.no_tuple(tk, end, e.ty(), None);
                    }
                    super::pat::no_list(tk, &self.tn(e.ty()));
                }
                let given = l.len() as u32 - rest.is_some() as u32;
                if given > n || given != n && rest.is_none() {
                    if t.kind() == k::LP {
                        self.no_tuple(tk, end, e.ty(), Some(n));
                    }
                    super::pat::other_length(tk, n, given, rest.is_some());
                }
                if l.is_empty() {
                    self.p = end + 1;
                    return;
                }
                let (p, o) = self.place(e);
                // Of a place the elements are tracked, as in patterns. Those of a temporary are not: each becomes a
                // value of its own, in the reverse of the order they are dropped in, which is rustc's: the elements
                // that the pattern takes and the runs between them backwards, a run itself forwards.
                let mut own = vec![];
                if let (Lt::Array(t, _), true) = (self.lk(e.ty()), self.dr && !out.place) {
                    if self.nd(t) {
                        self.moved(p, o, e.ty());
                        let ne = self.norm(t, false);
                        own.resize(n as usize, Self::unit());
                        let part = |i: u32| {
                            let r = rest.map_or(n, |r| r as u32);
                            let q = if i < r {
                                i
                            } else if i < r + n - given {
                                return true;
                            } else {
                                i - (n - given) + 1
                            };
                            self.g.tok(l[q as usize].0) == kw(s::UNDERSCORE)
                        };
                        let loose: Vec<bool> = (0..n).map(part).collect();
                        let mut a = 0;
                        while a < n {
                            let mut b = a + 1;
                            while loose[a as usize] && b < n && loose[b as usize] {
                                b += 1;
                            }
                            for i in (a..b).rev() {
                                let (q, x) = (self.addr(p, o), self.imm(i as i64));
                                let q = self.e2(op::ELEM, ne, q, x);
                                own[i as usize] = self.own_temp(E::new(t, M(q, 0)), true);
                            }
                            a = b;
                        }
                    }
                }
                for (i, &(a, b)) in l.iter().enumerate() {
                    if rest == Some(i) {
                        continue;
                    }
                    let i = if rest.is_some_and(|r| r < i) {
                        n - (l.len() - i) as u32
                    } else {
                        i as u32
                    };
                    let x = match self.lk(e.ty()) {
                        Lt::Tuple(s) => {
                            let t = self.telem(s, i);
                            self.sub(p, o, e.ty(), i, t)
                        }
                        Lt::Array(..) if !own.is_empty() => own[i as usize],
                        Lt::Array(t, _) => {
                            let ne = self.norm(t, false);
                            let at = if self.conc(ne) {
                                self.g.layout(ne).size as u64 * i as u64 + o as u64
                            } else {
                                u64::MAX
                            };
                            let (q, at) = if at < 1 << 30 {
                                (p, at as u32)
                            } else {
                                let (q, i) = (self.addr(p, o), self.imm(i as i64));
                                (self.e2(op::ELEM, ne, q, i), 0)
                            };
                            if self.dr && self.nd(t) {
                                self.note_field((p, o), e.ty(), i, t, (q, at));
                            }
                            if self.incl {
                                self.note_all(p, o, e.ty());
                            }
                            E::new(t, L(q, at))
                        }
                        _ => unreachable!(),
                    };
                    self.p = a;
                    self.take_part(
                        if t.kind() == k::LP {
                            trail::El::Field(trail::PART | i)
                        } else {
                            trail::El::At(2 * i, 0)
                        },
                        x,
                        b,
                        out,
                    );
                }
                self.p = end + 1;
            }
            k::IDENT | k::KW | k::PATH | k::LT | k::SHL if self.unit_pat(e, end) => {}
            k::IDENT | k::KW | k::LT | k::SHL
                if {
                    let q = self.ctor_group(tk);
                    q != 0 && close(self, q) + 1 == end
                } =>
            {
                let P::Def(td, vd) = self.path() else {
                    self.err("invalid left-hand side of assignment")
                };
                let named = self.t().kind() == k::LC;
                let vd = if named { braced(td, vd) } else { vd };
                let td = self.unalias(td);
                let x = match dk(vd) {
                    d::VARIANT => vd,
                    d::CTOR if !named => vd,
                    _ if named && dk(td) == d::TYPE && di(td) >= t::NPRIM as usize => match self.g.tys[td.ty()] {
                        Tk::Struct(a) => a.def(),
                        _ => Def::NONE,
                    },
                    _ => Def::NONE,
                };
                if x.is_none() {
                    self.err("invalid left-hand side of assignment");
                }
                if dk(x) == d::VARIANT && self.g.adts[self.g.variants[di(x)].adt].nvariants > 1 {
                    self.one_of_several(tk);
                }
                let own = self.pty;
                let (ty, fields, n, kind) = self.ctor(x, own);
                if named == (kind == Form::Tuple) && !(named && matches!(self.peek(1).kind(), k::INT | k::RC))
                    || kind == Form::Unit && !named
                {
                    self.wrong_kind_of_pattern(self.p, x);
                }
                self.must(e.ty(), ty);
                let ty = self.sh(e.ty());
                self.p += 1;
                let end = end - 1;
                let l = self.parts(end);
                let rest = l.iter().position(|q| {
                    if named {
                        self.g.tok(q.0) == k::DOT2 && q.0 + 1 == q.1
                    } else {
                        self.is_rest(q.0, q.1)
                    }
                });
                let given = l.len() as u32 - rest.is_some() as u32;
                if given > n || given != n && rest.is_none() || named && rest.is_some_and(|r| r + 1 != l.len()) {
                    self.err("the pattern does not have the fields of the type");
                }
                if given == 0 {
                    self.p = end + 1;
                    return;
                }
                let (p, o) = self.place(e);
                let mut seen = vec![];
                for (i, &(mut a, b)) in l.iter().enumerate() {
                    if rest == Some(i) {
                        continue;
                    }
                    let mut i = if rest.is_some_and(|r| r < i) {
                        n - (l.len() - i) as u32
                    } else {
                        i as u32
                    };
                    if named {
                        let nt = self.g.tok(a);
                        i = if nt.kind() == k::INT {
                            nt.payload()
                        } else {
                            self.g
                                .fields
                                .slice(fields as usize, n as usize)
                                .iter()
                                .position(|f| f.name == nt.payload() && nt.kind() == k::IDENT)
                                .map_or(n, |x| x as u32)
                        };
                        self.p = a;
                        if i >= n || seen.contains(&i) {
                            self.err("no such field, or named twice");
                        }
                        seen.push(i);
                        if self.g.tok(a + 1) == k::COLON {
                            a += 2;
                        } else if a + 1 != b {
                            self.err("expected `,`");
                        }
                    }
                    self.see_field(
                        &self.g.fields[(fields + i) as usize],
                        if self.g.tok(a - 1) == k::COLON { a - 2 } else { a },
                    );
                    let (ft, fp, fo) = self.fplace(ty, p, o, fields + i);
                    self.p = a;
                    self.take_part(trail::El::Field(fields + i), E::new(ft, L(fp, fo)), b, out);
                }
                self.p = end + 1;
            }
            _ => {
                let mut node = NONE;
                if self.tl_on {
                    self.tl_take();
                    node = self.tl.pp;
                }
                let e = if self.incl { self.leaf(e) } else { e };
                let v = if self.dr && self.nd(e.ty()) {
                    self.bind_value(NONE, e)
                } else {
                    let r = self.rv(e);
                    let v = self.storage(e.ty());
                    self.assign(E::new(e.ty(), v), r);
                    v
                };
                out.l.push(Leaf { tk, end, ty: e.ty(), v, node });
                self.p = end;
            }
        }
    }
    /// Is the part `a..b` a `..`, also of a macro?
    #[inline]
    fn is_rest(&mut self, a: u32, b: u32) -> bool {
        self.g.tok(a) == k::DOT2 && a + 1 == b || a < b && self.rest_at(a, true) == b - a
    }
    /// The bracket after the path at `q`, or 0.
    fn ctor_group(&self, mut q: u32) -> u32 {
        loop {
            let t = self.g.tok(q);
            q = match t.kind() {
                k::LT | k::SHL => self.g.skip_angles(q),
                k::IDENT | k::KW => q + 1,
                _ => return 0,
            };
            if self.g.tok(q) != k::PATH {
                return if matches!(self.g.tok(q).kind(), k::LP | k::LC) {
                    q
                } else {
                    0
                };
            }
            q += 1;
        }
    }
    /// Start and end of each of the parts between commas from the cursor to `end`.
    pub(super) fn parts(&self, end: u32) -> Vec<(u32, u32)> {
        let (mut q, mut l, mut a) = (self.p, vec![], self.p);
        while q < end {
            let t = self.g.tok(q);
            match t.kind() {
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::PATH if matches!(self.g.tok(q + 1), k::LT | k::SHL) => {
                    q = self.g.skip_angles(q + 1);
                    continue;
                }
                k::COMMA => {
                    if a == q {
                        fail(q, "expected expression");
                    }
                    l.push((a, q));
                    a = q + 1;
                }
                _ => {}
            }
            q += 1;
        }
        if a < end {
            l.push((a, end));
        }
        l
    }
}
