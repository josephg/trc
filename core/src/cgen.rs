//! Const generics: `const N: T` in parameter lists, constants as generic arguments, lengths of arrays that depend on
//! them. A constant argument is the type `Tk::Val`, so that it is inferred, substituted and compared as types are; a
//! parameter is `Tk::Param` as others are. Only an array type looks into them: see `Len`.
use super::*;
use crate::ceval::{Around, TypeParam};

/// In place of the type of a const parameter: not known here.
const ANYT: Ty = t::NEVER;
/// In place of the type of a const parameter, in `Fx::psc` and `cpars`: this one stands for a type.
pub(super) const NO_CONST: Ty = t::UNIT;
/// The same where it is only known whether it is one.
pub(super) fn said_const(is_const: bool) -> Ty {
    if is_const {
        ANYT
    } else {
        NO_CONST
    }
}

/// The generic parameters of an item: the `<` before them, with `GC`, and the module in which they are read.
struct ParamList {
    gt: u32,
    module: u32,
}

/// `error` is about generic argument `index`: with a note about the parameter in the list at `gt` that it is for.
#[cold]
fn asked_by_param(g: &G, gt: u32, index: usize, mut error: CompileError) -> CompileError {
    if let Some(more) = &mut error.more {
        // Nothing beside it says why it should be of that type: the `<` before it compares nothing.
        more.wanted = None;
    }
    let list = gt & !GC;
    if list == 0 || !g.own(list) {
        return error;
    }
    let params = crate::spans::list(g, list + 1, g.skip_angles(list) - 1);
    let mut params = params.iter().filter(|q| g.tok(**q).kind() != k::LIFE);
    let Some(param) = params.nth(index) else {
        return error;
    };
    let place = Labelled { tok: *param, extent: crate::marks::Extent::Parameter, label: String::new() };
    let text = "expected because of the type of the const parameter".into();
    error.remark(Remark { level: "note", text, places: vec![place], ..Remark::default() })
}

