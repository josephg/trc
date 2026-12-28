//! Whether structs, enums and unions are allowed as they are declared: parameters, fields, discriminants and `Drop`.
use crate::lex::Token;
use crate::{
    attr, ceval, fx,
    glob::{self, *},
    lex,
};
use std::sync::atomic::Ordering::*;

/// Fails if impl `im`, for all types of kind `a`, has bounds that the definition of `a` does not have.
pub fn same_bounds(g: &G, fx: &mut fx::Fx, a: &Adt, im: &TImpl) {
    if im.nb == 0 {
        return;
    }
    // From the parameters of the impl to those of the type.
    let mut to = vec![Ty::NONE; im.np as usize];
    if let Some(Tk::App(_, s)) = g.itself(im.args) {
        for (i, t) in g.list(s).iter().enumerate() {
            to[t.param_number() as usize] = Ty::param(i as u32);
        }
    }
    let l = g.bounds.slice(im.b0 as usize, im.nb as usize);
    // Those that the type does not have are what a bound says.
    while to.contains(&Ty::NONE) {
        let n = to.iter().filter(|t| **t == Ty::NONE).count();
        for b in l.iter().filter(|b| b.tr.as_item().is_some()) {
            let (x, t) = g.pair(b.args);
            let t = t.param_number() as usize;
            if t < to.len() && to[t] == Ty::NONE && !g.mentions(x, &|i| to[i as usize] == Ty::NONE) {
                to[t] = g.intern(Tk::Proj(b.tr.expect_item(), g.subst(x, &to)));
            }
        }
        if n == to.iter().filter(|t| **t == Ty::NONE).count() {
            return;
        }
    }
    fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
    for b in l {
        let t = g.subst(b.args, &to);
        let t = fx.nz(t);
        if let Err(e) = guard(|| fx.demand(b.tr, t, im.tok)) {
            stricter_drop(g, fx, a, im, b.tr, t).unwrap_or(e).raise();
        }
    }
}

/// A parameter that needs no size in type `a` needs none in the impl of `Drop` either.
fn same_sizes(g: &G, a: AdtId, im: &TImpl) {
    let Tk::App(_, s) = g.kind(im.args) else {
        return;
    };
    if im.rlx == !0 || g.in_core(g.adts[a].module) {
        return;
    }
    for (i, t) in g.list(s).iter().enumerate() {
        let j = t.param_number();
        if j < 64 && im.rlx >> j & 1 == 0 && fx::relaxed(g, a, i as u32) {
            fail(
                im.tok,
                "`Drop` impl requires a size of a type parameter, but the type it is implemented for does not",
            );
        }
    }
}

/// The fields of unions are what needs no drop as one can see: `Copy`, `ManuallyDrop`, references, or tuples and arrays
/// of these.
#[cold]
pub fn unions(g: &G, fx: &mut fx::Fx) {
    fn fits(g: &G, fx: &mut fx::Fx, t: Ty) -> bool {
        if mods(t) != 0 {
            return true;
        }
        match g.tys[t] {
            Tk::Tuple(a) => g.list(a).iter().all(|i| fits(g, fx, *i)),
            Tk::Array(e, _) => fits(g, fx, e),
            Tk::App(a, ..) if g.is_lang(a, La::MANUALLY) => true,
            Tk::Struct(_) if g.lenient.on && t == g.wrong_type() => true,
            _ => fx.builtin(COPY, t) == Answer::Yes,
        }
    }
    for i in g.own_adts() {
        fx.alone(|fx| {
            let a = &g.adts[i];
            if a.repr & attr::UNION == 0 {
                return;
            }
            if a.nf == 0 {
                fail(a.tok - 1, "unions cannot have zero fields");
            }
            fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
            for (n, f) in g.fields.slice(a.f0 as usize, a.nf as usize).iter().enumerate() {
                let t = fx.nz(f.ty);
                if !fits(g, fx, t) {
                    let wrapped = "or be wrapped in `ManuallyDrop<...>` to be used in a union";
                    let (name, _) = attr::field_at(g, a, n as u32);
                    g.fault(CompileError::new(name, format!("field must implement `Copy` {wrapped}")));
                    break;
                }
            }
            // What `derive(Clone)` makes for a union is a copy.
            if a.derive & 3 == 1 << CLONE.bits() {
                let l = params(a.np);
                fx.assume_all(&l.iter().map(|t| Bound { tr: CLONE.into(), args: *t }).collect::<Vec<_>>());
                fx.demand(
                    COPY.into(),
                    if a.np == 0 { a.ty } else { g.intern_app(i, &l) },
                    attr::derive_at(g, attr::name_at(g, a), lex::s::CLONE),
                );
            }
        });
    }
}

