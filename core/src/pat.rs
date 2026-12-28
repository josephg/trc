//! Patterns: reads one at the cursor, tests the value, binds names. What it is made of is noted for `exh`, which
//! decides later whether something is missing.
use super::*;

/// What a pattern asks of a value. `len`: with its parts, which follow; `fi`: part of the node around it.
#[derive(Clone, Copy)]
pub struct Pn {
    pub k: u8,
    pub x: u8,
    pub len: u32,
    pub fi: u32,
    pub ty: Ty,
    pub a: i128,
    pub b: i128,
}
/// Alternatives | anything | variant `a` | the `a` fields of a struct or tuple | `a..=b`: the bits, extended as the
/// type is | `a` elements, then if `x` any number, then `b` | text | text with hash `a`, length `b`
pub mod pn {
    pub const OR: u8 = 0;
    pub const WILD: u8 = 1;
    pub const VAR: u8 = 2;
    pub const REC: u8 = 3;
    pub const NUM: u8 = 4;
    pub const SEQ: u8 = 5;
    pub const STR: u8 = 6;
    /// `x` of `NUM`: without start, without end, without the end itself.
    pub const NOLO: u8 = 1;
    pub const NOHI: u8 = 2;
    pub const EXCL: u8 = 4;
}
/// Value of a constant: a scalar, or what is in an object at an offset.
#[derive(Clone, Copy)]
enum Cv {
    Num(i128),
    At(u32, u32),
}
/// `v` of type `ty` as a number in its order: a large `u128` has no other.
#[inline]
pub(super) fn order(ty: Ty, v: i128) -> i128 {
    if ty == t::U128 {
        v ^ i128::MIN
    } else {
        v
    }
}
fn hash(b: &[u8]) -> i64 {
    b.iter()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01b3)) as i64
}

const UNPREDICTABLE: &str = "function pointers and raw pointers not derived from integers in patterns behave \
    unpredictably and should not be relied upon";

