//! Whether structs, enums and unions are allowed as they are declared: parameters, fields, discriminants and `Drop`.
use crate::lex::Token;
use crate::{
    attr, ceval, fx,
    glob::{self, *},
    lex,
};
use std::sync::atomic::Ordering::*;

/// Fails if impl `im`, for all types of kind `a`, has bounds that the definition of `a` does not have.
pub fn same_bounds(g: &'static G, fx: &mut fx::Fx, a: &Adt, im: &TImpl) {
    if im.nb == 0 {
        return;
    }
    // From the parameters of the impl to those of the type.
    let mut to = vec![NONE; im.np as usize];
    if let Tk::App(_, s, n) = g.tys[im.args as usize] {
        for (i, t) in g.tylist.slice(s as usize, n as usize).iter().enumerate() {
            to[(t - t::PARAM0) as usize] = t::PARAM0 + i as u32;
        }
    }
    let l = g.bounds.slice(im.b0 as usize, im.nb as usize);
    // Those that the type does not have are what a bound says.
    while to.contains(&NONE) {
        let n = to.iter().filter(|t| **t == NONE).count();
        for b in l.iter().filter(|b| b.tr.as_item().is_some()) {
            let (x, t) = g.pair(b.args);
            let t = t.wrapping_sub(t::PARAM0) as usize;
            if t < to.len() && to[t] == NONE && !g.mentions(x, &|i| to[i as usize] == NONE) {
                to[t] = g.intern(Tk::Proj(b.tr.expect_item(), g.subst(x, &to)));
            }
        }
        if n == to.iter().filter(|t| **t == NONE).count() {
            return;
        }
    }
    fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
    for b in l {
        let t = g.subst(b.args, &to);
        let t = fx.nz(t);
        fx.demand(b.tr, t, im.tok);
    }
}

/// A parameter that needs no size in type `a` needs none in the impl of `Drop` either.
fn same_sizes(g: &G, a: u32, im: &TImpl) {
    let Tk::App(_, s, n) = g.tys[(im.args & BASE) as usize] else {
        return;
    };
    if im.rlx == !0 || g.in_core(g.adts[a as usize].module) {
        return;
    }
    for (i, t) in g.tylist.slice(s as usize, n as usize).iter().enumerate() {
        let j = t.wrapping_sub(t::PARAM0);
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
pub fn unions(g: &'static G, fx: &mut fx::Fx) {
    fn fits(g: &G, fx: &mut fx::Fx, t: Ty) -> bool {
        if mods(t) != 0 {
            return true;
        }
        match g.tys[t as usize] {
            Tk::Tuple(a, n) => (a..a + n).all(|i| fits(g, fx, g.tylist[i as usize])),
            Tk::Array(e, _) => fits(g, fx, e),
            Tk::App(a, ..) if a == g.lang[La::MANUALLY as usize] => true,
            Tk::Struct(_) if g.lenient.on && t == g.wrong_type() => true,
            _ => fx.builtin(COPY, t) == 2,
        }
    }
    for i in g.base.adts as usize..g.adts.len() {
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
                    if a.np == 0 { a.ty } else { g.intern_app(i as u32, &l) },
                    attr::derive_at(g, attr::name_at(g, a), lex::s::CLONE),
                );
            }
        });
    }
}