/// Each lifetime of a type must occur in it.
pub fn occur_lifetimes(g: &G) {
    use lex::k;
    for a in g.adts.slice(g.base.adts, g.own_adts().len()) {
        g.alone(|| {
            if a.lt == 0 || !g.mine(a.tok) {
                return;
            }
            let head = a.lt..g.skip_angles(a.lt);
            let mut open = head.end;
            while !matches!(g.tok(open).kind(), k::LC | k::LP | k::SEMI) {
                open += if g.tok(open) == lex::kw(lex::s::WHERE) {
                    // Before a body in braces or, of a struct with none, before the `;`.
                    bounds_length(g, open)
                } else {
                    1
                };
            }
            let end = if g.tok(open).kind() == k::SEMI {
                open
            } else {
                open + g.tok(open).payload()
            };
            // The `where` of a tuple struct is behind its fields.
            let behind = if g.tok(open).kind() == k::LP && g.tok(end + 1) == lex::kw(lex::s::WHERE) {
                end + 1..end + 1 + bounds_length(g, end + 1)
            } else {
                0..0
            };
            let mut first = true;
            for q in head.start + 1..head.end {
                let t = g.tok(q);
                if t.kind() == k::LIFE && first {
                    let in_body = (open..end).any(|p| g.tok(p) == t || g.tok(p).kind() == k::MACID);
                    // One that is not declared is told instead, by life.rs.
                    let other = || {
                        (open..end).any(|p| {
                            g.tok(p).kind() == k::LIFE
                                && !matches!(g.tok(p).payload(), lex::s::STATIC | lex::s::UNDERSCORE)
                                && !(a.lt..open).any(|q| g.tok(q) == g.tok(p))
                        }) && !(open..end).any(|p| g.tok(p) == lex::kw(lex::s::FOR))
                    };
                    let projects = (open..end).any(|p| g.tok(p) == k::PATH);
                    if !in_body
                        && !told_by_bounds(g, t, q + 1..open, projects)
                        && !told_by_bounds(g, t, behind.clone(), projects)
                        && !other()
                    {
                        fail(q, format!("lifetime parameter `'{}` is never used", g.name(t.payload())));
                    }
                }
                first = t == k::COMMA || t.kind() == k::RB;
            }
        });
    }
}
/// How many tokens the `where` at `from` has, up to the `{` of a body or the `;`.
fn bounds_length(g: &G, from: u32) -> u32 {
    use lex::k;
    let mut q = from + 1;
    while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) {
        if matches!(g.tok(q).kind(), k::LP | k::LB) {
            q += g.tok(q).payload();
        }
        q += 1;
    }
    q - from
}
/// Do the bounds in `at` tell the lifetime `life` of a type, which is not in its fields? What an associated type is to
/// be does, as in `T: Tr<Item = &'a u8>` and `F: Fn() -> &'a u8`. If a field `projects`, being of type `T::Item`, any
/// argument of a trait does: `T: Tr<'a>`.
fn told_by_bounds(g: &G, life: u32, at: std::ops::Range<u32>, projects: bool) -> bool {
    use lex::k;
    if projects {
        return at
            .into_iter()
            .any(|p| g.tok(p) == life && !matches!(g.tok(p - 1), k::COLON | k::PLUS) && g.tok(p + 1) != k::COLON);
    }
    at.clone()
        .filter(|p| matches!(g.tok(*p), k::EQ | k::ARROW))
        .any(|p| (p + 1..type_end(g, p + 1, at.end)).any(|q| g.tok(q) == life))
}
/// Where the type at `q` ends, before `end` at the latest: at a `,`, a `+` or a `>` that is not its own.
fn type_end(g: &G, mut q: u32, end: u32) -> u32 {
    use lex::k;
    let mut depth = 0;
    while q < end {
        let t = g.tok(q);
        match t.kind() {
            k::LT => depth += 1,
            k::SHL => depth += 2,
            k::GT => depth -= 1,
            k::SHR => depth -= 2,
            k::COMMA | k::PLUS if depth == 0 => return q,
            k::LP | k::LB | k::LC => q += t.payload(),
            _ => {}
        }
        if depth < 0 {
            return q;
        }
        q += 1;
    }
    end
}