/// The pattern `[..]` at `open` is for a value of type `name`.
#[cold]
pub(super) fn no_list(open: u32, name: &str) -> ! {
    fail(open, format!("expected an array or slice, found `{name}`"))
}
/// The pattern `[..]` at `open` has `given` elements, the array that it is for `n`.
#[cold]
pub(super) fn other_length(open: u32, n: u32, given: u32, has_rest: bool) -> ! {
    let least = if has_rest { "at least " } else { "" };
    let elements = |count: u32| format!("{count} element{}", if count == 1 { "" } else { "s" });
    let label = if has_rest {
        format!("pattern cannot match array of {}", elements(n))
    } else {
        format!("expected {}", elements(n))
    };
    let msg = format!("pattern requires {least}{} but array has {n}", elements(given));
    CompileError::new(open, msg).label(label).raise()
}
/// The second `..` in a pattern is at `at`.
#[cold]
pub(super) fn second_rest(at: u32, in_tuple: bool) -> ! {
    let kind = if in_tuple { "tuple" } else { "slice" };
    fail(at, format!("`..` can only be used once per {kind} pattern"))
}
impl Fx<'_> {
    pub(super) fn bindname(&mut self, name: u32, e: E, mode: u32) {
        self.bound_at = self.p - 1;
        if !self.tl_on {
            return self.bindname0(name, e, mode);
        }
        self.tl.pend = None;
        self.tl_bind(name, e.ty(), mode);
        self.tl.quiet += 1;
        self.bindname0(name, e, mode);
        self.tl.pend = None;
        self.tl.quiet -= 1;
    }
    fn bindname0(&mut self, name: u32, e: E, mode: u32) {
        let e = if self.incl {
            let e = self.leaf(e);
            if mode == 0 {
                self.note_value(e);
            }
            e
        } else {
            e
        };
        if self.dr && mode == 0 && self.nd(e.ty()) {
            self.bind_value(name, e);
            if self.arm {
                self.lend(name, e);
            }
            return;
        }
        let (ty, v) = if mode == 0 {
            (e.ty(), self.rv(e).v())
        } else {
            let e = if mode == MUTREF { self.own(e) } else { e };
            if self.pk {
                self.aligned(e);
            }
            let v = self.addr_of(e);
            if self.incl {
                self.note_ref(v, mode, e.ty());
            }
            (self.ptr_to(self.sh(e.ty()), mode), v)
        };
        if mode == 0 && matches!(v, F(..)) && self.unsized_(ty) {
            self.no_size(ty, self.p - 1);
        }
        // A later alternative of an or-pattern re-binds the same storage.
        if let Some(x) = self.bound(name) {
            self.must(x.ty(), ty);
            self.assign(x.typed(ty), E::new(ty, v));
            if self.arm && mode == 0 {
                self.lend(name, e);
            }
            return;
        }
        let pl = self.storage(ty);
        self.assign(E::new(ty, pl), E::new(ty, v));
        self.push_var(name, ty, pl);
        if self.arm && mode == 0 {
            self.lend(name, e);
        }
    }
    /// What the pattern has already bound `name` to. Only another alternative may do so.
    #[inline]
    pub(super) fn bound(&mut self, name: u32) -> Option<E> {
        for i in self.bind_base..self.undo.len() {
            if self.undo[i].0 == name {
                return Some(self.rebound(name, i));
            }
        }
        None
    }
    #[inline(never)]
    fn rebound(&mut self, name: u32, i: usize) -> E {
        if i < self.alt_lo || self.again.contains(&name) {
            let m = format!("identifier `{}` is bound more than once in the same pattern", self.g.name(name));
            self.err(m);
        }
        self.same_mode(name);
        self.again.push(name);
        self.vars[self.scope[name as usize] as usize - 1]
    }
    /// Pattern with alternatives. `fail` 0 means irrefutable position.
    pub(super) fn pattern(&mut self, e: E, mode: u32, fail: u32) {
        self.eat(k::OR);
        // Any `|` at this depth?
        let mut q = self.p;
        let mut alts = false;
        loop {
            let t = self.g.tok(q);
            match t.kind() {
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::PATH if matches!(self.g.tok(q + 1), k::LT | k::SHL) => {
                    q = self.g.skip_angles(q + 1);
                    continue;
                }
                k::OR => {
                    alts = true;
                    break;
                }
                k::COMMA | k::RP | k::RB | k::RC | k::FATARROW | k::EQ | k::EOF | k::NTC | k::COLON | k::SEMI => break,
                k::KW if t == kw(s::IF) || t == kw(s::IN) => break,
                _ => {}
            }
            q += 1;
        }
        let top = std::mem::take(&mut self.d.top);
        if !alts {
            return self.pat1(e, mode, fail);
        }
        if self.choosing {
            return self.pick_alt(e, mode, fail);
        }
        let or = self.pnote(pn::OR, Ty::NONE, 0, 0);
        if self.tl_on {
            self.room.tl.put(trail::K::Alts, 0, self.room.p, 0, 0);
        }
        let ok = self.label();
        let tagc = self.tagc;
        let (mut sel, mut k) = (NONE, 0);
        // All alternatives must bind the same names: `n` of them, new ones from `a0` on or bound again in an
        // alternative around this.
        let (lo, a0, r0, mut n) = (self.alt_lo, self.undo.len(), self.again.len(), 0);
        loop {
            let next = self.label();
            self.tagc = tagc;
            let b0 = self.pends();
            self.again.truncate(r0);
            let k0 = self.pn.len();
            self.pat1(e, mode, next);
            if self.pn.len() == k0 {
                self.pnote(pn::WILD, Ty::NONE, 0, 0);
            }
            if k == 0 {
                n = self.undo.len() - a0 + self.again.len() - r0;
                self.alt_lo = lo.min(a0);
            } else if self.again.len() - r0 != n || self.undo.len() - a0 > n {
                self.not_in_all();
            }
            if self.pends() > b0 {
                if top {
                    self.commit(b0);
                } else {
                    self.select_alt(b0, &mut sel, k);
                }
            }
            k += 1;
            if self.eat(k::OR) {
                if self.tl_on {
                    self.room.tl.put(trail::K::Alt, 0, self.room.p, 0, 0);
                }
                self.jmp(ok);
                self.bind(next);
                if self.b.labels[next as usize].refs == 0 {
                    self.dead = true;
                }
                self.not_variant(next);
            } else {
                self.alias(next, fail);
                break;
            }
        }
        self.alt_lo = lo;
        if lo == usize::MAX {
            self.again.truncate(r0);
        }
        if self.tl_on {
            self.room.tl.put(trail::K::AltEnd, 0, self.room.p, 0, 0);
        }
        self.bind(ok);
        self.noted(or);
    }
    /// Reads only the alternative that is due of the pattern at the cursor.
    #[cold]
    fn pick_alt(&mut self, e: E, mode: u32, fail: u32) {
        let mut l = self.alts(self.p, u32::MAX);
        let end = l.pop().unwrap();
        let i = self.chosen;
        self.chosen += 1;
        if i == self.choice.len() {
            self.choice.push((0, l.len() as u32));
        }
        let c = self.choice[i].0 as usize;
        self.p = l[c];
        self.pat1(e, mode, fail);
        if self.p != l.get(c + 1).map_or(end, |q| q - 1) {
            self.err("unexpected token in pattern");
        }
        self.p = end;
    }
    /// Where the alternatives of the pattern at `q` start, then where it ends, which is not after `to`.
    pub(super) fn alts(&self, mut q: u32, to: u32) -> Vec<u32> {
        let mut l = vec![q];
        while q < to {
            let t = self.g.tok(q);
            match t.kind() {
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::PATH if matches!(self.g.tok(q + 1), k::LT | k::SHL) => {
                    q = self.g.skip_angles(q + 1);
                    continue;
                }
                k::OR => l.push(q + 1),
                k::COMMA | k::RP | k::RB | k::RC | k::NTC | k::FATARROW | k::EQ | k::EOF => break,
                k::KW if t == kw(s::IF) || t == kw(s::IN) => break,
                _ => {}
            }
            q += 1;
        }
        l.push(q);
        l
    }
    /// Is there a pattern in one of the groups in `a..b` of which more than one alternative may match a value? Then a
    /// guard that fails is asked again for the next. `inner`: the tokens are those in a group.
    pub(super) fn ambiguous(&mut self, a: u32, b: u32, inner: bool) -> bool {
        // What a macro makes is not known yet.
        if self.macs && (a..b).any(|q| self.g.tok(q).kind() == k::MACID) {
            return true;
        }
        if !(a..b).any(|q| self.g.tok(q) == k::OR) {
            return false;
        }
        let mut q = a;
        while q < b {
            // Before the pattern of a field comes its name.
            if inner && self.g.tok(q + 1) == k::COLON {
                q += 2;
            }
            if self.g.tok(q) == k::OR {
                q += 1;
            }
            let mut l = self.alts(q, b);
            let end = l.pop().unwrap();
            if inner && l.len() > 1 && !self.disjoint(&l) {
                return true;
            }
            while q < end {
                let n = self.g.tok(q).payload();
                if matches!(self.g.tok(q).kind(), k::LP | k::LB | k::LC | k::NTO) {
                    if self.ambiguous(q + 1, q + n, true) {
                        return true;
                    }
                    q += n;
                }
                q += 1;
            }
            q = end + 1;
        }
        false
    }
    /// Do the alternatives that start at these tokens begin with different variants or literals?
    pub(super) fn disjoint(&mut self, l: &[u32]) -> bool {
        let mut seen = vec![];
        for &q in l {
            let t = self.g.tok(q);
            let one = |s: &Self, q: u32| matches!(s.g.tok(q).kind(), k::OR | k::COMMA | k::RP | k::RB | k::RC | k::NTC);
            let x = match t.kind() {
                k::INT | k::INTBIG | k::CHAR | k::BYTE if one(self, q + 1) => (1, t),
                k::MINUS if self.g.tok(q + 1).kind() == k::INT && one(self, q + 2) => (2, self.g.tok(q + 1)),
                k::KW if t == kw(s::TRUE) || t == kw(s::FALSE) => (1, t),
                k::IDENT | k::KW
                    if t.kind() == k::IDENT
                        || matches!(t.payload(), s::SELFTY | s::SELF | s::CRATE | s::SUPER | s::NPRE..) =>
                {
                    let p = std::mem::replace(&mut self.p, q);
                    let i = Some(t.payload() as usize).filter(|i| i < &self.g.nsym.peek());
                    let v = i.map_or(0, |i| std::mem::replace(&mut self.scope[i], 0));
                    let r = self.path();
                    if let Some(i) = i {
                        self.scope[i] = v;
                    }
                    let nx = self.g.tok(std::mem::replace(&mut self.p, p)).kind();
                    match r {
                        P::Def(td, vd) => match if nx == k::LC { braced(td, vd) } else { vd } {
                            x if dk(x) == d::VARIANT => (3, x.bits()),
                            _ => return false,
                        },
                        _ => return false,
                    }
                }
                _ => return false,
            };
            if seen.contains(&x) {
                return false;
            }
            seen.push(x);
        }
        true
    }
    pub(super) fn test(&mut self, o: u8, ty: Ty, a: Ref, b: Ref, fail_: u32) {
        let c = self.bin(o, ty, a, b);
        if fail_ != 0 {
            self.br(false, c, fail_);
        }
    }
    /// A literal, or a constant by its path: its value.
    fn patlit(&mut self, ty: Ty) -> i128 {
        let v = self.patlit1(ty);
        if self.is_flo(ty) && !self.less(ty, v, v, op::EQ) {
            self.err("cannot use NaN in patterns");
        }
        v
    }
    /// The kind of a type that is some float.
    fn fkind(&self, ty: Ty) -> u8 {
        match self.kind(ty) {
            0 => KF64,
            9 => KF16,
            k => k,
        }
    }
    fn less(&self, ty: Ty, a: i128, b: i128, o: u8) -> bool {
        if self.wide(ty) {
            soft::quads(o, a as u128, b as u128)
        } else {
            fold(o, a as i64, b as i64, self.fkind(ty)) == Some(1)
        }
    }
    fn patlit1(&mut self, ty: Ty) -> i128 {
        if matches!(self.t().kind(), k::IDENT | k::LT | k::SHL | k::PATH)
            || self.t().kind() == k::KW
                && matches!(self.t().payload(), s::SELFTY | s::SELF | s::CRATE | s::SUPER | s::NPRE..)
        {
            let q = self.p;
            match self.path() {
                P::Par(..) => fail(q, "const parameters cannot be referenced in patterns"),
                P::Def(_, v) if dk(v) == d::CONST => {
                    let own = self.pty;
                    if self.g.consts[ConstId::of(v)].kind.is_static() {
                        fail(q, "statics cannot be referenced in patterns");
                    }
                    self.learn(ty);
                    let c = ConstId::of(v);
                    let (t, v) = self.const_val(c, own, self.p - 1, ty);
                    if self.tl_on {
                        let args = self.tl.of_const;
                        self.tl_constant(c, q, args, t, NONE);
                    }
                    self.must(ty, t);
                    let v = if self.wide(ty) { self.wide_cv(v) } else { v };
                    let Cv::Num(v) = v else {
                        fail(q, "only `char` and numeric types are allowed in range patterns")
                    };
                    return v;
                }
                P::MinMax(..) => self.p = q,
                P::Var(_) => fail(
                    q,
                    format!(
                        "the variable `{}` is only known when the program runs, and cannot be used in a pattern",
                        self.path_text(q, self.p)
                    ),
                ),
                _ => self.unknown_pat(q),
            }
            let e = self.path_expr(Ty::NONE, ND);
            self.must(ty, e.ty());
            return self.litval(e);
        }
        let e = self.unary_lit(ty);
        self.must(ty, e.ty());
        self.litval(e)
    }
    fn litval(&mut self, e: E) -> i128 {
        if self.wide(e.ty()) {
            let h = self.halves(e);
            return self.wval(h).unwrap() as i128;
        }
        let v = self.s(e);
        if rk(v) == TMP {
            let single = self.fkind(e.ty()) == KF32;
            let i = self.b.insts[ri(v)];
            // `-0.0` of a type that is not known yet.
            let (i, sign) = if i.op == op::NEG && rk(i.a) == TMP {
                (self.b.insts[ri(i.a)], if single { 1 << 31 } else { i64::MIN })
            } else {
                (i, 0)
            };
            if i.op == op::FCONST {
                return (self.b.cval(if single { i.b } else { i.a }).unwrap() ^ sign) as i128;
            }
        }
        self.lit(v).unwrap() as i128
    }
    fn unary_lit(&mut self, ty: Ty) -> E {
        let neg = self.eat(k::MINUS);
        if neg {
            self.neg = self.p;
        }
        if !matches!(self.t().kind(), k::INT | k::INTBIG | k::FLOAT | k::CHAR | k::BYTE)
            && self.t() != kw(s::TRUE)
            && self.t() != kw(s::FALSE)
        {
            self.err("expected pattern");
        }
        let e = self.primary(ty, ND);
        if neg {
            self.room.negs.push((e.ty(), self.room.p - 1));
        }
        if neg && self.wide(e.ty()) {
            return self.wneg(e, true);
        }
        if neg && self.is_flo(e.ty()) {
            let r = self.s(e);
            return E::new(
                e.ty(),
                S(match self.b.cval(r) {
                    Some(v) => {
                        let v = self.fneg(e.ty(), v);
                        self.imm(v)
                    }
                    _ => self.e1(op::NEG, e.ty(), r, 0),
                }),
            );
        }
        if neg {
            let S(r) = e.v() else { unreachable!() };
            let v = self.b.cval(r).unwrap();
            return E::new(e.ty(), S(self.imm(v.wrapping_neg())));
        }
        e
    }
    pub(super) fn strip(&mut self, mut e: E, mut mode: u32) -> (E, u32) {
        loop {
            let t = self.sh(e.ty());
            e.set_ty(t);
            let m = mods(t);
            if m == 0 {
                if self.learn(t) {
                    continue;
                }
                return (e, mode);
            }
            let kd = self.der(t).0;
            if kd > MUTREF {
                return (e, mode);
            }
            if self.tl_on {
                self.tl.part(trail::El::Deref);
            }
            mode = if kd == REF || mode == REF { REF } else { MUTREF };
            e = self.deref(e);
        }
    }
    /// Makes `ty`, unknown so far, a tuple of as many elements as the pattern from the cursor to `end` has.
    #[cold]
    fn tuple_shape(&mut self, ty: Ty, end: u32) {
        let (mut q, mut n) = (self.p, 1);
        while q < end {
            let t = self.g.tok(q);
            match t.kind() {
                k::LP | k::LB | k::LC => q += t.payload(),
                k::DOT2 => self.err("type annotations needed"),
                k::PATH if matches!(self.g.tok(q + 1), k::LT | k::SHL) => {
                    q = self.g.skip_angles(q + 1);
                    continue;
                }
                k::COMMA if q + 1 < end => n += 1,
                _ => {}
            }
            q += 1;
        }
        let s = self.fresh(n);
        let t = self.newlt(Lt::Tuple(Elems::own(s, n)));
        self.unify(ty, t);
        if !self.pending.is_empty() {
            self.poll(true);
        }
    }
    /// The range from `start` to the cursor, a pattern for a `ty`, holds nothing.
    #[cold]
    fn no_range(&self, ty: Ty, start: u32, has_end: bool) -> ! {
        // Maybe because one end is no value of that type.
        let size = if is_int(ty) { self.g.layout(ty).size as u32 } else { 16 };
        for q in start..self.p {
            let is_negative = q > start && self.g.tok(q - 1) == k::MINUS;
            let most = (u128::MAX >> (128 - 8 * size + is_signed(ty) as u32)) + is_negative as u128;
            let digits: String = self.g.tok_text(self.g.tok(q)).chars().filter(|c| *c != '_').collect();
            if self.g.tok(q).kind() == k::INT && digits.parse().is_ok_and(|value: u128| value > most) {
                fail(q - is_negative as u32, format!("literal out of range for `{}`", self.g.tyname(ty)));
            }
        }
        let than = if has_end { "less than or equal to" } else { "less than" };
        fail(start, format!("lower bound for range pattern must be {than} upper bound"))
    }
    /// A deny-by-default lint of rustc: the new variable `n` has the name of a variant of its type.
    #[cold]
    fn like_variant(&mut self, t: Ty, n: u32, tk: u32) {
        let mut t = self.sh(t);
        while mods(t) != 0 {
            t = self.der(t).1;
            t = self.sh(t);
        }
        let Some(a) = self.adt_of(t) else { return };
        let x = self.g.names.get(Owner::of_type(self.g.adts[a].ty), n).val;
        if dk(x) == d::VARIANT && self.g.variants[di(x)].kind == Form::Unit && !self.g.old.making {
            let m = format!(
                "pattern binding `{}` is named the same as one of the variants of the type `{}`",
                self.g.name(n),
                self.tn(t)
            );
            denied::found(self.g, tk, crate::lint::l::bindings_with_variant_name, m);
        }
    }
    /// The name `n` at `tk`, without `mut`, has become a variable of type `t` because `binds` said so. Where that has
    /// looked at this place alone, the name may still be that of a variant.
    #[inline]
    pub(super) fn bound_alone(&mut self, tk: u32, n: u32, t: Ty) {
        if self.g.marks_of(n) & 1 != 0 {
            self.like_variant(t, n, tk);
        }
    }
    /// `ref`, `mut` or `@` make the name at `q` a new variable, which must not hide a constant or constructor. Is there
    /// nothing to look at when the plain name `n` binds? Most are no constant anywhere. The code of the library is the
    /// same in every program, and that of a project whichever crates were read before: for it only this place counts.
    #[inline(always)]
    pub(super) fn binds(&mut self, n: u32) -> bool {
        self.g.marks_of(n) & 1 == 0 || self.no_const(n)
    }
    #[cold]
    #[inline(never)]
    fn no_const(&mut self, n: u32) -> bool {
        (self.g.win.no != 0 || self.g.in_lib(self.module))
            && !matches!(dk(self.scoped(self.module, n, 1)), d::CONST | d::CTOR | d::VARIANT)
    }
    fn no_shadow(&mut self, q: u32, n: u32) {
        if self.g.marks_of(n) & 1 != 0 {
            let def = self.scoped(self.module, n, 1);
            if matches!(dk(def), d::CONST | d::CTOR | d::VARIANT) {
                self.cannot_shadow(q, def);
            }
        }
    }
    /// `&pat` or `&mut pat` for a value of unknown type.
    #[cold]
    fn ref_shape(&mut self, ty: Ty, m: u32) -> Ty {
        let v = self.newvar(false);
        let r = self.ptr_to(v, m);
        self.unify(ty, r);
        r
    }
    /// Fails, as what is of type `want` is no tuple with as many elements as the pattern `open..=end`. `wanted`: how
    /// many it has, if it is one.
    #[cold]
    pub(super) fn no_tuple(&self, open: u32, end: u32, want: Ty, wanted: Option<u32>) -> ! {
        let parts = crate::spans::list(self.g, open + 1, end);
        let count = parts.iter().filter(|part| self.g.tok(**part) != k::DOT2).count();
        let name = match count {
            1 => "(_,)".into(),
            _ => format!("({})", vec!["_"; count].join(", ")),
        };
        let error = self.unlike_pattern(open, want, "tuple", &name);
        let Some(wanted) = wanted else { error.raise() };
        let elements = |count: usize| format!("{count} element{}", if count == 1 { "" } else { "s" });
        let (wanted, count) = (elements(wanted as usize), elements(count));
        error
            .label(format!("expected a tuple with {wanted}, found one with {count}"))
            .raise()
    }
    pub(super) fn pat1(&mut self, e: E, mode: u32, fl: u32) {
        if !self.tl_on {
            return self.pat1_(e, mode, fl);
        }
        let pp = self.tl.pp;
        self.pat1_(e, mode, fl);
        self.tl.pp = pp;
    }
    fn pat1_(&mut self, e: E, mode: u32, fl: u32) {
        if crate::par::here() < self.low {
            self.deep();
        }
        let t = self.t();
        match t.kind() {
            k::KW if t == kw(s::UNDERSCORE) => {
                self.p += 1;
            }
            k::KW if t == kw(s::REF) || t == kw(s::MUT) => {
                let m;
                if self.eat(kw(s::REF)) {
                    m = if self.eat(kw(s::MUT)) { MUTREF } else { REF };
                } else {
                    self.p += 1;
                    m = 0;
                    if self.eat(kw(s::REF)) {
                        self.gate("mut_ref", "mutable by-reference bindings are experimental");
                    }
                }
                let q = self.p;
                let n = self.ident();
                self.no_shadow(q, n);
                let n = self.bsym(q, n);
                self.at_pat(n, e, m, mode, fl);
            }
            k::IDENT
                if self.peek(1) == k::AT && {
                    self.no_shadow(self.p, t.payload());
                    false
                } => {}
            k::IDENT
                if {
                    let n = self.peek(1);
                    n != k::PATH && !(n.kind() == k::LP || n.kind() == k::LC) && n != k::DOT2EQ && n != k::DOT2
                } && (self.g.marks_of(t.payload()) & 1 == 0
                    || !matches!(
                        dk(self.scoped(
                            if self.p >= self.sited {
                                self.g.near(
                                    self.p,
                                    if self.home == NONE { self.module } else { self.home },
                                    t.payload(),
                                )
                            } else {
                                self.module
                            },
                            t.payload(),
                            1
                        )),
                        d::CONST | d::CTOR | d::VARIANT
                    )) =>
            {
                if self.g.marks_of(t.payload()) & 1 != 0 && self.cpar(t.payload()).is_some() {
                    self.err("const parameters cannot be referenced in patterns");
                }
                if self.g.marks_of(t.payload()) & 1 != 0 && mode == 0 && self.peek(1) != k::AT {
                    self.like_variant(e.ty(), t.payload(), self.p);
                }
                let n = self.bsym(self.p, t.payload());
                self.p += 1;
                self.at_pat(n, e, mode, mode, fl);
            }
            k::AND | k::ANDAND => {
                self.p += 1;
                let m = if self.eat(kw(s::MUT)) { MUTREF } else { REF };
                let q = self.p;
                let mut e = e;
                for &m in &[REF, m][(t != k::ANDAND) as usize..] {
                    let ty = self.sh(e.ty());
                    let ty = if self.is_var(ty) { self.ref_shape(ty, m) } else { ty };
                    if mods(ty) == 0 || self.der(ty).0 != m {
                        let (kind, name) = match m {
                            REF => ("reference", "&_"),
                            _ => ("mutable reference", "&mut _"),
                        };
                        self.unlike_pattern(q - 1 - (m == MUTREF) as u32, ty, kind, name).raise();
                    }
                    e = self.deref(e);
                    if self.tl_on {
                        self.tl.part(trail::El::Deref);
                    }
                }
                self.pat1(e, 0, fl);
                if q < crate::load::X0
                    && (q..self.p)
                        .any(|q| matches!(self.g.tok(q), k::DOT2 | k::DOT2EQ) && self.g.tok(q + 1) != half::DOT)
                    && !matches!(self.g.tok(q).kind(), k::LP | k::LB | k::NTO | k::MACID)
                    && self.g.tok(self.p - 1).kind() != k::RP
                    && self.g.tok(self.p - 1).kind() != k::RC
                    && self.g.tok(q + 1) != k::AT
                {
                    fail(q, "the range pattern here has ambiguous interpretation");
                }
            }
            k::LB => self.slice_pat(e, mode, fl),
            // What recover.rs puts in the place of a wrong one.
            k::LC if self.telling => self.p += t.payload() + 1,
            k::LP => {
                let end = self.p + t.payload();
                let q = self.p + 1;
                // `(m!())` is no tuple
                let mut tup =
                    q == end || matches!(self.g.tok(q).kind(), k::DOT2 | k::NTO) && self.rest_at(q, false) != 0;
                tup = tup || self.has_comma(q, end);
                self.p += 1;
                if !tup {
                    self.pattern(e, mode, fl);
                } else {
                    let (e, mode) = self.strip(e, mode);
                    if self.p == end {
                        self.must(t::UNIT, e.ty());
                        self.p += 1;
                        return;
                    }
                    let e = if e.ty().is_local() && matches!(self.lk(e.ty()), Lt::Var) {
                        self.tuple_shape(e.ty(), end);
                        e.typed(self.sh(e.ty()))
                    } else {
                        e
                    };
                    let Lt::Tuple(s0) = self.lk(e.ty()) else {
                        self.uncover_for(e.ty(), e.ty());
                        self.no_tuple(q - 1, end, e.ty(), None)
                    };
                    let (p, o) = self.place(e);
                    let (mut i, mut rest) = (0, false);
                    let nd = self.pnote(pn::REC, e.ty(), s0.len() as i128, 0);
                    while self.p < end {
                        let r = self.rest_at(self.p, false);
                        if r != 0 {
                            i = self.skip_rest(r, i, s0.len(), end, &mut rest);
                            if i == NONE {
                                self.no_tuple(q - 1, end, e.ty(), Some(s0.len()));
                            }
                            continue;
                        }
                        if i >= s0.len() {
                            self.no_tuple(q - 1, end, e.ty(), Some(s0.len()));
                        }
                        let et = self.telem(s0, i);
                        if self.t() == kw(s::UNDERSCORE) && self.peek(1).kind() != k::OR {
                            self.p += 1;
                        } else {
                            let x = self.sub(p, o, e.ty(), i, et);
                            self.part_of(i);
                            let pp = self.tl.pp;
                            if self.tl_on {
                                self.tl.part(trail::El::Field(trail::PART | i));
                            }
                            self.pattern(x, mode, fl);
                            self.tl.pp = pp;
                        }
                        i += 1;
                        if !self.eat(k::COMMA) && self.p != end {
                            self.err("expected `,` or `)`");
                        }
                    }
                    self.noted(nd);
                    if i != s0.len() {
                        self.no_tuple(q - 1, end, e.ty(), Some(s0.len()));
                    }
                }
                if self.p != end {
                    self.err("expected `)`");
                }
                self.p += 1;
            }
            k::IDENT | k::KW | k::LT | k::SHL | k::NTO | k::PATH
                if match t.kind() {
                    k::PATH => !self.at_mac_path(),
                    k::KW => matches!(t.payload(), s::SELFTY | s::SELF | s::CRATE | s::SUPER | s::NPRE..),
                    k::NTO => self.nt_kind() == fr::PATH,
                    _ => true,
                } =>
            {
                let start = self.p;
                self.tl.path = start;
                let (td, mut vd) = match self.path() {
                    P::Def(a, b) => (a, b),
                    P::MinMax(..) => (Def::NONE, Def::NONE),
                    P::Mac => return self.mac_pat(e, mode, fl),
                    P::Par(..) => fail(start, "const parameters cannot be referenced in patterns"),
                    _ => self.not_pat(start),
                };
                let nx = self.t().kind();
                if vd.is_none() && td.is_none() || matches!(nx, k::DOT2 | k::DOT2EQ) {
                    let (e, _) = self.strip(e, mode);
                    self.p = start;
                    return self.range_or_lit(e, fl);
                }
                if dk(vd) == d::CONST && nx == k::LC && td.is_some() {
                    vd = Def::NONE;
                }
                if dk(vd) == d::CONST && matches!(nx, k::LP | k::LC) {
                    fail(start, "expected struct, or tuple struct or variant, found a constant");
                }
                if dk(vd) == d::CONST {
                    return self.const_pat(e, ConstId::of(vd), fl);
                }
                let (e, mode) = self.strip(e, mode);
                let vd = if nx == k::LC { braced(td, vd) } else { vd };
                let td = self.unalias(td);
                let x = if nx == k::LC && dk(vd) != d::VARIANT {
                    match (dk(td) == d::TYPE && di(td) >= t::NPRIM as usize).then(|| self.g.tys[td.ty()]) {
                        Some(Tk::Struct(a)) => a.def(),
                        _ => fail(start, "expected struct pattern"),
                    }
                } else {
                    vd
                };
                if !matches!(dk(x), d::VARIANT | d::CTOR) {
                    self.not_pat(start);
                }
                let own = self.pty;
                let (ty, fields, n, kind) = self.ctor(x, own);
                self.must(e.ty(), ty);
                if self.tl_on {
                    self.tl_ctor(self.tl.sc.node, self.p);
                }
                let ty = self.sh(e.ty());
                let scalar = self.is_cenum(ty);
                let (mut pl, mut pm) = ((0, 0), NOREF);
                if !scalar {
                    (pl, pm) = self.base(e);
                }
                let nd = if dk(x) == d::VARIANT {
                    self.pnote(pn::VAR, ty, di(x) as i128, 0)
                } else {
                    self.pnote(pn::REC, ty, n as i128, 0)
                };
                if self.incl && dk(x) == d::VARIANT && !scalar {
                    self.open_read(di(x), pl, ty);
                }
                if dk(x) == d::VARIANT && self.g.adts[self.g.variants[di(x)].adt].nvariants > 1 {
                    if self.tl_on {
                        self.tl_look();
                    }
                    let c = self.imm(self.g.disc(di(x)));
                    if scalar {
                        let e = if self.incl { self.leaf(e) } else { e };
                        let e = self.pre0::<false>(e);
                        let a = self.s(e);
                        if self.incl {
                            self.peek_at(Some(a));
                        }
                        self.test(op::EQ, ty, a, c, fl);
                    } else {
                        if self.incl {
                            self.note_all(pl.0, pl.1, ty);
                        }
                        let c = self.has(ty, pl.0, pl.1, di(x) as u32);
                        if fl != 0 {
                            self.br(false, c, fl);
                        }
                        if self.dr {
                            self.is_variant(pl.0, pl.1, ty, di(x) as u32, fl);
                        }
                    }
                }
                if nx == k::LC {
                    self.open_rest(x, self.p + self.t().payload());
                } else {
                    self.open_ctor(x);
                }
                if nx != k::LP && nx != k::LC {
                    if kind != Form::Unit {
                        self.bare_pattern(start, self.p, x);
                    }
                    return;
                }
                let end = self.p + self.t().payload();
                self.p += 1;
                let uni = kind == Form::Named
                    && dk(x) != d::VARIANT
                    && self.g.adts[AdtId::of(x)].repr & crate::attr::UNION != 0;
                if nx == k::LP && kind != Form::Tuple
                    || nx == k::LC
                        && kind == Form::Tuple
                        && !matches!(self.t().kind(), k::INT | k::RC)
                        && self.t() != k::DOT2
                {
                    self.wrong_kind_of_pattern(self.p - 1, x);
                }
                let (mut cnt, mut seen, mut rest) = (0, 0u128, false);
                while self.p < end {
                    if self.t() == k::HASH {
                        let q = crate::collect::attrs(self.g, self.p).0;
                        if self.g.tok(q) == k::DOT2 {
                            fail(q, "expected identifier, found `..`");
                        }
                        self.elem();
                        continue;
                    }
                    let r = if nx == k::LC && self.t() != k::DOT2 {
                        0
                    } else {
                        self.rest_at(self.p, false)
                    };
                    if r != 0 {
                        if nx == k::LP {
                            cnt = self.skip_rest(r, cnt, n, end, &mut rest);
                            if cnt == NONE {
                                self.miscounted_pattern(fields, n, end);
                            }
                            continue;
                        }
                        if uni {
                            self.err("`..` cannot be used in union patterns");
                        }
                        self.p += r;
                        cnt = n;
                        break;
                    }
                    if nx == k::LP {
                        if cnt >= n {
                            self.miscounted_pattern(fields, n, end);
                        }
                        self.see_field(&self.g.fields[(fields + cnt) as usize], self.field_tok());
                        if self.t() == kw(s::UNDERSCORE) && self.peek(1).kind() != k::OR {
                            self.p += 1;
                        } else {
                            let (fty, p, o) = self.fplace(ty, pl.0, pl.1, fields + cnt);
                            self.part_of(cnt);
                            let v = self.part_v(ty, fty, p, o, pm);
                            let pp = self.tl.pp;
                            if self.tl_on {
                                self.tl.part(trail::El::Field(fields + cnt));
                            }
                            self.pattern(E::new(fty, v), mode, fl);
                            self.tl.pp = pp;
                        }
                    } else {
                        let short = self.peek(1) != k::COLON;
                        if !short && self.lnt.is_some() {
                            self.advise_field();
                        }
                        let q = self.p;
                        if short {
                            while matches!(self.t(), x if x == kw(s::REF) || x == kw(s::MUT)) {
                                self.p += 1;
                            }
                        }
                        let nt = self.t();
                        let i = if nt.kind() == k::INT {
                            nt.payload().min(n)
                        } else {
                            self.g
                                .fields
                                .slice(fields as usize, n as usize)
                                .iter()
                                .position(|f| f.name == nt.payload() && nt.kind() == k::IDENT)
                                .map_or(n, |x| x as u32)
                        };
                        if i >= n {
                            self.no_such_field(fields, n);
                        }
                        if i < 128 && seen >> i & 1 != 0 {
                            self.err(format!(
                                "field `{}` bound multiple times in the pattern",
                                self.g.tok_text(self.t())
                            ));
                        }
                        seen |= 1u128.checked_shl(i).unwrap_or(0);
                        self.see_named(&self.g.fields[(fields + i) as usize], self.p);
                        if uni
                            && !self.uns
                            && (short
                                || !(self.p + 2..end).all(|q| {
                                    matches!(self.g.tok(q).kind(), k::OR | k::COMMA)
                                        || self.g.tok(q) == kw(s::UNDERSCORE)
                                }))
                        {
                            self.risky(UREAD, self.p);
                        }
                        let (fty, p, o) = self.fplace(ty, pl.0, pl.1, fields + i);
                        let fe = E::new(fty, self.part_v(ty, fty, p, o, pm));
                        let pp = self.tl.pp;
                        if self.tl_on {
                            self.tl.part(trail::El::Field(fields + i));
                        }
                        if short && (q != self.p || self.binds(nt.payload())) {
                            if q != self.p {
                                self.no_shadow(self.p, nt.payload());
                            }
                            let m = if self.g.tok(q) == kw(s::REF) {
                                if self.g.tok(q + 1) == kw(s::MUT) {
                                    MUTREF
                                } else {
                                    REF
                                }
                            } else if q != self.p {
                                0
                            } else {
                                mode
                            };
                            if q == self.p && mode == 0 {
                                self.bound_alone(q, nt.payload(), fe.ty());
                            }
                            let n = self.bsym(self.p, nt.payload());
                            self.p += 1;
                            self.bindname(n, fe, m);
                        } else {
                            if !short {
                                self.p += 2;
                            }
                            self.part_of(i);
                            self.pattern(fe, mode, fl);
                        }
                        self.tl.pp = pp; // `K { a }` where `a` may be a constant
                    }
                    cnt += 1;
                    if !self.eat(k::COMMA) && self.p != end {
                        self.err("expected `,`");
                    }
                }
                if uni && cnt != 1 {
                    self.err("union patterns should have exactly one field");
                }
                if cnt != n && !uni {
                    self.unnamed_fields(start, fields, n, &|i| i >= 128 || seen >> i & 1 != 0);
                }
                if self.p != end {
                    self.err("unexpected token in pattern");
                }
                self.noted(nd);
                self.p += 1;
            }
            k::NTO if matches!(self.nt_kind(), fr::LITERAL | fr::EXPR | fr::EXPR21) => {
                let q = self.p + 1;
                if matches!(self.g.tok(q + t.payload()), k::DOT2 | k::DOT2EQ)
                    && !matches!(self.g.tok(q).kind(), k::LP | k::LB)
                {
                    let (e, _) = self.strip(e, mode);
                    return self.range_or_lit(e, fl);
                }
                if self.nt_kind() != fr::LITERAL && self.g.tok(self.call_at(q)).kind() == k::MACID {
                    self.mac_literal(q);
                    return self.inside(|s| s.mac_pat(e, mode, fl));
                }
                if matches!(self.g.tok(q).kind(), k::IDENT | k::LP | k::LB) && self.nt_kind() != fr::LITERAL {
                    fail(q, "arbitrary expressions aren't allowed in patterns");
                }
                if matches!(self.g.tok(q).kind(), k::STR | k::BSTR) {
                    return self.str_pat(e, q, fl);
                }
                let (e, _) = self.strip(e, mode);
                self.range_or_lit(e, fl);
            }
            k::STR | k::BSTR => self.str_pat(e, self.p, fl),
            k::MACID | k::NTO | k::PATH => self.mac_pat(e, mode, fl),
            k::BANG => self.err("`!` patterns are experimental"),
            _ => {
                if t.kind() == k::KW {
                    self.keyword(t);
                }
                let (e, _) = self.strip(e, mode);
                self.range_or_lit(e, fl);
            }
        }
    }
    /// Fails if `t` is a keyword that no pattern begins with.
    fn keyword(&self, t: u32) {
        if matches!(t.payload(), s::TRUE | s::FALSE) || t == kw(s::CONST) && self.peek(1).kind() == k::LC {
            return;
        }
        if t == kw(s::CONST) && self.peek(1).kind() == k::IDENT && self.peek(2) == k::COLON {
            self.err("function arg const generics are experimental");
        }
        let name = self.g.name(t.payload());
        let reserved = matches!(
            name,
            "abstract"
                | "become"
                | "do"
                | "final"
                | "macro"
                | "override"
                | "priv"
                | "try"
                | "typeof"
                | "unsized"
                | "virtual"
                | "yield"
        );
        self.err(format!("expected identifier, found {}keyword `{name}`", if reserved { "reserved " } else { "" }));
    }
    /// Fails: a literal, range or path at the cursor for a value of type `ty`, which is no number.
    #[cold]
    fn no_number(&mut self, ty: Ty) -> ! {
        let name = matches!(self.t().kind(), k::IDENT | k::PATH | k::LT)
            || self.t().kind() == k::KW && !matches!(self.t().payload(), s::TRUE | s::FALSE);
        if name {
            self.not_found(self.p, "unit struct, unit variant or constant");
        }
        let ty = self.tn(ty);
        self.mismatched(format!("expected `{ty}`, found a literal or a range"))
    }
    /// The value of a scrutinee, in a register that all tests can use.
    fn held(&mut self, e: E) -> Ref {
        let e = if self.incl { self.leaf(e) } else { e };
        let e = self.pre0::<false>(e);
        let e = self.rv(e);
        if !matches!(e.v(), S(_)) && !self.dead && !self.is_var(e.ty()) && e.ty() != t::NEVER {
            self.no_number(e.ty());
        }
        let v = self.s(e);
        if rk(v) == TMP {
            let l = self.newlocal(e.ty(), 0);
            self.set(l, v);
            mk(LOC, l)
        } else {
            v
        }
    }
    /// A literal or path to a constant: its value. The end of a range, or a pattern of its own.
    fn patval(&mut self, ty: Ty) -> i128 {
        if self.t().kind() == k::NTO {
            return self.inside(|s| s.patval(ty));
        }
        if self.p >= crate::X0 && self.at_mac_path() {
            return self.within("pattern", |s| s.patval(ty));
        }
        self.patlit(ty)
    }
    /// A literal but a string, or a range.
    pub(super) fn range_or_lit(&mut self, e: E, fl: u32) {
        if self.tl_on {
            self.tl_look();
        }
        let start = self.p;
        let from = !matches!(self.t(), k::DOT2 | k::DOT2EQ);
        if self.is_var(e.ty()) {
            let q = self.p;
            if !from {
                self.p += 1;
            }
            self.patval(e.ty());
            self.p = q;
        }
        let v = if self.wide(e.ty()) {
            self.pre0::<false>(e)
        } else {
            E::new(e.ty(), S(self.held(e)))
        };
        let lo = from.then(|| self.patval(e.ty()));
        let mut t = self.t();
        let ty = self.sh(e.ty());
        // `a...b`
        if t == k::DOT2 && self.peek(1) == half::DOT {
            if lo.is_none() {
                self.err("range-to patterns with `...` are not allowed");
            }
            if self.g.edition_of(self.p) >= "2021" {
                self.err("`...` range patterns are not allowed");
            }
            t = k::DOT2EQ;
            self.p += 1;
        }
        if !matches!(t, k::DOT2 | k::DOT2EQ) {
            let lo = lo.unwrap();
            self.num_node(ty, lo);
            return self.is_num(v, ty, lo, fl);
        }
        self.p += 1;
        let u = self.t();
        let ends = matches!(u.kind(), k::IDENT | k::INT..=k::BSTR | k::MINUS | k::PATH | k::LT | k::SHL | k::NTO)
            && u.kind() != k::KW
            || u.kind() == k::MACID && self.p >= crate::X0
            || u.kind() == k::KW
                && matches!(u.payload(), s::SELFTY | s::SELF | s::CRATE | s::SUPER | s::TRUE | s::FALSE | s::NPRE..);
        if !from && !ends {
            fail(start, "`..` patterns are not allowed here");
        }
        if !ends && t == k::DOT2EQ {
            fail(self.p - 1, "inclusive range with no end");
        }
        let hi = ends.then(|| self.patval(e.ty()));
        if !(is_int(ty) || ty == t::CHAR || is_float(ty) || ty.is_local()) {
            fail(start, "only `char` and numeric types are allowed in range patterns");
        }
        // As numbers in the order of the type; one whose size is still open is read as if signed.
        let (kd, fl_) = (self.kind(ty), self.is_flo(ty));
        let ord = |v: i128| {
            if fl_ {
                v
            } else {
                order(
                    ty,
                    if ty == t::U128 || kd & 4 != 0 || kd == 0 {
                        v
                    } else {
                        v as u64 as i128
                    },
                )
            }
        };
        if fl_ {
            let less = |a: i128, b: i128, o: u8| self.less(ty, a, b, o);
            if let (Some(l), Some(h)) = (lo, hi) {
                if t == k::DOT2 && !less(l, h, op::LT) {
                    self.no_range(ty, start, false);
                }
                if t == k::DOT2EQ && !less(l, h, op::LE) {
                    self.no_range(ty, start, true);
                }
            }
        } else if let Some(h) = hi {
            if t == k::DOT2
                && lo.map_or(
                    (kd != 0 || is_wide(ty))
                        && ord(h)
                            == if is_wide(ty) {
                                i128::MIN
                            } else if kd & 4 != 0 {
                                i64::MIN as i128 >> (64 - (8 << (kd & 3)))
                            } else {
                                0
                            },
                    |l| ord(l) >= ord(h),
                )
            {
                self.no_range(ty, start, false);
            }
            if t == k::DOT2EQ && lo.is_some_and(|l| ord(l) > ord(h)) {
                self.no_range(ty, start, true);
            }
        }
        let nd = self.pnote(if fl_ { pn::STR } else { pn::NUM }, ty, lo.unwrap_or(0), hi.unwrap_or(0));
        self.pn[nd].x = if lo.is_none() { pn::NOLO } else { 0 }
            | if hi.is_none() { pn::NOHI } else { 0 }
            | if t == k::DOT2 && hi.is_some() { pn::EXCL } else { 0 };
        self.noted(nd);
        if let Some(l) = lo {
            self.num_test(op::GE, v, ty, l, fl);
        }
        if let Some(h) = hi {
            self.num_test(if t == k::DOT2 { op::LT } else { op::LE }, v, ty, h, fl);
        }
    }
    fn num_node(&mut self, ty: Ty, v: i128) {
        let k = if self.is_flo(ty) { pn::STR } else { pn::NUM };
        let nd = self.pnote(k, ty, v, v);
        self.noted(nd);
    }
    fn num_test(&mut self, o: u8, v: E, ty: Ty, n: i128, fl: u32) {
        if is_wide(ty) {
            let n = F(self.imm(n as i64), self.imm((n >> 64) as i64));
            let c = self.wcmp(o, v, E::new(ty, n));
            if fl != 0 {
                self.br(false, c, fl);
            }
            return;
        }
        let S(v) = v.v() else { unreachable!() };
        // One of an open type may still become an `f32`.
        let n = if self.is_flo(ty) && self.kind(ty) == 0 {
            let f = f64::from_bits(n as u64);
            let (a, b) = (self.imm(n as i64), self.imm((f as f32).to_bits() as i64));
            self.raw(op::FCONST, Mode::NONE, ty, a, b)
        } else {
            self.imm(n as i64)
        };
        if ty == t::F16 {
            let c = self.half_op(o, v, n);
            if fl != 0 {
                self.br(false, c, fl);
            }
            return;
        }
        self.test(o, ty, v, n, fl);
    }
    /// Is `v` the number `n`?
    fn is_num(&mut self, v: E, ty: Ty, n: i128, fl: u32) {
        if ty == t::BOOL {
            let S(v) = v.v() else { unreachable!() };
            let c = if n == 1 { v } else { self.not(v) };
            if fl != 0 {
                self.br(false, c, fl);
            }
            return;
        }
        self.num_test(op::EQ, v, ty, n, fl);
    }
    /// Tokens of a `..` at `q` that is no range: 1, 3 if a macro put it there, or 0. `set`: in what something is
    /// assigned to.
    #[inline]
    pub(super) fn rest_at(&mut self, q: u32, set: bool) -> u32 {
        match self.g.tok(q).kind() {
            k::MACID => self.mac_rest(q, set),
            k::IDENT | k::KW | k::PATH
                if self.g.tok(q + 1) == k::PATH && self.g.tok(self.call_at(q)).kind() == k::MACID =>
            {
                self.mac_rest(q, set)
            }
            k::DOT2 if matches!(self.g.tok(q + 1).kind(), k::COMMA | k::RP | k::RB | k::RC) => 1,
            k::NTO if self.g.tok(q + 1) == k::DOT2 && self.g.tok(q + 2).kind() == k::NTC => {
                self.rest_kind(q, set);
                3
            }
            _ => 0,
        }
    }
    /// Behind a `..` of `r` tokens: how many of the `n` parts are before the next one that is written. `NONE`
    /// if there are more than `n`.
    #[inline(never)]
    fn skip_rest(&mut self, r: u32, i: u32, n: u32, end: u32, rest: &mut bool) -> u32 {
        if std::mem::replace(rest, true) {
            second_rest(self.p, true);
        }
        self.p += r;
        if !self.eat(k::COMMA) || self.p == end {
            return n.max(i);
        }
        let l = self.parts(end).into_iter().filter(|x| !(self.g.tok(x.0) == k::HASH)).count() as u32;
        if i + l > n {
            if let Some(second) = self.parts(end).into_iter().find(|part| self.rest_at(part.0, false) != 0) {
                second_rest(second.0, true);
            }
            return NONE;
        }
        n - l
    }
    /// `[a, .., b @ ..]` for an array or a slice.
    #[inline(never)]
    fn slice_pat(&mut self, e: E, mode: u32, fl: u32) {
        // What it binds is moved out of the array, not an element.
        self.d.el.0 = NOREF;
        let (e, mode) = self.strip(e, mode);
        let open = self.p;
        let end = open + self.t().payload();
        self.p += 1;
        let l = self.parts(end);
        // `..`, `x @ ..`, maybe out of a macro.
        let bare = |s: &mut Self, (mut a, mut b): (u32, u32)| loop {
            let t = s.g.tok(s.call_at(a)).kind();
            if t == k::NTO && a + 3 == b && s.g.tok(a + 1) == k::DOT2 {
                s.rest_kind(a, false);
            }
            if t == k::NTO && a + s.g.tok(a).payload() + 1 == b {
                (a, b) = (a + 1, b - 1);
            } else if t == k::MACID {
                let x = s.mac_ahead(a);
                if x.2 != b || x.0 == x.1 {
                    return (a, b);
                }
                (a, b) = (x.0, x.1);
            } else {
                return (a, b);
            }
        };
        let mut rest = None;
        for (i, &x) in l.iter().enumerate() {
            let (a, b) = bare(self, x);
            if self.g.tok(b - 1) != k::DOT2 || self.alts(a, b).len() > 2 {
                continue;
            }
            if a + 1 != b && self.g.tok(b - 2) != k::AT {
                fail(a, "`X..` patterns in slices are experimental");
            }
            if rest.is_some() {
                second_rest(a, false);
            }
            rest = Some(i);
        }
        let k = l.len() as u32 - rest.is_some() as u32;
        if self.is_var(e.ty()) {
            if fl != 0 || rest.is_some() {
                fail(open, "type annotations needed");
            }
            let v = self.newvar(false);
            let t = self.newlt(Lt::Array(v, Len::of(k)));
            self.unify(e.ty(), t);
        }
        let ty = self.sh(e.ty());
        let (el, len) = match if mods(ty) == 0 { self.lk(ty) } else { Lt::Var } {
            Lt::Array(el, n) => (el, Some(n)),
            Lt::Slice(el) => (el, None),
            _ => no_list(open, &self.tn(ty)),
        };
        let nd =
            self.pnote(pn::SEQ, ty, rest.map_or(k, |r| r as u32) as i128, rest.map_or(0, |r| k - r as u32) as i128);
        self.pn[nd].x = rest.is_some() as u8;
        let len = len.map(|n| self.known_len(n, k, rest.is_none(), open));
        // Start, offset, and for a slice its length.
        let (p, o, n) = if let Some(n) = len {
            if rest.is_none() && k != n || k > n {
                other_length(open, n, k, rest.is_some());
            }
            let (p, o) = self.place(e);
            (p, o, NOREF)
        } else {
            let F(p, n) = e.v() else {
                self.err("unsupported: this slice as a scrutinee")
            };
            let [p, n] = [p, n].map(|r| {
                if rk(r) == TMP {
                    let l = self.newlocal(t::USIZE, 0);
                    self.set(l, r);
                    mk(LOC, l)
                } else {
                    r
                }
            });
            if rest.is_none() || k != 0 {
                // How long it is.
                if self.tl_on {
                    self.tl_look();
                }
                let k = self.imm(k as i64);
                self.test(if rest.is_some() { op::GE } else { op::EQ }, t::USIZE, n, k, fl);
            }
            (p, 0, n)
        };
        let ne = self.norm(el, false);
        let size = self.conc(ne).then(|| self.g.layout(ne).size as u64);
        // The place of element `i`, counted from the start, or from the end if `back`.
        let at = |s: &mut Self, i: u32, back: bool| -> (Ref, u32) {
            let i = if back {
                match len {
                    Some(n) => n - i,
                    None => {
                        let k = s.imm(i as i64);
                        let j = s.e2(op::WSUB, t::USIZE, n, k);
                        return (s.e2(op::ELEM, ne, p, j), 0);
                    }
                }
            } else {
                i
            };
            match size.map(|z| z * i as u64 + o as u64) {
                Some(x) if x < 1 << 30 => (p, x as u32),
                _ => {
                    let i = s.imm(i as i64);
                    (s.e2(op::ELEM, ne, p, i), o)
                }
            }
        };
        let own = self.dr && len.is_some() && self.nd(el);
        let seen = if self.incl { self.accesses() } else { (0, 0) };
        let pp0 = self.tl.pp;
        for (i, &x) in l.iter().enumerate() {
            let after = rest.is_some_and(|r| r < i);
            if rest == Some(i) {
                let (a, b) = bare(self, x);
                if a + 1 != b {
                    self.p = a;
                    let mut m = mode;
                    if self.eat(kw(s::REF)) {
                        m = if self.eat(kw(s::MUT)) { MUTREF } else { REF };
                    } else if self.eat(kw(s::MUT)) {
                        m = 0;
                    }
                    if self.tl_on {
                        self.tl_rest(len.map(|n| i as u32..i as u32 + n - k), i as u32, k as u32);
                    }
                    let q = self.p;
                    let name = self.ident();
                    let name = self.bsym(q, name);
                    if self.p + 2 != b {
                        self.err("unexpected token in pattern");
                    }
                    let (q, off) = at(self, i as u32, false);
                    match len {
                        Some(n) => {
                            let t = self.array_of(el, n - k);
                            let x = E::new(t, L(q, off));
                            if own && m == 0 && n != k {
                                if self.tl_on {
                                    self.tl_bind(name, t, 0);
                                }
                                self.bind_run(name, x, (p, o), ty, i as u32..i as u32 + n - k);
                                if self.arm {
                                    self.lend(name, x);
                                }
                            } else {
                                self.bindname(name, x, m);
                            }
                        }
                        None => {
                            if m == 0 {
                                fail(
                                    a,
                                    format!(
                                        "the size for values of type `[{}]` cannot be known at compilation time",
                                        self.tn(el)
                                    ),
                                );
                            }
                            let q = self.addr(q, off);
                            let kk = self.imm(k as i64);
                            let c = if k == 0 { n } else { self.e2(op::WSUB, t::USIZE, n, kk) };
                            let t = self.mkslice(el);
                            self.bindname(name, E::new(t, F(q, c)), m);
                        }
                    }
                }
                self.p = x.1;
                self.tl.pp = pp0;
            } else {
                self.p = x.0;
                if self.t() == kw(s::UNDERSCORE) && self.peek(1).kind() != k::OR {
                    self.p += 1;
                } else {
                    let j = if after { l.len() - i } else { i } as u32;
                    let (q, off) = at(self, j, after);
                    if own {
                        let i = if after { len.unwrap() - j } else { j };
                        self.note_field((p, o), ty, i, el, (q, off));
                    }
                    if self.pk {
                        self.in_packed((p, o), ty, (q, off), el);
                    }
                    self.part_of(if after { i - 1 } else { i } as u32);
                    let pp = self.tl.pp;
                    if self.tl_on {
                        let i = if let Some(n) = len {
                            (if after { n - j } else { j }) << 1
                        } else {
                            j << 1 | after as u32
                        };
                        self.tl.part(trail::El::At(i, if len.is_some() { 0 } else { k as u32 }));
                    }
                    self.pattern(E::new(el, L(q, off)), mode, fl);
                    self.tl.pp = pp;
                }
            }
            if self.p != x.1 {
                self.err("unexpected token in pattern");
            }
        }
        // `[_, _]` reads nothing of an array.
        if self.incl && len.is_some() && self.accesses() != seen {
            self.note_whole(seen.0, p, o, ty);
        }
        self.noted(nd);
        self.p = end + 1;
    }
    pub(super) fn array_of(&mut self, el: Ty, n: u32) -> Ty {
        let n = Len::of(n);
        let e = self.norm(el, false);
        if !e.is_local() {
            self.intern(Tk::Array(e, n))
        } else {
            self.newlt(Lt::Array(e, n))
        }
    }
    /// Tests that the `n` bytes at `p`, a slice, are these.
    fn test_bytes(&mut self, p: Ref, b: &[u8], fl: u32) {
        let mut i = 0;
        while i < b.len() {
            let lg = (b.len() - i).min(8).ilog2();
            let mut x = [0; 8];
            x[..1 << lg].copy_from_slice(&b[i..i + (1 << lg)]);
            let ty = t::U8.nth(lg);
            let v = self.load(ty, p, i as u32);
            let k = self.imm(i64::from_le_bytes(x));
            self.test(op::EQ, ty, v, k, fl);
            i += 1 << lg;
        }
    }
    /// A string literal, whose token is at `q`: only for `&str`, `&[u8]` or `&[u8; N]`, not behind more references.
    #[inline(never)]
    fn str_pat(&mut self, e: E, q: u32, fl: u32) {
        if self.tl_on {
            self.tl_look();
        }
        let t = self.g.tok(q);
        let b = str_bytes(self.g.lit(t.payload()), 0);
        self.learn(e.ty());
        let want = if t.kind() == k::STR {
            t::STR
        } else {
            let slice = mods(self.sh(e.ty())) != 0 && {
                let i = self.der(self.sh(e.ty())).1;
                let i = self.sh(i);
                mods(i) == 0 && matches!(self.lk(i), Lt::Slice(_))
            };
            if slice {
                self.intern(Tk::Slice(t::U8))
            } else {
                self.intern(Tk::Array(t::U8, Len::of(b.len() as u32)))
            }
        }
        .with_pointer(REF);
        let ty = self.sh(e.ty());
        self.must(ty, want);
        // It may be a fragment of its own, `$x:literal`. Else a bracket behind it belongs to a pattern around it.
        let is_fragment = self.p != q;
        self.p = q + 1 + is_fragment as u32;
        if matches!(self.t(), k::DOT2 | k::DOT2EQ) {
            fail(q, "only `char` and numeric types are allowed in range patterns");
        }
        let e = if self.incl { self.leaf(e) } else { e };
        self.bytes_pat(e.typed(want), &b, t.kind() == k::STR, fl);
    }
    /// Is what the reference `e` points to, a `str`, `[u8]` or array, `b`?
    fn bytes_pat(&mut self, e: E, b: &[u8], text: bool, fl: u32) {
        if text && (self.kctx || self.cmode) && !self.g.in_lib(self.module) && !self.g.feature("const_cmp") {
            self.err("cannot match on `str` in constant functions: `PartialEq` is not yet stable as a const trait");
        }
        let e = self.deref(e);
        let p = match e.v() {
            F(p, n) => {
                let [p, n] = [p, n].map(|r| {
                    if rk(r) == TMP {
                        let l = self.newlocal(t::USIZE, 0);
                        self.set(l, r);
                        mk(LOC, l)
                    } else {
                        r
                    }
                });
                let k = self.imm(b.len() as i64);
                self.test(op::EQ, t::USIZE, n, k, fl);
                p
            }
            _ => {
                let (p, o) = self.place(e);
                self.addr(p, o)
            }
        };
        self.test_bytes(p, b, fl);
        if text {
            if self.kctx && !self.g.feature("const_cmp") {
                self.gated("a pattern that is a `str` is not allowed");
            }
            let nd = self.pnote(pn::STR, t::STR, hash(b) as i128, b.len() as i128);
            self.noted(nd);
            return;
        }
        let nd = self.pnote(pn::SEQ, e.ty(), b.len() as i128, 0);
        for (i, &x) in b.iter().enumerate() {
            self.part_of(i as u32);
            let nd = self.pnote(pn::NUM, t::U8, x as i128, x as i128);
            self.noted(nd);
        }
        self.noted(nd);
    }
    /// The path that has just been read is constant `c`.
    #[inline(never)]
    fn const_pat(&mut self, e: E, c: ConstId, fl: u32) {
        if self.tl_on {
            self.tl_look();
        }
        let (own, tk) = (self.pty, self.p - 1);
        if self.g.consts[c].kind.is_static() {
            self.cannot_shadow(tk, c.def());
        }
        if self.lnt.is_some() {
            self.constant_as_pattern(tk);
        }
        self.learn(e.ty());
        let (ty, v) = self.const_val(c, own, tk, e.ty());
        self.must(e.ty(), ty);
        let ty = self.norm(ty, true);
        if self.tl_on {
            let (from, args, at) = (self.tl.path, self.tl.of_const, self.tl.pp);
            self.tl_constant(c, from, args, ty, at);
        }
        if self.g.hasj(ty) && !ty.is_local() && matches!(self.g.kind(ty), Tk::Proj(it, _) if self.g.opaque(it)) {
            fail(tk, format!("opaque type `{}` cannot be used in patterns", self.g.tyname(ty)));
        }
        if !self.matchable(ty) {
            self.not_structural(c, ty, tk);
        }
        self.cpat(e.typed(self.sh(e.ty())), ty, v, fl, tk);
    }
    /// Is `ty` that of a fn or a closure, or does it have one as an argument?
    fn holds_fn(&self, ty: Ty) -> bool {
        let ty = self.norm(ty, false);
        if mods(ty) != 0 {
            return false;
        }
        match self.lk_any(ty) {
            Lt::FnDef(..) => true,
            Lt::App(_, first) | Lt::Tuple(first) => (0..first.len()).any(|i| self.holds_fn(self.telem(first, i))),
            _ if ty.is_local() => false,
            _ => match self.g.tys[ty] {
                Tk::FnDef(..) => true,
                Tk::Closure(c, _) => !self.g.clos[c].kind.peek().is_block(),
                _ => false,
            },
        }
    }
    #[cold]
    fn not_structural(&self, c: ConstId, ty: Ty, tk: u32) -> ! {
        let of = crate::typenames::telling(|| self.tn(ty));
        let error = CompileError::new(tk, format!("constant of non-structural type `{of}` in a pattern"));
        self.with_constant(error.label("constant of non-structural type"), c, tk)
            .raise()
    }
    /// The arguments `args` of constant `c`, which is a pattern, are not the same for each call of the fn around.
    #[cold]
    fn depends_on_parameter(&self, c: ConstId, args: Ty, tk: u32) -> ! {
        let g = self.g;
        let error = CompileError::new(tk, "constant pattern cannot depend on generic parameters")
            .with_code(158)
            .label("`const` depends on a generic parameter");
        let mut error = self.with_constant(error, c, tk);
        let mut params = vec![];
        g.params_in(args, &mut params);
        for param in params {
            let name = crate::wording::with_names(g, &g.tyname(Ty::param(param)), tk);
            if let Some(place) = crate::around::declared_param(g, tk, &name) {
                error = error.beside(place.tok, place.extent, "constant depends on this generic parameter");
            }
        }
        error.raise()
    }
    /// `error` is about constant `c`, whose name is at `tk`: marks all of the path, and where the constant is defined.
    fn with_constant(&self, error: CompileError, c: ConstId, tk: u32) -> CompileError {
        let g = self.g;
        let error = match crate::importable::place_without_value(g, c.def()) {
            Some(place) => {
                let head = crate::around::opener(g, place.tok);
                let line = crate::spans::head_of_block(g, head).unwrap_or(place.tok);
                let error = error.beside(line, crate::marks::Extent::Line, "");
                error.beside(place.tok, place.extent, "constant defined here")
            }
            None => error,
        };
        // What is given to a macro is in the text.
        let written = g.srcpos(tk);
        if written >= crate::X0 || g.tok(written) != g.tok(tk) {
            return error;
        }
        let tk = written;
        let tok = crate::spans::path_with_types(g, tk);
        CompileError { tok, ..error }.marking(crate::marks::Extent::UpTo(tk + 1))
    }
    /// Its type and value.
    fn const_val(&mut self, c: ConstId, own: Ty, tk: u32, want: Ty) -> (Ty, Cv) {
        let g = self.g;
        if g.consts[c].np == 0 {
            crate::ceval::need(g, c);
            let c = &g.consts[c];
            return (
                c.ty.peek(),
                if c.scalar.peek() {
                    Cv::Num(c.val.peek() as i128)
                } else {
                    Cv::At(c.obj.peek(), 0)
                },
            );
        }
        let (a, ty) = self.const_args(c, own, tk);
        if self.norm(a, false).is_local() {
            self.must(want, ty);
            self.poll(true);
        }
        let a = self.norm(a, false);
        if a.is_local() && self.holds_fn(ty) {
            self.not_structural(c, ty, tk);
        }
        if a.is_local() {
            fail(tk, "unsupported: a constant of a type that is not known yet in a pattern");
        }
        if !self.conc(a) {
            // From an impl for all types it may still be the same for each.
            let open = g.consts[c].home.as_trait().is_none_or(|tr| {
                let me = g.tuple_of(a)[0];
                !self
                    .env
                    .iter()
                    .any(|b| b.tr == tr && self.trself(b.tr.expect_trait(), b.args) == me)
            });
            if self.holds_fn(ty) {
                self.not_structural(c, ty, tk);
            }
            // rustc evaluates it, and gives up where that needs a parameter, or if its type has one.
            let of_all = Some(a).filter(|_| open).and_then(|a| crate::ceval::for_all(g, c, a));
            let is_typed = ty.is_local() || !g.hasp(ty) || g.in_lib(self.module);
            if let Some(i) = of_all.filter(|_| is_typed) {
                let x = &g.kinsts[i as usize];
                return (
                    ty,
                    if x.scalar {
                        Cv::Num(x.val as i128)
                    } else {
                        Cv::At(x.obj.get(), 0)
                    },
                );
            }
            // Which impl it is from is known if its type is more than a parameter. Of these `for_all` finds not all.
            let has_impl = g.consts[c].home.as_trait().is_some() && !matches!(g.kind(g.tuple_of(a)[0]), Tk::Param(_));
            if open && has_impl && is_typed {
                fail(tk, "unsupported: a constant from an impl for all types in a pattern");
            }
            self.depends_on_parameter(c, a, tk);
        }
        let x = &g.kinsts[crate::ceval::inst(g, c, a) as usize];
        (
            ty,
            if x.scalar {
                Cv::Num(x.val as i128)
            } else {
                Cv::At(x.obj.get(), 0)
            },
        )
    }
    /// Is `==` for `ty` from an impl by hand, although its declaration at `tok` derives one for other arguments?
    #[cold]
    fn other_eq(&self, ty: Ty, tok: u32) -> bool {
        let g = self.g;
        g.select(self.lang_tr(La::EQ), g.intern_tuple(&[ty, ty]), 0)
            .is_some_and(|x| g.timpls[x.im].tok != tok)
    }
    /// Is `e`, of the concrete type `ty`, the value `c`?
    fn cpat(&mut self, e: E, ty: Ty, c: Cv, fl: u32, tk: u32) {
        if crate::par::here() < self.low {
            fail(tk, "constant cannot be used as pattern: it contains itself, or is nested too deeply");
        }
        let g = self.g;
        if ty <= t::NEVER {
            return;
        }
        let obj = |o: u32| g.ob(o as usize);
        let num = |c: Cv, k: u8| match c {
            Cv::Num(v) => v as i64,
            Cv::At(o, off) => {
                let mut x = [0; 8];
                let n = 1 << (k & 3);
                x[..n].copy_from_slice(&obj(o).bytes[off as usize..off as usize + n]);
                wrap(i64::from_le_bytes(x), k)
            }
        };
        if mods(ty) != 0 {
            let (kd, to) = g.deref(ty);
            // Made from a number.
            if kd > MUTREF
                && !g.is_fat(ty)
                && match c {
                    Cv::At(o, off) => obj(o).relocs.iter().all(|r| r.0 != off),
                    _ => true,
                }
            {
                let v = num(c, g.pk);
                self.num_node(t::USIZE, v as i128);
                let r = E::new(t::USIZE, S(self.held(e)));
                return self.is_num(r, t::USIZE, v as i128, fl);
            }
            // `transmute(1usize)`: any address will do for what has no size.
            if kd <= MUTREF
                && !g.is_fat(ty)
                && g.layout(to).size == 0
                && match c {
                    Cv::At(o, off) => obj(o).relocs.iter().all(|r| r.0 != off),
                    _ => true,
                }
            {
                return self.cpat_ref(e, ty, c, (0, 0), fl, tk);
            }
            let Cv::At(o, off) = c else { fail(tk, UNPREDICTABLE) };
            let Some(r) = obj(o).relocs.iter().find(|r| r.0 == off) else {
                fail(tk, "unsupported: this pointer in a pattern")
            };
            if kd > MUTREF {
                fail(tk, UNPREDICTABLE);
            }
            let e = if self.incl { self.leaf(e) } else { e };
            if let Some(of) = obj(r.1).own {
                if g.consts[of].import.is_some() {
                    fail(tk, "constant cannot be used as pattern: it refers to memory of another library");
                }
                if g.consts[of].kind == ConstKind::StaticMut {
                    fail(tk, "constant cannot be used as pattern: it refers to mutable memory");
                }
                crate::ceval::need(g, of);
            }
            // Statics may refer to each other in circles.
            if self.cpin.contains(&(r.1, r.2, to)) {
                fail(tk, "constant cannot be used as pattern: it refers to itself");
            }
            self.cpin.push((r.1, r.2, to));
            self.cpat_ref(e, ty, c, (r.1, r.2), fl, tk);
            self.cpin.pop();
            return;
        }
        let l = g.layout(ty);
        if ty.is_prim() {
            let wide = is_wide(ty);
            let v = if wide {
                let Cv::Num(v) = self.wide_cv(c) else { unreachable!() };
                v
            } else {
                num(c, l.kind) as i128
            };
            if is_float(ty) && !self.less(ty, v, v, op::EQ) {
                fail(tk, "cannot use NaN in patterns");
            }
            self.num_node(ty, v);
            let r = if wide {
                self.pre0::<false>(e)
            } else {
                E::new(ty, S(self.held(e)))
            };
            return self.is_num(r, ty, v, fl);
        }
        let part = |c: Cv, o: u32| if let Cv::At(q, off) = c { Cv::At(q, off + o) } else { c };
        match g.tys[ty] {
            Tk::Tuple(a) => {
                let (p, o) = self.place(e);
                let nd = self.pnote(pn::REC, ty, a.len() as i128, 0);
                for i in 0..a.len() {
                    let t = g.list(a)[i as usize];
                    let x = self.sub(p, o, ty, i, t);
                    self.part_of(i);
                    self.cpat(x, t, part(c, g.field_off(ty, i) as u32), fl, tk);
                }
                self.noted(nd);
            }
            Tk::Array(el, n) => {
                let (p, o) = self.place(e);
                if self.incl && !n.is_zero() {
                    self.note_all(p, o, ty);
                }
                let nd = self.pnote(pn::SEQ, ty, n.or_many() as i128, 0);
                let z = g.layout(el).size;
                for i in 0..if z == 0 { n.or_many().min(1) } else { n.known() } {
                    self.part_of(i);
                    self.cpat(E::new(el, L(p, o + i * z)), el, part(c, i * z), fl, tk);
                }
                self.noted(nd);
            }
            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {
                let ai = self.adt_of(ty).unwrap();
                let a = g.adts[ai];
                // A `==` by hand may do anything.
                if (a.der & 1 == 0 && !g.holds(self.lang_tr(La::STRUCTEQ).into(), ty, 0)
                    || a.der & 1 != 0 && a.np != 0 && !ty.is_local() && self.other_eq(ty, a.tok))
                    && (ai.row() == 0 || !g.is_lang(ai, La::PATTERN))
                {
                    fail(tk, format!("constant of non-structural type `{}` in a pattern", g.tyname(ty)));
                }
                let (mut f0, mut n, mut pl, nd) = (a.fields, a.nfields, (NOREF, 0), self.pn.len());
                if a.is_enum() {
                    let x = if self.is_cenum(ty) {
                        let v = num(c, l.kind);
                        (a.variants..a.variants + a.nvariants).find(|x| g.disc(*x as usize) == v)
                    } else {
                        g.variant_of(ty, |o, k| {
                            let Cv::At(q, off) = c else { return Some(0) };
                            if g.ob(q as usize).relocs.iter().any(|r| r.0 == off + o) {
                                None
                            } else {
                                Some(num(Cv::At(q, off + o), k))
                            }
                        })
                    }
                    .unwrap();
                    self.pnote(pn::VAR, ty, x as i128, 0);
                    pl = self.is_a(e, ty, x, fl);
                    (f0, n) = (g.variants[x as usize].fields, g.variants[x as usize].nfields);
                } else {
                    self.pnote(pn::REC, ty, n as i128, 0);
                    if n != 0 {
                        pl = self.place(e);
                    }
                }
                for i in 0..n {
                    let (ft, p, o) = self.fplace(ty, pl.0, pl.1, f0 + i);
                    self.part_of(i);
                    self.cpat(E::new(ft, L(p, o)), ft, part(c, g.field_off(ty, f0 + i) as u32), fl, tk);
                }
                self.noted(nd);
            }
            _ => fail(tk, UNPREDICTABLE),
        }
    }
    fn wide_cv(&self, c: Cv) -> Cv {
        let Cv::At(o, off) = c else { return c };
        let o = self.g.ob(o as usize);
        let mut x = [0; 16];
        x.copy_from_slice(&o.bytes[off as usize..off as usize + 16]);
        Cv::Num(i128::from_le_bytes(x))
    }
    /// The same behind a reference of type `ty`, which is `c` and points to `r`.
    fn cpat_ref(&mut self, e: E, ty: Ty, c: Cv, r: (u32, u32), fl: u32, tk: u32) {
        let g = self.g;
        let to = g.deref(ty).1;
        if !g.is_fat(ty) {
            let e = self.deref(e);
            return self.cpat(e.typed(to), to, Cv::At(r.0, r.1), fl, tk);
        }
        let Cv::At(o, off) = c else { unreachable!() };
        let obj = |o: u32| g.ob(o as usize);
        let n = {
            let mut x = [0; 8];
            let k = g.pw as usize;
            x[..k].copy_from_slice(&obj(o).bytes[off as usize + k..off as usize + 2 * k]);
            u64::from_le_bytes(x) as u32
        };
        if to == t::STR {
            return self.bytes_pat(e, &obj(r.0).bytes[r.1 as usize..(r.1 + n) as usize], true, fl);
        }
        let Some(Tk::Slice(el)) = g.itself(to) else {
            fail(tk, format!("cannot use unsized non-slice type `{}` in constant patterns", g.tyname(to)))
        };
        let F(p, len) = self.deref(e).v() else { unreachable!() };
        let p = if rk(p) == TMP {
            let l = self.newlocal(t::USIZE, 0);
            self.set(l, p);
            mk(LOC, l)
        } else {
            p
        };
        let k = self.imm(n as i64);
        self.test(op::EQ, t::USIZE, len, k, fl);
        let nd = self.pnote(pn::SEQ, to, n as i128, 0);
        let z = g.layout(el).size;
        for i in 0..n {
            self.part_of(i);
            self.cpat(E::new(el, L(p, i * z)), el, Cv::At(r.0, r.1 + i * z), fl, tk);
        }
        return self.noted(nd);
    }
    /// Can constants of the type stand for patterns, as far as one can tell from it?
    fn matchable(&self, ty: Ty) -> bool {
        let g = self.g;
        if mods(ty) != 0 {
            let (k, to) = g.deref(ty);
            return k > MUTREF || self.matchable(to);
        }
        if ty.is_prim() {
            return true;
        }
        match g.tys[ty] {
            Tk::Array(e, _) | Tk::Slice(e) => self.matchable(e),
            Tk::Tuple(a) => g.list(a).iter().all(|t| self.matchable(*t)),
            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => self
                .lang_trait(La::EQ)
                .is_some_and(|eq| g.holds(eq.into(), self.intern_tuple(&[ty, ty]), 0)),
            _ => true,
        }
    }
    /// In a closure: that it is this variant is read also if there is no other yet, see `#[non_exhaustive]`.
    #[cold]
    fn open_read(&mut self, x: usize, pl: (Ref, u32), ty: Ty) {
        let a = &self.g.adts[self.g.variants[x].adt];
        if a.nvariants == 1 && a.der & crate::attr::OPEN != 0 {
            self.note_all(pl.0, pl.1, ty);
        }
    }
    /// Tests that `e`, an enum of type `ty`, is of variant `x`; returns its place, unless it is held in a register.
    fn is_a(&mut self, e: E, ty: Ty, x: u32, fl: u32) -> (Ref, u32) {
        let scalar = self.is_cenum(ty);
        let pl = if scalar { (NOREF, 0) } else { self.place(e) };
        let v = &self.g.variants[x as usize];
        if self.g.adts[v.adt].nvariants > 1 {
            let c = self.imm(self.g.disc(x as usize));
            if scalar {
                let e = if self.incl { self.leaf(e) } else { e };
                let e = self.pre0::<false>(e);
                let a = self.s(e);
                if self.incl {
                    self.peek_at(Some(a));
                }
                self.test(op::EQ, ty, a, c, fl);
            } else {
                if self.incl {
                    self.note_all(pl.0, pl.1, ty);
                }
                let c = self.has(ty, pl.0, pl.1, x);
                if fl != 0 {
                    self.br(false, c, fl);
                }
                if self.dr {
                    self.is_variant(pl.0, pl.1, ty, x, fl);
                }
            }
        }
        pl
    }
    // ---- what the pattern is made of
    /// Notes the node of a pattern; its parts follow it, then `noted`. What matches everything has none.
    #[inline]
    pub(super) fn pnote(&mut self, k: u8, ty: Ty, a: i128, b: i128) -> usize {
        if let Some(l) = &mut self.room.lnt {
            l.node(self.room.pn.len(), self.room.p);
        }
        self.room.pn.push(Pn { k, x: 0, len: 1, fi: self.room.pfi, ty, a, b });
        self.pn.len() - 1
    }
    #[inline]
    fn noted(&mut self, i: usize) {
        self.pn[i].len = (self.pn.len() - i) as u32;
    }
    /// The next pattern is for part `i`.
    #[inline]
    fn part_of(&mut self, i: u32) {
        self.pfi = i;
    }
    fn at_pat(&mut self, n: u32, e: E, m: u32, mode: u32, fl: u32) {
        let n0 = self.tl.l.len();
        self.bindname(n, e, m);
        if self.eat(k::AT) {
            // What is bound in it comes first.
            let own = if self.tl_on { self.tl.l.split_off(n0) } else { vec![] };
            self.pat1(e, mode, fl);
            if let Some(i) = own.iter().rposition(|e| e.k == trail::K::Bind) {
                self.room.tl.at_pats.push((n0 as u32, (self.room.tl.l.len() + i) as u32));
            }
            self.tl.l.extend(own);
        }
    }
}