/// Each lifetime of a type must occur in it.
pub fn occur_lifetimes(g: &G) {
    use lex::k;
    for a in g.adts.slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize) {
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
    let b = g.base.adts as usize;
    if (b..g.adts.len()).all(|i| g.adts[i].np == 0) {
        return;
    }
    let mut seen = vec![0u64; g.adts.len() - b];
    if let Some(x) = seen.get_mut((g.lang[La::PHANTOM as usize] as usize).wrapping_sub(b)) {
        *x = !0;
    }
    // What is behind something invariant, a projection or an object counts as used, whatever becomes of it there.
    fn of(g: &G, seen: &[u64], t: Ty, inv: bool) -> u64 {
        if t & BASE < t::NPRIM || !g.hasv(t) {
            return 0;
        }
        let inv = inv || {
            let mut m = mods(t);
            while m != 0 && m & 7 != MUTREF && m & 7 != CPTR + 1 {
                m >>= 3;
            }
            m != 0
        };
        let all = |a: u32, n: u32, inv| {
            g.tylist
                .slice(a as usize, n as usize)
                .iter()
                .fold(0, |m, t| m | of(g, seen, *t, inv))
        };
        match g.tys[(t & BASE) as usize] {
            Tk::Param(i) => 1 << i,
            Tk::App(d, a, n) if d >= g.base.adts && !inv => (0..n)
                .filter(|i| seen[(d - g.base.adts) as usize] >> i & 1 != 0)
                .fold(0, |m, i| m | of(g, seen, g.tylist[(a + i) as usize], false)),
            Tk::App(_, a, n) | Tk::Tuple(a, n) => all(a, n, inv),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::FnDef(_, e) => of(g, seen, e, inv),
            Tk::Proj(_, e) | Tk::Dyn(_, e, _) => of(g, seen, e, true),
            _ => 0,
        }
    }
    loop {
        let mut more = false;
        for i in b..g.adts.len() {
            let a = &g.adts[i];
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
        let a = &g.adts[i];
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
    let b = g.base.adts as usize;
    if (b..g.adts.len()).all(|i| g.adts[i].np == 0) {
        return;
    }
    // Parameters of which values are held in place.
    struct S<'a> {
        g: &'a G,
        held: crate::util::Pages<u64>,
        state: crate::util::Pages<u8>,
        /// Those that are being looked at, each in the one before it.
        around: Vec<u32>,
    }
    impl S<'_> {
        fn ty(&mut self, t: Ty) -> u64 {
            if mods(t) != 0 {
                return 0;
            }
            let g = self.g;
            match g.tys[t as usize] {
                Tk::Param(i) => 1 << i,
                Tk::Array(e, _) => self.ty(e),
                Tk::Tuple(a, n) => g.tylist.slice(a as usize, n as usize).iter().fold(0, |m, t| m | self.ty(*t)),
                Tk::Struct(a) | Tk::Enum(a) => {
                    self.adt(a);
                    0
                }
                Tk::App(d, a, n) => {
                    self.adt(d);
                    (0..n)
                        .filter(|i| self.held.get(d as usize) >> i & 1 != 0)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .fold(0, |m, i| m | self.ty(g.tylist[(a + i) as usize]))
                }
                // `struct S<A: Tr>(A::Out<Self>)`: only an instance tells. Each body asks for these if there may be
                // something to drop.
                Tk::Proj(_, a) => {
                    if self.around(a) {
                        *g.mayd.get_mut() = true;
                    }
                    0
                }
                _ => 0,
            }
        }
        /// Is a type that is being looked at one of those in `t`?
        fn around(&self, t: Ty) -> bool {
            let any = |a: u32, n: u32| self.g.tylist.slice(a as usize, n as usize).iter().any(|t| self.around(*t));
            if mods(t) != 0 || t < t::NPRIM {
                return false;
            }
            match self.g.tys[t as usize] {
                Tk::App(d, a, n) => self.state.get(d as usize) == 1 || any(a, n),
                Tk::Tuple(a, n) => any(a, n),
                Tk::Array(e, _) | Tk::Proj(_, e) => self.around(e),
                _ => false,
            }
        }
        fn adt(&mut self, d: u32) {
            let (g, i) = (self.g, d as usize);
            let a = &g.adts[i];
            if self.state.get(i) == 2 {
                return;
            }
            if self.state.get(i) == 1 {
                let from = self.around.iter().position(|x| *x == d).unwrap();
                crate::layouts::recursive_types(g, self.around[from..].to_vec(), a);
            }
            *self.state.at(i) = 1;
            self.around.push(d);
            if a.state != 2 {
                ceval::fields(g, d as usize);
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
    for i in b..g.adts.len() {
        if g.adts[i].np != 0 {
            s.adt(i as u32);
        }
    }
}

/// The bounds of an impl of `Drop` must follow from those of the type.
pub fn drop_bounds(g: &'static G, fx: &mut fx::Fx) {
    for i in g.base.adts as usize..g.adts.len() {
        fx.alone(|fx| {
            let a = &g.adts[i];
            if a.derive >> COPY.bits() & 1 != 0
                && g.nd(if a.np == 0 {
                    a.ty
                } else {
                    g.intern_app(i as u32, &params(a.np))
                }) == 2
            {
                crate::derives::not_copy(g, a.tok, "a field needs drop").raise();
            }
            if a.drop != 0 {
                let im = &g.timpls[a.drop as usize - 1];
                same_bounds(g, fx, a, im);
                same_sizes(g, i as u32, im);
            }
        });
    }
}

/// A value is moved out of a packed struct to be dropped: its last field must have a size, unless there is nothing to
/// drop.
#[cold]
pub fn packed_tail(g: &G, a: &Adt) {
    let mut t = g.fields[(a.f0 + a.nf) as usize - 1].ty;
    let mut drops = g.nd(t) != 0;
    // What ends in a parameter may have to be dropped, also if this program has no `Drop`.
    while let Tk::App(d, s, n) = g.tys[t as usize] {
        if d == g.lang[La::MANUALLY as usize] {
            return;
        }
        let d = &g.adts[d as usize];
        t = g.subst(g.fields[(d.f0 + d.nf) as usize - 1].ty, g.tylist.slice(s as usize, n as usize));
    }
    drops |= matches!(g.tys[t as usize], Tk::Param(_) | Tk::Proj(..));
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
    if a.repr & attr::C != 0 && a.repr >> attr::INT != 0 && vs.iter().all(|v| v.kind == 2) {
        fail(attr::attr_of(g, a.tok - 1, "repr"), "conflicting representation hints");
    }
    if vs.iter().all(|v| v.tok == 0) {
        return;
    }
    if vs[0].state == 3 {
        return wide_discs(g, a);
    }
    let mut l: Vec<i64> = vs.iter().map(|v| v.disc).collect();
    l.sort_unstable();
    if l.windows(2).any(|w| w[0] == w[1]) {
        let all: Vec<i64> = vs.iter().map(|v| v.disc).collect();
        same_discs(g, a, &all, |disc| {
            if a.repr >> attr::INT == t::U64 || a.repr >> attr::INT == t::USIZE {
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
                if a.repr >> attr::INT == t::U128 {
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