/// Each type parameter of a type must occur in it, and not only as an argument for one that does not.
pub fn occur(g: &G) {
    let b = g.base.adts.row();
    if g.own_adts().all(|i| g.adts[i].np == 0) {
        return;
    }
    let mut seen = vec![0u64; g.adts.len() - b];
    if let Some(x) = seen.get_mut((g.lang[La::PHANTOM as usize].peek() as usize).wrapping_sub(b)) {
        *x = !0;
    }
    // What is behind something invariant, a projection or an object counts as used, whatever becomes of it there.
    fn of(g: &G, seen: &[u64], t: Ty, inv: bool) -> u64 {
        if t.base().is_prim() || !g.hasv(t) {
            return 0;
        }
        let inv = inv || {
            let mut m = mods(t);
            while m != 0 && m & 7 != MUTREF && m & 7 != CPTR + 1 {
                m >>= 3;
            }
            m != 0
        };
        let all = |a: List, inv| g.list(a).iter().fold(0, |m, t| m | of(g, seen, *t, inv));
        match g.kind(t) {
            Tk::Param(i) => 1 << i,
            Tk::App(d, a) if d >= g.base.adts && !inv => (0..a.len())
                .filter(|i| seen[d.behind(g.base.adts) as usize] >> i & 1 != 0)
                .fold(0, |m, i| m | of(g, seen, g.list(a)[i as usize], false)),
            Tk::App(_, a) | Tk::Tuple(a) => all(a, inv),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::FnDef(_, e) => of(g, seen, e, inv),
            Tk::Proj(_, e) | Tk::Dyn(_, e, _) => of(g, seen, e, true),
            _ => 0,
        }
    }
    loop {
        let mut more = false;
        for i in b..g.adts.len() {
            let a = &g.adts[AdtId::new(i)];
            if a.np != 0 {
                let m = g
                    .fields
                    .slice(a.f0 as usize, a.nf as usize)
                    .iter()
                    .fold(seen[i - b], |m, f| m | of(g, &seen, f.ty, false));
                more |= m != seen[i - b];
                seen[i - b] = m;
            }
        }
        if !more {
            break;
        }
    }
    for i in b..g.adts.len() {
        let a = &g.adts[AdtId::new(i)];
        if a.np == 0 || seen[i - b].count_ones() >= a.np {
            continue;
        }
        // `F: Fn() -> T` says what `T` is, if there is an `F`.
        let any = vec![!0; seen.len()];
        for _ in 0..a.nb {
            for x in g.bounds.slice(a.b0 as usize, a.nb as usize) {
                if !x.tr.is_trait() {
                    let (k, v) = g.pair(x.args);
                    if of(g, &any, k, false) & !seen[i - b] == 0 {
                        seen[i - b] |= of(g, &any, v, false);
                    }
                }
            }
        }
        let mut n = 0;
        g.generics(a.gt, |sym, q| {
            if seen[i - b] >> n & 1 == 0 && g.tok(q - 1) != lex::kw(lex::s::CONST) {
                fail(q, format!("type parameter `{}` is never used", g.name(sym)));
            }
            n += 1;
        });
    }
}