impl Fx<'_> {
    /// A length as it is now: a number if that is known.
    #[inline]
    pub(super) fn ln(&self, n: Len) -> Len {
        let Some(t) = n.ty() else { return n };
        let t = self.sh(t);
        if t.is_local() {
            Len::of_ty(t)
        } else {
            self.g.len_of(t)
        }
    }
    /// The length `n` of an array that a pattern takes apart, which has `k` elements, or as many with `exact`.
    pub(super) fn known_len(&mut self, n: Len, k: u32, exact: bool, tk: u32) -> u32 {
        let t = match n.get() {
            Length::Number(n) => return n,
            Length::Type(t) => t,
        };
        if exact && Self::ln_open(self.ln(n)) {
            let v = self.g.val(t::USIZE, k as i64);
            self.unify(t, v);
        }
        match self.ln(n).get() {
            Length::Number(n) => n,
            Length::Type(t) => fail(
                tk,
                if t.is_local() {
                    "type annotations needed"
                } else if matches!(self.g.itself(t), Some(Tk::Val(..))) {
                    "unsupported: a pattern for an array of 2^31 or more elements"
                } else {
                    "cannot pattern-match on an array without a fixed length"
                },
            ),
        }
    }
    #[inline]
    pub(super) fn ln_open(n: Len) -> bool {
        n.ty().is_some_and(|t| t.is_local())
    }
    pub(super) fn mkarr(&mut self, e: Ty, n: Len) -> Ty {
        let (e, n) = (self.norm(e, false), self.ln(n));
        if !e.is_local() && !Self::ln_open(n) {
            self.intern(Tk::Array(e, n))
        } else {
            self.newlt(Lt::Array(e, n))
        }
    }
    #[inline]
    pub(super) fn same_len(&mut self, n: Len, m: Len) -> bool {
        n == m
            || !Len::are_numbers(n, m) && {
                let (a, b) = (self.g.len_ty(n), self.g.len_ty(m));
                self.unify(a, b)
            }
    }
    /// The value of a length.
    #[inline]
    pub(super) fn len_val(&mut self, n: Len) -> Ref {
        match self.ln(n).get() {
            Length::Number(n) => self.imm(n as i64),
            Length::Type(t) => self.raw(op::ACONST, 0, t::USIZE, crate::ceval::CPAR.bits(), t.bits()),
        }
    }
    /// What const parameter `sym` stands for, and its type.
    #[inline]
    pub(super) fn cpar(&self, sym: u32) -> Option<(Ty, Ty)> {
        if self.psc.is_empty() {
            None
        } else {
            self.psc
                .iter()
                .rev()
                .find(|x| x.0 == sym)
                .filter(|x| x.2 != NO_CONST)
                .map(|x| (x.1, x.2))
        }
    }
    /// The same for `N`, `{ N }` or the like at `q`, and what follows it.
    fn bare(&mut self, q: u32) -> Option<(Ty, Ty, u32)> {
        if self.psc.is_empty() {
            return None;
        }
        let t = self.g.tok(q);
        match t.kind() {
            // `{ { N } }` is an operation with one.
            k::LC if self.g.tok(q + 1).kind() == k::LC => None,
            k::NTO => self.bare(q + 1).filter(|r| r.2 == q + t.payload()).map(|r| (r.0, r.1, r.2 + 1)),
            k::LC => {
                let end = q + t.payload();
                let q = self.nothing(q + 1, end);
                self.bare(q)
                    .filter(|r| self.nothing(r.2, end) == end)
                    .map(|r| (r.0, r.1, end + 1))
            }
            k::IDENT => self.cpar(t.payload()).map(|(a, b)| (a, b, q + 1)),
            // A macro may give the parameter.
            k::MACID => {
                let (s, e, after) = self.expand_early(q);
                if s == e || self.g.tok(s).kind() == k::LC && self.g.tok(q - 1).kind() == k::LC {
                    return None;
                }
                self.bare(s).filter(|r| r.2 == e).map(|r| (r.0, r.1, after))
            }
            _ => None,
        }
    }
    /// What the call at `q` makes; who reads it as an expression takes that.
    fn expand_early(&mut self, q: u32) -> (u32, u32, u32) {
        if let Some(x) = self.early.iter().find(|x| x.0 == q) {
            return x.1;
        }
        let p = std::mem::replace(&mut self.p, q);
        let r = self.expand();
        self.p = p;
        self.early.push((q, r));
        r
    }
    /// The position behind the calls at `q..end` that make nothing.
    fn nothing(&mut self, mut q: u32, end: u32) -> u32 {
        while q < end && self.g.tok(q).kind() == k::MACID {
            let (s, e, after) = self.expand_early(q);
            if self.nothing(s, e) != e {
                break;
            }
            q = after;
        }
        q
    }
    /// The type of the const parameter whose name is at `q`.
    #[cold]
    #[inline(never)]
    pub(super) fn cpar_ty(&mut self, q: u32) -> Ty {
        if self.cparq.contains(&q) {
            self.cparq.clear();
            fail(q, format!("cycle detected when computing the type of `{}`", self.g.name(self.g.tok(q).payload())));
        }
        self.cparq.push(q);
        let p = std::mem::replace(&mut self.p, q + 1);
        self.want(k::COLON, "`:`");
        let at = self.p;
        // Without the feature it must be a name, not what a path through a type leads to.
        let path = matches!(self.t(), k::LT | k::SHL)
            && !self.g.in_core(self.module)
            && self.g.own(at)
            && !self.g.feat(crate::mac::ADTC);
        let ty = self.ty();
        if !self.deferred && (path || !(t::BOOL..t::STR).contains(&ty) && !self.adt_const(ty)) {
            // Which parameters of the item it names.
            let mut named = (at..self.p).filter(|q| self.psc.iter().any(|x| tok(k::IDENT, x.0) == self.g.tok(*q)));
            if let Some(q) = named.next() {
                let e =
                    CompileError::new(q, "the type of const parameters must not depend on other generic parameters");
                if q == at || self.g.feat(crate::mac::ADTC) {
                    e.raise();
                }
                self.g.fault(e);
            }
            fail(at, {
                let n = self.tn(ty);
                if self.g.feat(crate::mac::ADTC) && self.conc(ty) && self.adt_of(ty).is_some() {
                    format!("`{n}` can't be used as a const parameter type")
                } else if self.g.tok(at) == kw(s::FN) || n.starts_with("fn(") {
                    "using function pointers as const generic parameters is forbidden".into()
                } else if self.g.tok(at) == k::STAR {
                    "using raw pointers as const generic parameters is forbidden".into()
                } else {
                    format!("`{n}` is forbidden as the type of a const generic parameter")
                }
            });
        }
        self.cparq.pop();
        self.p = p;
        ty
    }
    /// May a constant argument be of this type, which is no number? One of an enum without fields is the number of the
    /// variant, others are `Tk::Val(type, tuple, 0)`, where the tuple has a constant for each field, after the variant
    /// of an enum. See `ceval::tree`. (That it derives `ConstParamTy` is not checked, but it must derive `PartialEq`.)
    #[cold]
    fn adt_const(&self, ty: Ty) -> bool {
        let g = self.g;
        let lib = g.in_core(self.module) || !g.own(self.p);
        !ty.is_local()
            && (lib || g.feat(crate::mac::ADTC))
            && (mods(ty) == 0 && g.is_cenum(ty)
                || self.conc(ty) && self.in_tree(ty, lib || g.feat(crate::mac::UCP), &mut vec![]))
    }
    /// The same where a parameter of this type is given.
    fn as_tree(&self, ty: Ty) -> bool {
        mods(ty) == 0 && self.is_cenum(ty) || self.conc(ty) && self.in_tree(ty, true, &mut vec![])
    }
    /// `seen`: the structs and enums around, one may refer to itself.
    fn in_tree(&self, ty: Ty, refs: bool, seen: &mut Vec<Ty>) -> bool {
        let g = self.g;
        if mods(ty) != 0 {
            let (k, to) = g.deref(ty);
            return k == REF
                && refs
                && (to == t::STR
                    || self.in_tree(
                        match g.kind(to) {
                            Tk::Slice(e) if mods(to) == 0 => e,
                            _ => to,
                        },
                        refs,
                        seen,
                    ));
        }
        if ty == t::UNIT || (t::BOOL..t::STR).contains(&ty) {
            return true;
        }
        match g.tys[ty] {
            Tk::Array(e, _) => self.in_tree(e, refs, seen),
            Tk::Tuple(..) => g.all_fields(ty).iter().all(|f| self.in_tree(f.2, refs, seen)),
            _ if seen.contains(&ty) => true,
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => {
                !g.is_union(ty)
                    && g.adts[a].drop.is_none()
                    && g.adts[a].der & 1 << DERIVES.iter().position(|d| d.1 == La::EQ).unwrap() != 0
                    && {
                        seen.push(ty);
                        g.all_fields(ty)
                    }
                    .iter()
                    .all(|f| self.in_tree(f.2, refs, seen))
            }
            _ => false,
        }
    }
    /// Is a constant of this type a number?
    pub(super) fn plain(&self, ty: Ty) -> bool {
        mods(ty) == 0 && self.cls(ty) == Cls::Scalar || is_wide(ty)
    }
    /// A body that makes constant argument `v`, of type `ty`, in local 0.
    pub fn whole_tree(&mut self, ty: Ty, v: Ty) {
        self.reset();
        (self.cmode, self.inbody) = (true, true);
        self.newlocal(ty, MEM);
        self.plant(v, 0);
    }
    /// Writes constant argument `v` into local 0, at `off`.
    fn plant(&mut self, v: Ty, off: u32) {
        let g = self.g;
        let Some(Tk::Val(ty, lo, _)) = g.itself(v) else {
            unreachable!()
        };
        let d = Dst { p: mk(ADDR, 0), off };
        if is_wide(ty) {
            let v = crate::ceval::wide_of(g, v);
            let e = self.wlit(ty, v);
            return self.put(d, e);
        }
        if self.plain(ty) {
            let c = self.imm(g.num(v));
            return self.put(d, E::new(ty, S(c)));
        }
        let l = g.tuple_of(Ty::of_bits(lo));
        if mods(ty) != 0 {
            let to = g.deref(ty).1;
            let el = if to == t::STR {
                t::U8
            } else if let (0, Tk::Slice(e)) = (mods(to), g.kind(to)) {
                e
            } else {
                let o = crate::ceval::obj(g, crate::ceval::inst(g, crate::ceval::CPAR, l[0]));
                return self.put(d, E::new(ty, S(mk(OBJ, o))));
            };
            let a = g.intern(Tk::Val(g.intern(Tk::Array(el, Len::of(l.len() as u32))), lo, 0));
            let (p, n) =
                (mk(OBJ, crate::ceval::obj(g, crate::ceval::inst(g, crate::ceval::CPAR, a))), self.imm(l.len() as i64));
            return self.put(d, E::new(ty, F(p, n)));
        }
        if let Some(Tk::Array(e, _)) = g.itself(ty) {
            let z = g.layout(e).size;
            for (i, v) in l.iter().enumerate() {
                self.plant(*v, off + i as u32 * z);
            }
            return;
        }
        let (is, l) = if g.adt(ty).is_some_and(|a| a.is_enum()) {
            (g.num(l[0]) as u32, &l[1..])
        } else {
            (NONE, l)
        };
        if is != NONE {
            self.tag(mkdef(d::VARIANT, is), d, ty);
        }
        for ((_, f, _), v) in g.all_fields(ty).into_iter().filter(|f| f.0 == is).zip(l) {
            self.plant(*v, off + g.field_off(ty, f) as u32);
        }
    }
    /// Of each parameter in the list at `gt`, in `module`: its type if it is a constant, else 0.
    pub(super) fn cpars(&mut self, gt: u32, module: u32) -> Vec<Ty> {
        let g = self.g;
        if gt == 0 {
            return vec![];
        }
        // Where the names of the constants are.
        let mut names = vec![];
        g.generics(gt, |_, q| names.push((g.tok(q - 1) == kw(s::CONST)).then_some(q)));
        if gt & GC == 0 {
            return vec![NO_CONST; names.len()];
        }
        let save = (
            std::mem::replace(&mut self.module, module),
            std::mem::take(&mut self.psc),
            std::mem::replace(&mut self.self_ty, Ty::NONE),
        );
        let types = names
            .into_iter()
            .map(|name| name.map_or(NO_CONST, |q| self.cpar_ty(q)))
            .collect();
        (self.module, self.psc, self.self_ty) = save;
        types
    }
    /// May the generic argument at the cursor be a constant, going by its first token? Names are looked up as types
    /// first.
    #[inline]
    pub(super) fn at_carg(&self) -> bool {
        let t = self.t();
        const M: u64 = 1 << k::INT
            | 1 << k::INTBIG
            | 1 << k::CHAR
            | 1 << k::BYTE
            | 1 << k::MINUS
            | 1 << k::LC
            | 1 << k::STR
            | 1 << k::BSTR;
        M >> (t & 63) & 1 != 0
            || t == kw(s::TRUE)
            || t == kw(s::FALSE)
            || t.kind() == k::NTO && matches!(self.nt_kind(), fr::EXPR | fr::EXPR21 | fr::LITERAL | fr::BLOCK)
    }
    /// The list of parameters of the item `of`, and its module.
    fn params_of(&self, of: Def) -> Option<ParamList> {
        let g = self.g;
        Some(match dk(of) {
            d::TYPE if di(of) >= t::NPRIM as usize => {
                let a = &g.adts[self.adt_of(of.ty())?];
                ParamList { gt: a.gt, module: a.module }
            }
            d::TRAIT => {
                let x = &g.traits[TraitId::at(di(of) as u32)];
                ParamList { gt: x.gt, module: x.module }
            }
            d::ALIAS => {
                let x = &g.aliases[AliasId::of(of)];
                ParamList { gt: x.gt, module: x.module }
            }
            d::FN => {
                let x = &g.fns[FnId::of(of)];
                ParamList { gt: x.gt, module: x.module }
            }
            _ => return None,
        })
    }
    /// The type that is argument `i` of `of`, as far as that is known: an item whose parameters have types.
    fn carg_ty(&mut self, of: Def, i: usize) -> Ty {
        let Some(list) = self.params_of(of) else {
            return Ty::NONE;
        };
        self.cpars(list.gt, list.module)
            .get(i)
            .copied()
            .filter(|t| *t != NO_CONST)
            .unwrap_or(Ty::NONE)
    }
    /// The constant argument at the cursor, number `i` of `of`.
    #[cold]
    #[inline(never)]
    pub(super) fn carg(&mut self, of: Def, i: usize) -> Ty {
        let start = self.p;
        let list = self.params_of(of).map_or(0, |list| list.gt);
        let g = self.g;
        let explain = |error: CompileError| {
            // What is wrong within the constant has its place.
            if error.has_code("E0308") && start < crate::X0 && error.tok < start {
                asked_by_param(g, list, i, CompileError { tok: start, ..error })
            } else {
                error
            }
        };
        crate::fail::explained(|| self.carg_as(|f| f.carg_ty(of, i)), explain)
    }
    /// The same where `want` gives its type, which is asked for only if it is no parameter.
    pub(super) fn carg_as(&mut self, want: impl FnOnce(&mut Self) -> Ty) -> Ty {
        self.cargs = true;
        if let Some((ty, _, end)) = self.bare(self.p) {
            self.p = end;
            return ty;
        }
        if self.puts_off.constants() {
            self.deferred = true;
            self.eat_minus();
            self.p += if matches!(self.t().kind(), k::LC | k::NTO) {
                self.t().payload()
            } else {
                0
            } + 1;
            while self.eat(k::PATH) {
                self.p += 1;
            }
            return t::UNIT;
        }
        let w = want(self);
        self.carg1(w, true)
    }
    /// The same for an expression, as an argument of a call.
    pub(super) fn carg_expr(&mut self, of: Def, i: usize) -> Ty {
        self.cargs = true;
        if let Some((ty, _, end)) = self.bare(self.p) {
            if matches!(self.g.tok(end).kind(), k::COMMA | k::RP) {
                self.p = end;
                return ty;
            }
        }
        let w = self.carg_ty(of, i);
        self.carg1(w, false)
    }
    fn carg1(&mut self, want: Ty, one: bool) -> Ty {
        let p = self.p;
        let (ty, v) = self.const_num(want, one);
        if ty == t::NEVER {
            return self.g.val(ty, v as i64);
        }
        if !(t::BOOL..t::STR).contains(&ty) && (!self.as_tree(ty) || ty == t::UNIT && want != ty) {
            let wants_type = crate::wording::if_any(want).is_none();
            if wants_type {
                self.variant_for_type(p);
            }
            fail(
                p,
                if ty == t::UNIT && wants_type {
                    "constant provided when a type was expected".into()
                } else if matches!(self.lk_any(ty), Lt::FnDef(..)) {
                    "a function where a type or a constant was expected as generic argument".into()
                } else {
                    format!("unsupported: a constant of type `{}` as generic argument", self.tn(ty))
                },
            );
        }
        if !self.plain(ty) {
            return Ty::of_bits(v as u32);
        }
        if is_wide(ty) {
            self.g.val128(ty, v as u128)
        } else {
            self.g.val(ty, v as i64)
        }
    }
    /// An operand (`one`) or expression that must be a constant number: its type (`NEVER` for an integer of any type)
    /// and value.
    pub(super) fn const_num(&mut self, want: Ty, one: bool) -> (Ty, i128) {
        if self.g.ready.peek() == 0 && !(crate::mac::literal(self.t()) && (one || self.peek(1) == k::RB)) {
            crate::decls::impls_early(self.g);
        }
        let old = (
            std::mem::replace(&mut self.cmode, true),
            std::mem::replace(&mut self.dr, false),
            std::mem::replace(&mut self.holes, true),
            std::mem::replace(&mut self.kctx, true),
        );
        // An `unsafe` around it does not reach into it.
        let uns = std::mem::replace(&mut self.uns, false);
        let block = self.lnt.as_mut().map_or(0, |l| std::mem::take(&mut l.block));
        let inner = std::mem::replace(&mut self.inner, true);
        // In a borrowed constant a length is still a constant of its own: what fails there is an error.
        let prom = std::mem::replace(&mut self.prom, false);
        let repeats = std::mem::take(&mut self.repeats);
        // Neither parameters nor variables may be used, but for types in the `n` of `[x; n]`: rustc has always allowed
        // them there, if the value does not depend on them. A pointer to one that is `?Sized` has no size known here.
        let psc = std::mem::take(&mut self.psc);
        let params: Vec<_> = if repeats {
            let types = psc.iter().filter(|x| x.2 == NO_CONST && !self.may_open(x.1));
            types.map(|&(name, ty, _)| TypeParam { name, ty }).collect()
        } else {
            vec![]
        };
        let bounds: Vec<_> = if params.is_empty() {
            vec![]
        } else {
            self.env.iter().copied().filter(|b| !b.args.is_local()).collect()
        };
        self.name_types(&params);
        // What a path around it has so far.
        let path = (self.pty, std::mem::take(&mut self.targs), std::mem::take(&mut self.tq));
        let (p, checks, n0) = (self.p, self.chk.len(), self.pos());
        let e = if !one {
            self.expr(want, ND)
        } else {
            self.unary::<false>(want, ND)
        };
        let e = if want != Ty::NONE { self.coerce(e, want) } else { e };
        self.psc = psc;
        (self.pty, self.targs, self.tq) = path;
        (self.cmode, self.dr, self.holes, self.kctx) = old;
        (self.uns, self.inner, self.prom) = (uns, inner, prom);
        if let Some(l) = &mut self.lnt {
            l.block = block;
        }
        let ty = self.norm(e.ty(), false);
        let names_generic = |q: u32| self.g.tok(q).kind() == k::LIFE || self.g.tok(q) == kw(s::SELFTY);
        if !repeats && (p..self.p).any(names_generic) {
            self.no_generics(p);
        }
        let int = ty.is_local() && mods(ty) == 0 && matches!(self.lk(ty), Lt::IntVar);
        // In the head of an impl nothing else looks at it.
        if (one || p + 2 == self.p)
            && self.g.tok(p).kind() == k::MINUS
            && !ty.is_local()
            && is_int(ty)
            && !is_signed(ty)
        {
            fail(p, format!("cannot apply unary operator `-` to type `{}`", self.tn(ty)));
        }
        if ty.is_local() && !int {
            fail(p, "type annotations needed");
        }
        let around = Around {
            self_ty: self.self_ty,
            own: self.own,
            owna: self.owna,
            params: &params,
            bounds: &bounds,
        };
        if is_wide(ty) {
            self.chk.truncate(checks);
            return (ty, crate::ceval::anon128(self.g, p, self.module, around, ty, one).0);
        }
        if !int && !self.plain(ty) {
            return if (ty == want || want == Ty::NONE && ty != t::UNIT) && self.as_tree(ty) {
                self.chk.truncate(checks);
                (ty, crate::ceval::anon_tree(self.g, p, self.module, around, ty, one).bits() as i128)
            } else {
                (t::UNIT, 0)
            };
        }
        let r = self.s(e);
        // What does not fold on the way is run; so is what may fail on the way, or has a pattern to check, which only
        // the end of a body does.
        let known = self.b.cval(r).filter(|_| self.chk.len() == checks && self.pos() == n0);
        self.chk.truncate(checks);
        let v = known.unwrap_or_else(|| {
            crate::ceval::anon(self.g, p, self.module, around, if int { t::I64 } else { ty }, one).0
        });
        (if int { t::NEVER } else { ty }, v as i128)
    }
    /// A constant without a name is read, in the scope of what is around it.
    pub fn enter_around(&mut self, around: &Around) {
        (self.self_ty, self.own, self.owna) = (around.self_ty, around.own, around.owna);
        self.name_types(around.params);
        self.env.extend(around.bounds);
        self.used |= !around.bounds.is_empty();
    }
    fn name_types(&mut self, params: &[TypeParam]) {
        self.psc.extend(params.iter().map(|x| (x.name, x.ty, NO_CONST)));
    }
    /// The default `{ .. }` of a constant parameter from `q` on: it may be another parameter, but not depend on one.
    #[cold]
    pub(super) fn const_default(&mut self, q: u32, of: Ty) {
        self.no_generics(q);
        if self.of_lib()
            || !self.g.own(q)
            || self.g.feature("generic_const_exprs")
            || self.g.feature("min_generic_const_args")
        {
            return;
        }
        // Items and variables of its own may have the same names.
        let own = [
            s::FN,
            s::STRUCT,
            s::ENUM,
            s::TRAIT,
            s::TYPE,
            s::IMPL,
            s::CONST,
            s::STATIC,
            s::USE,
            s::MOD,
            s::LET,
            s::MATCH,
        ];
        let l = q + 1..self.p;
        let names = l.clone().any(|i| {
            let t = self.g.tok(i);
            t.kind() == k::IDENT && self.psc.iter().any(|x| x.0 == t.payload())
        });
        if l.clone().any(|i| {
            let t = self.g.tok(i);
            matches!(t.kind(), k::MACID | k::NTO)
                || names && (matches!(t, k::OR | k::OROR) || own.iter().any(|x| t == kw(*x)))
        }) {
            return;
        }
        for i in l {
            let t = self.g.tok(i);
            if t.kind() != k::IDENT || !self.psc.iter().any(|x| x.0 == t.payload()) || i == q + 1 && i + 1 == self.p {
                continue;
            }
            // Not a field, a segment of a path or the name of an argument.
            if matches!(self.g.tok(i - 1), k::DOT | k::PATH) || matches!(self.g.tok(i + 1), k::COLON | k::EQ) {
                continue;
            }
            fail(i, "generic parameters may not be used in const operations");
        }
        // What is only computed has a value whoever uses it.
        if !of.is_local() && !self.psc.iter().any(|x| tok(k::IDENT, x.0) == self.g.tok(q + 1)) {
            let end = std::mem::replace(&mut self.p, q);
            self.const_num(of, true);
            self.p = end;
        }
    }
    /// The default of a constant parameter of type `of`, at the cursor, which is a literal or a name. Leaves the cursor
    /// at its last token.
    #[cold]
    pub(super) fn literal_default(&mut self, of: Ty) {
        let (q, neg) = (self.p, self.eat_minus());
        let of = self.sh(of);
        let fits = match self.t() {
            t if t == kw(s::TRUE) || t == kw(s::FALSE) => of == t::BOOL,
            t => match t.kind() {
                k::INT | k::INTBIG => is_int(of),
                k::CHAR => of == t::CHAR,
                k::BYTE => of == t::U8,
                k::FLOAT | k::STR | k::BSTR => false,
                k::LP | k::LB => {
                    self.err("expressions must be enclosed in braces to be used as const generic arguments")
                }
                k::IDENT if !self.psc.iter().any(|x| tok(k::IDENT, x.0) == t) => true,
                _ => return,
            },
        };
        if !fits {
            mismatched(self.p, format!("expected `{}`", self.tn(of)));
        }
        if neg && !is_signed(of) {
            fail(q, format!("cannot apply unary operator `-` to type `{}`", self.tn(of)));
        }
        // What it is, and whether it fits, is seen by reading it.
        if matches!(self.t().kind(), k::INT | k::INTBIG | k::IDENT) && !of.is_local() && !self.of_lib() && self.g.own(q)
        {
            let end = std::mem::replace(&mut self.p, q);
            self.const_num(of, true);
            self.p = end;
        }
    }
    /// The constant from `p` on names a lifetime from outside, or a `Self` with one?
    #[cold]
    fn no_generics(&self, p: u32) {
        let g = self.g;
        if self.of_lib()
            || !g.own(p)
            || ["generic_const_exprs", "min_generic_const_args", "generic_const_args"]
                .iter()
                .any(|n| g.feature(n))
        {
            return;
        }
        if (p..self.p).any(|q| {
            matches!(g.tok(q), t
            if [s::FOR, s::FN, s::IMPL, s::STRUCT, s::ENUM, s::TRAIT, s::TYPE].iter().any(|x| t == kw(*x)))
        }) {
            return;
        }
        for q in p..self.p {
            let t = g.tok(q);
            if t.kind() == k::LIFE
                && t.payload() != s::STATIC
                && t.payload() != s::UNDERSCORE
                && g.tok(q + 1) != k::COLON
                && !matches!(g.tok(q - 1), t if t == kw(s::BREAK) || t == kw(s::CONTINUE))
            {
                fail(q, "generic parameters may not be used in const operations");
            }
            if t == kw(s::SELFTY) {
                let mut l = vec![];
                if self.self_ty != Ty::NONE {
                    g.params_in(self.self_ty, &mut l);
                }
                let open = || {
                    let default_of = (1..p)
                        .rev()
                        .take_while(|q| g.tok(*q).kind() != k::SEMI)
                        .find(|q| g.tok(*q) == kw(s::CONST));
                    let of_generic = |q: u32| matches!(g.tok(q - 1), k::LT | k::COMMA);
                    if g.tok(p - 1) == k::EQ && default_of.is_some_and(of_generic) {
                        fail(q, "generic parameters cannot use `Self` in their defaults")
                    }
                    if !l.is_empty() {
                        fail(q, "generic `Self` types are currently not permitted in anonymous constants")
                    }
                };
                let e = crate::attrform::around(g, p);
                let mut a = e;
                while a > 1 && !matches!(g.tok(a - 1).kind(), k::LC | k::RC | k::SEMI | k::EOF | k::RB) {
                    a -= 1;
                }
                // The type alone: a trait before it may have lifetimes that it does not.
                while a < e && g.tok(a) != kw(s::IMPL) {
                    a += 1;
                }
                if a >= e {
                    // The `Self` of a trait is a parameter of it.
                    let mut a = e;
                    while a > 1 && !matches!(g.tok(a - 1).kind(), k::LC | k::RC | k::SEMI | k::EOF) {
                        a -= 1;
                    }
                    if (a..e).any(|i| g.tok(i) == kw(s::TRAIT)) {
                        fail(q, "generic parameters may not be used in const operations");
                    }
                    open();
                    // Of a type, whose own parameters count.
                    let mut a = e;
                    while a > 1 && !matches!(g.tok(a - 1).kind(), k::LC | k::RC | k::SEMI | k::EOF | k::RB) {
                        a -= 1;
                    }
                    if let Some(i) = (a..e).find(|i| g.tok(*i) == k::LT) {
                        if (a..i).any(|i| g.tok(i) == kw(s::STRUCT) || g.tok(i) == kw(s::ENUM)) {
                            fail(q, "generic `Self` types are currently not permitted in anonymous constants");
                        }
                    }
                    continue;
                }
                open();
                a = if g.tok(a + 1) == k::LT {
                    g.skip_angles(a + 1)
                } else {
                    a + 1
                };
                let to = (a..e).find(|i| g.tok(*i) == kw(s::WHERE)).unwrap_or(e);
                if let Some(i) = (a..to).find(|i| g.tok(*i) == kw(s::FOR) && g.tok(*i + 1) != k::LT) {
                    a = i + 1;
                }
                if (a..to).any(|i| g.tok(i).kind() == k::LIFE && g.tok(i).payload() != s::STATIC) {
                    fail(q, "generic `Self` types are currently not permitted in anonymous constants");
                }
            }
        }
    }
    /// Is there only a `_` in the parentheses at the cursor?
    #[cold]
    fn shut_hole(&self) -> bool {
        let mut q = self.p;
        while self.g.tok(q).kind() == k::LP {
            q += 1;
        }
        self.g.tok(q) == kw(s::UNDERSCORE) && self.g.tok(q + 1).kind() == k::RP
    }
    pub fn const_usize(&mut self) -> Len {
        let t = self.t();
        if t.kind() == k::INT && self.peek(1) == k::RB {
            self.p += 1;
            return Len::of(t.payload());
        }
        if let Some((n, ty, end)) = self.bare(self.p) {
            if self.g.tok(end).kind() == k::RB {
                if ty != t::USIZE && ty != ANYT {
                    self.param_of_other_type(self.p, n, t::USIZE);
                }
                self.p = end;
                return self.ln(Len::of_ty(n));
            }
            self.err("generic parameters may not be used in const operations");
        }
        if t == kw(s::UNDERSCORE) && !(self.holes && self.inbody) {
            let of = crate::mistakes::item_with(self.g, self.p);
            self.err(format!("the placeholder `_` is not allowed within types on item signatures for {of}"));
        }
        if self.holes && self.inbody && (t == kw(s::UNDERSCORE) || t.kind() == k::LP && self.shut_hole()) {
            self.p += 1 + if t.kind() == k::LP { t.payload() } else { 0 };
            return Len::of_ty(self.newvar(false));
        }
        if self.puts_off.constants() {
            self.deferred = true;
            while self.t().kind() != k::RB {
                if matches!(self.t().kind(), k::LP | k::LB | k::LC) {
                    self.p += self.t().payload();
                }
                self.p += 1;
            }
            return Len::ZERO;
        }
        let v = self.const_num(t::USIZE, false).1 as u64 as i128;
        if (0..Len::END as i128).contains(&v) {
            Len::of(v as u32)
        } else if v >= Len::END as i128 && v <= if self.g.pw == 8 { u64::MAX } else { u32::MAX as u64 } as i128 {
            Len::of_ty(self.g.val(t::USIZE, v as i64))
        } else {
            self.err("expected constant array length")
        }
    }
    /// Fails: the const parameter `param` is given where a constant of type `want` is due.
    #[cold]
    fn param_of_other_type(&self, tk: u32, param: Ty, want: Ty) -> ! {
        fail(tk, format!("the constant `{}` is not of type `{}`", self.tn(param), self.tn(want)))
    }
    /// Checks arguments `l` against the parameters in the list at `gt` of an item of `module`: constants and types each
    /// where they are due.
    #[inline]
    pub(super) fn fit(&mut self, gt: u32, module: u32, l: &mut [Ty], tk: u32) {
        if gt & GC != 0 || self.cargs {
            self.fit1(gt, module, l, tk);
        }
    }
    /// Argument `index` for the parameters in the list at `gt` is a constant of type `is`, and not one of type `due`.
    /// `tk`: where the path begins that has the arguments.
    #[cold]
    fn wrong_constant(&self, gt: u32, index: usize, tk: u32, due: Ty, is: Ty) -> ! {
        let g = self.g;
        let found = if is == t::NEVER {
            "integer".into()
        } else {
            format!("`{}`", g.tyname(is))
        };
        let given = crate::spans::generic_argument(g, tk, index);
        let label = format!("expected `{}`, found {found}", g.tyname(due));
        let error = CompileError::new(given.unwrap_or(tk), "mismatched types").label(label);
        asked_by_param(g, gt, index, error).raise()
    }
    #[cold]
    #[inline(never)]
    fn fit1(&mut self, gt: u32, module: u32, l: &mut [Ty], tk: u32) {
        if self.deferred {
            return;
        }
        let due = self.cpars(gt, module);
        for (i, (x, due)) in l.iter_mut().zip(due).enumerate() {
            let y = self.sh(*x);
            if y.is_local() {
                if due != NO_CONST && !self.is_var(y) {
                    fail(tk, "type provided when a constant was expected");
                }
                continue;
            }
            let is = if mods(y) != 0 {
                NO_CONST
            } else {
                match self.g.tys[y] {
                    Tk::Val(ty, ..) => ty,
                    Tk::Param(_) => self.psc.iter().find(|p| p.1 == y).map_or(NO_CONST, |p| p.2),
                    _ => NO_CONST,
                }
            };
            if is == NO_CONST && due != NO_CONST {
                fail(tk, "type provided when a constant was expected");
            }
            if is != NO_CONST && due == NO_CONST {
                self.variant_for_type(tk);
                fail(tk, "constant provided when a type was expected");
            }
            if is == due || due == ANYT {
                continue;
            }
            if let (Tk::Val(t::NEVER, lo, hi), true) = (self.g.tys[y], is_int(due)) {
                let v = lo as i64 | (hi as i64) << 32;
                if is_wide(due) && (v >= 0 || due == t::I128) {
                    *x = self.g.val128(due, v as i128 as u128);
                    continue;
                }
                if is_wide(due) || wrap(v, self.g.layout(due).kind) != v {
                    fail(tk, format!("literal out of range for `{}`", self.g.tyname(due)));
                }
                *x = self.g.val(due, v);
                continue;
            }
            if matches!(self.g.itself(y), Some(Tk::Param(_))) {
                self.param_of_other_type(tk, y, due);
            }
            self.wrong_constant(gt, i, tk, due, is);
        }
    }
}