/// Generic types must not hold themselves; for others that shows when they are laid out.
pub fn finite(g: &G) {
    if g.own_adts().all(|i| g.adts[i].np == 0) {
        return;
    }
    // Parameters of which values are held in place.
    struct S<'a> {
        g: &'a G,
        held: crate::util::Pages<u64>,
        state: crate::util::Pages<u8>,
        /// Those that are being looked at, each in the one before it.
        around: Vec<AdtId>,
    }
    impl S<'_> {
        fn ty(&mut self, t: Ty) -> u64 {
            if mods(t) != 0 {
                return 0;
            }
            let g = self.g;
            match g.tys[t] {
                Tk::Param(i) => 1 << i,
                Tk::Array(e, _) => self.ty(e),
                Tk::Tuple(a) => g.list(a).iter().fold(0, |m, t| m | self.ty(*t)),
                Tk::Struct(a) | Tk::Enum(a) => {
                    self.adt(a);
                    0
                }
                Tk::App(d, a) => {
                    self.adt(d);
                    (0..a.len())
                        .filter(|i| self.held.get(d.row()) >> i & 1 != 0)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .fold(0, |m, i| m | self.ty(g.list(a)[i as usize]))
                }
                // `struct S<A: Tr>(A::Out<Self>)`: only an instance tells. Each body asks for these if there may be
                // something to drop.
                Tk::Proj(_, a) => {
                    if self.around(a) {
                        g.mayd.put(true);
                    }
                    0
                }
                _ => 0,
            }
        }
        /// Is a type that is being looked at one of those in `t`?
        fn around(&self, t: Ty) -> bool {
            let any = |a: List| self.g.list(a).iter().any(|t| self.around(*t));
            if mods(t) != 0 || t.is_prim() {
                return false;
            }
            match self.g.tys[t] {
                Tk::App(d, a) => self.state.get(d.row()) == 1 || any(a),
                Tk::Tuple(a) => any(a),
                Tk::Array(e, _) | Tk::Proj(_, e) => self.around(e),
                _ => false,
            }
        }
        fn adt(&mut self, d: AdtId) {
            let (g, i) = (self.g, d.row());
            let a = &g.adts[d];
            if self.state.get(i) == 2 {
                return;
            }
            if self.state.get(i) == 1 {
                let from = self.around.iter().position(|x| *x == d).unwrap();
                crate::layouts::recursive_types(g, self.around[from..].to_vec(), a);
            }
            *self.state.at(i) = 1;
            self.around.push(d);
            if a.state != FieldsAre::Read {
                ceval::fields(g, d);
            }
            let m = g
                .fields
                .slice(a.f0 as usize, a.nf as usize)
                .iter()
                .fold(0, |m, f| m | self.ty(f.ty));
            (*self.held.at(i), *self.state.at(i)) = (m, 2);
            self.around.pop();
        }
    }
    let mut s = S { g, held: Default::default(), state: Default::default(), around: vec![] };
    for i in g.own_adts() {
        if g.adts[i].np != 0 {
            s.adt(i);
        }
    }
}

/// The bounds of an impl of `Drop` must follow from those of the type.
/// The error of an impl of `Drop` that asks for `tr` of `args`, which the type `a` does not.
#[cold]
fn stricter_drop(g: &G, fx: &fx::Fx, a: &Adt, im: &TImpl, tr: Asks, args: Ty) -> Option<CompileError> {
    if im.tr != DROP || !g.mine(im.tok) || im.tok >= crate::X0 {
        return None;
    }
    let (name, asked) = if let Some(item) = tr.as_item() {
        let (of, given) = g.pair(args);
        let whole = g.tyname(g.intern(Tk::Proj(item, of)));
        (g.atys[item].name, format!("{whole} == {}", g.tyname(given)))
    } else {
        let tr = tr.as_trait()?;
        (g.traits[tr].name, fx.bound_text(tr, args))
    };
    let start = crate::spans::impl_start(g, im.tok);
    let end = (start..).find(|q| g.tok(*q).kind() == lex::k::LC)?;
    // Where it is asked for, not `Drop` itself.
    let is_bound = |q: &u32| g.tok(*q) == lex::tok(lex::k::IDENT, name) && g.tok(q + 1) != lex::kw(lex::s::FOR);
    let place = (start..end).find(is_bound)?;
    Some(crate::outlive::drop_asks_more(g, a, place, &asked))
}

pub fn drop_bounds(g: &G, fx: &mut fx::Fx) {
    for i in g.own_adts() {
        fx.alone(|fx| {
            let a = &g.adts[i];
            // A lenient go has told of the fields by now, see `copy_fields`.
            if !g.lenient.on
                && a.derive >> COPY.bits() & 1 != 0
                && g.nd(if a.np == 0 {
                    a.ty
                } else {
                    g.intern_app(i, &params(a.np))
                }) == Answer::Yes
            {
                crate::derives::not_copy(g, a.tok, "a field needs drop").raise();
            }
            if let Some(im) = a.drop.get() {
                let im = &g.timpls[im];
                same_bounds(g, fx, a, im);
                same_sizes(g, i, im);
            }
        });
    }
}

/// A value is moved out of a packed struct to be dropped: its last field must have a size, unless there is nothing to
/// drop.
#[cold]
pub fn packed_tail(g: &G, a: &Adt) {
    let mut t = g.fields[(a.f0 + a.nf) as usize - 1].ty;
    let mut drops = g.nd(t) != Answer::No;
    // What ends in a parameter may have to be dropped, also if this program has no `Drop`.
    while let Some(Tk::App(d, s)) = g.itself(t) {
        if g.is_lang(d, La::MANUALLY) {
            return;
        }
        let d = &g.adts[d];
        t = g.subst(g.fields[(d.f0 + d.nf) as usize - 1].ty, g.list(s));
    }
    drops |= matches!(g.itself(t), Some(Tk::Param(_) | Tk::Proj(..)));
    if drops {
        fail(
            attr::field_at(g, a, a.nf - 1).0,
            format!("the size for values of type `{}` cannot be known at compilation time", g.tyname(t)),
        );
    }
}

/// Lays type `t` out. If it is too big, that is an error only where a value of it is needed.
pub fn laid(g: &G, t: Ty) {
    if let Err(e) = guard(|| g.layout(t)) {
        if !glob::too_big(&e.msg) {
            std::panic::resume_unwind(Box::new(e));
        }
        g.bigs.store(true, Relaxed);
    }
}

/// Evaluates the discriminants of enum `a`; no two may be the same.
pub fn discs(g: &G, a: &Adt) {
    for v in a.variants..a.variants + a.nvariants {
        g.disc(v as usize);
    }
    let vs = g.variants.slice(a.variants as usize, a.nvariants as usize);
    if a.repr & attr::C != 0 && a.repr >> attr::INT != 0 && vs.iter().all(|v| v.kind == Form::Unit) {
        fail(attr::attr_of(g, a.tok - 1, "repr"), "conflicting representation hints");
    }
    if vs.iter().all(|v| v.tok == 0) {
        return;
    }
    if vs[0].state.peek() == DiscIs::KnownWide {
        return wide_discs(g, a);
    }
    let mut l: Vec<i64> = vs.iter().map(|v| v.disc.peek()).collect();
    l.sort_unstable();
    if l.windows(2).any(|w| w[0] == w[1]) {
        let all: Vec<i64> = vs.iter().map(|v| v.disc.peek()).collect();
        same_discs(g, a, &all, |disc| {
            if matches!(a.int_type(), Some(t::U64 | t::USIZE)) {
                (disc as u64).to_string()
            } else {
                disc.to_string()
            }
        });
    }
}

/// Tells which of these numbers of the variants of `a` are the same.
#[cold]
fn same_discs<T: PartialEq + Copy>(g: &G, a: &Adt, all: &[T], shown: impl Fn(T) -> String) {
    use crate::marks::Extent;
    let variants = g.variants.slice(a.variants as usize, a.nvariants as usize);
    let place = |i: usize| attr::variant_at(g, a, i as u32);
    let mut seen: Vec<T> = vec![];
    let mut same: Vec<CompileError> = vec![];
    for (i, disc) in all.iter().enumerate() {
        if seen.contains(disc) || !all[i + 1..].contains(disc) {
            continue;
        }
        seen.push(*disc);
        let number = shown(*disc);
        let msg = format!("discriminant value `{number}` assigned more than once");
        let mut e = CompileError::new(attr::head_of(g, a.tok - 1), msg)
            .marking(Extent::NameOfItem)
            .unlabelled();
        for (j, _) in all.iter().enumerate().filter(|(_, other)| *other == disc) {
            let here = format!("`{number}` assigned here");
            if variants[j].tok != 0 {
                e = e.beside(variants[j].tok, Extent::Expr, here);
                continue;
            }
            // It counts on from the last one that is given.
            if let Some(from) = (0..j).rev().find(|k| variants[*k].tok != 0) {
                let (name, first) = (g.name(variants[j].name), g.name(variants[from].name));
                let steps = j - from;
                let plural = if steps > 1 { "s" } else { "" };
                let how = format!(
                    "discriminant for `{name}` incremented from this startpoint (`{first}` + {steps} \
                     variant{plural} later => `{name}` = {number})"
                );
                e = e.beside(place(from), Extent::Token, how);
            }
            e = e.beside(place(j), Extent::Token, here);
        }
        same.push(e);
    }
    let mut first = same.remove(0);
    first.more.get_or_insert_default().next = same;
    g.fault(first);
}

/// The same for discriminants of 128 bits, which must also differ in what tells them apart.
#[cold]
fn wide_discs(g: &G, a: &Adt) {
    let mut l: Vec<(i64, i128)> = (a.variants..a.variants + a.nvariants)
        .map(|v| (g.disc(v as usize), g.disc128(v as usize)))
        .collect();
    l.sort_unstable();
    for w in l.windows(2) {
        if w[0].1 == w[1].1 {
            let all: Vec<i128> = (a.variants..a.variants + a.nvariants).map(|v| g.disc128(v as usize)).collect();
            same_discs(g, a, &all, |disc| {
                if a.int_type() == Some(t::U128) {
                    (disc as u128).to_string()
                } else {
                    disc.to_string()
                }
            });
            return;
        }
        if w[0].0 == w[1].0 {
            fail(a.tok - 1, "unsupported: these discriminants of 128 bits, two of which look the same to us");
        }
    }
}
