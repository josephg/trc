//! The lints `improper_ctypes` and `improper_ctypes_definitions`: types of which C knows nothing in the signatures of C
//! fns. Only read if something asks for it, see lint.rs. In doubt a type is one that C knows.
use crate::lex::Token;
use crate::{
    attr,
    glob::*,
    lex::{k, kw, odd, s, tok},
    lint::l,
};

struct Types<'a> {
    g: &'a G,
    /// Is it a fn with a body? A pointer that is made here may point to anything with a size.
    own: bool,
    seen: Vec<Ty>,
}
/// What is wrong with a type.
enum Bad {
    No,
    /// Nothing but `PhantomData`.
    Phantom,
    Type(String),
}
use Bad::*;

pub fn read(g: &G) -> Vec<(u32, u8, String)> {
    let mut found = vec![];
    // Where something has no layout, that is an error of its own.
    for i in g.base.fns as usize..g.fns.len() {
        if let Ok(l) = guard(|| signature(g, &g.fns[i])) {
            found.extend(l);
        }
    }
    for i in g.base.aliases as usize..g.aliases.len() {
        if let Ok(Some(x)) = guard(|| alias(g, &g.aliases[i])) {
            found.push(x);
        }
    }
    for i in g.base.consts as usize..g.consts.len() {
        if let Ok(Some(x)) = guard(|| foreign_static(g, &g.consts[i])) {
            found.push(x);
        }
    }
    found
}
/// A pointer to a C fn that has a name.
fn alias(g: &G, a: &Alias) -> Option<(u32, u8, String)> {
    if a.ty == NONE || a.ty == 0 || !g.mine(a.tok) || !g.lint.wants(l::improper_ctypes_definitions) {
        return None;
    }
    pointers(g, a.ty)
        .map(|n| (a.tok, l::improper_ctypes_definitions, format!("`extern` fn uses type `{n}`, which is not FFI-safe")))
}
/// `t`, if it is an `Option` or the like of a pointer to a parameter of `f` that may have no size: it may be a wide
/// one.
fn maybe_wide(g: &G, f: &Func, t: Ty) -> Option<String> {
    let Tk::App(a, s, 1) = g.tys[(t & BASE) as usize] else {
        return None;
    };
    let to = g.tylist[s as usize];
    if mods(t) != 0 || !g.adts[a as usize].is_enum() || !is_ptr(to) || f.gt & !GC == 0 {
        return None;
    }
    let to = g.deref(to).1;
    let (0, Tk::Param(i)) = (mods(to), g.tys[(to & BASE) as usize]) else {
        return None;
    };
    let mut names = vec![];
    for q in [f.igt, f.gt] {
        if q != 0 {
            g.generics(q, |n, _| names.push(n));
        }
    }
    let name = names.get(i as usize)?;
    let mut q = f.gt & !GC;
    while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) {
        if g.tok(q) == odd::QUEST && g.tok(q + 1) == tok(k::IDENT, s::SIZED) {
            // Back over other bounds to `T:`.
            let mut p = q;
            while !matches!(g.tok(p).kind(), k::COLON | k::LP | k::SEMI) {
                p -= 1;
            }
            if g.tok(p - 1) == tok(k::IDENT, *name) {
                return Some(g.tyname(t).replace(&g.tyname(to), g.name(*name)));
            }
        }
        q += 1;
    }
    None
}
fn foreign_static(g: &G, c: &Konst) -> Option<(u32, u8, String)> {
    if c.import & attr::EXT == 0 || c.ty == NONE || !g.lint.wants(l::improper_ctypes) {
        return None;
    }
    let mut x = Types { g, own: false, seen: vec![] };
    let r = x.of(c.ty);
    x.name(r, c.ty)
        .map(|n| (c.tok + 1, l::improper_ctypes, format!("`extern` block uses type `{n}`, which is not FFI-safe")))
}
fn signature(g: &G, f: &Func) -> Vec<(u32, u8, String)> {
    let mut found = vec![];
    if f.sig == 0 || g.tok(f.sig).kind() != k::LP {
        return found;
    }
    let own = f.body != 0 || !f.home.is_own();
    let (lint, what) = if own {
        (l::improper_ctypes_definitions, "fn")
    } else {
        (l::improper_ctypes, "block")
    };
    if !g.lint.wants(lint) || f.asyn {
        return found;
    }
    let mut said = |q: u32, name: String| {
        found.push((q, lint, format!("`extern` {what} uses type `{name}`, which is not FFI-safe")))
    };
    let params = g.tylist.slice(f.params as usize, f.nparams as usize);
    if !f.cabi {
        // Pointers to C fns among what a fn of Rust takes.
        if own {
            for (n, t) in params.iter().enumerate() {
                if let Some(x) = pointers(g, *t) {
                    said(place(g, f, n), x);
                }
            }
        }
        return found;
    }
    for (n, t) in params.iter().enumerate() {
        let mut c = Types { g, own, seen: vec![] };
        let r = if let (0, Tk::Array(..)) = (mods(*t), g.tys[(*t & BASE) as usize]) {
            Type(g.tyname(*t))
        } else if let Some(x) = maybe_wide(g, f, *t) {
            Type(x)
        } else {
            c.of(*t)
        };
        if let Some(x) = c.name(r, *t) {
            said(place(g, f, n), x);
        }
    }
    if f.ret == t::UNIT {
        return found;
    }
    let mut c = Types { g, own, seen: vec![] };
    let r = if let Some(x) = maybe_wide(g, f, f.ret) {
        Type(x)
    } else {
        c.of(f.ret)
    };
    if let Some(x) = c.name(r, f.ret) {
        let e = f.sig + g.tok(f.sig).payload() + 1;
        said(if g.tok(e) == k::ARROW { e + 1 } else { f.sig }, x);
    }
    found
}
/// The type of the `n`th parameter, `self` included.
fn place(g: &G, f: &Func, n: usize) -> u32 {
    let (mut q, end) = (f.sig + 1, f.sig + g.tok(f.sig).payload());
    for _ in 0..n {
        if q < end {
            q = g.skip_field(q, end);
        }
    }
    let next = if q < end { g.skip_field(q, end) } else { q };
    (q..next).find(|p| g.tok(*p) == k::COLON).map_or(q.min(end), |p| p + 1)
}
/// What is wrong in the first pointer to a C fn in `t`.
fn pointers(g: &G, t: Ty) -> Option<String> {
    let b = t & BASE;
    if b & LOCAL != 0 {
        return None;
    }
    let any = |a: u32, n: u32| g.tylist.slice(a as usize, n as usize).iter().find_map(|x| pointers(g, *x));
    match g.tys[b as usize] {
        Tk::Ptr(e) | Tk::Slice(e) | Tk::Array(e, _) => pointers(g, e),
        Tk::Tuple(a, n) | Tk::App(_, a, n) => any(a, n),
        Tk::FnPtr(l, _) if g.ptr_sig(l).2 & 1 != 0 => {
            let mut c = Types { g, own: true, seen: vec![] };
            let r = c.of(b);
            c.name(r, b)
        }
        _ => None,
    }
}

impl Types<'_> {
    fn name(&self, r: Bad, t: Ty) -> Option<String> {
        match r {
            No => None,
            Phantom => Some(self.g.tyname(t)),
            Type(x) => Some(x),
        }
    }
    fn of(&mut self, t: Ty) -> Bad {
        let g = self.g;
        if t & BASE & LOCAL != 0 {
            return No;
        }
        if is_ptr(t) {
            let (kind, to) = g.deref(t);
            // `*const ()` is what many write for `void *`.
            if kind > 2 && to == t::UNIT {
                return No;
            }
            if self.own && !g.no_size(to) {
                return No;
            }
            return self.of(to);
        }
        // A type may go on for ever, with other arguments each time.
        if self.seen.contains(&t) || self.seen.len() > 200 {
            return No;
        }
        self.seen.push(t);
        let bad = || Type(g.tyname(t));
        match g.tys[t as usize] {
            Tk::Prim => {
                if t == t::CHAR || t == t::STR || t == t::UNIT {
                    bad()
                } else {
                    No
                }
            }
            Tk::Tuple(..) | Tk::Slice(_) | Tk::Dyn(..) | Tk::Closure(..) => bad(),
            Tk::Array(e, _) => self.of(e),
            Tk::Proj(it, _) if g.opaque(it) => bad(),
            Tk::FnPtr(l, _) => {
                let (p, r, m) = g.ptr_sig(l);
                if m & 1 == 0 {
                    return bad();
                }
                for x in p {
                    if let Type(n) = self.of(*x) {
                        return Type(n);
                    }
                }
                if r == t::UNIT {
                    No
                } else {
                    self.of(r)
                }
            }
            Tk::Struct(a) | Tk::Enum(a) => self.adt(t, a, &[]),
            Tk::App(a, s, n) => self.adt(t, a, g.tylist.slice(s as usize, n as usize)),
            _ => No,
        }
    }
    fn adt(&mut self, t: Ty, a: u32, args: &[Ty]) -> Bad {
        let g = self.g;
        let lang = |x: La| g.lang[x as usize] != 0 && a == g.lang[x as usize];
        let ad = &g.adts[a as usize];
        let bad = || Type(g.tyname(t));
        if g.is_box(t) {
            let x = g.boxed(t);
            return if self.own && !g.no_size(x) { No } else { bad() };
        }
        if lang(La::PHANTOM) {
            return Phantom;
        }
        if non_zero(g, a) {
            return args.first().map_or(No, |x| self.of(*x));
        }
        if ad.repr & attr::FOREIGN != 0 {
            return No;
        }
        crate::ceval::fields(g, a);
        let ad = &g.adts[a as usize];
        if ad.is_enum() {
            if ad.nvariants == 0 {
                return No;
            }
            if ad.repr & (attr::C | attr::TRANSPARENT) == 0 && ad.repr >> attr::INT == 0 {
                // `Option` and the like of something that is never null.
                return match self.nullable(ad, args) {
                    Some(x) => self.of(if g.is_box(x) { g.boxed(x) } else { x }),
                    None => bad(),
                };
            }
            for v in g.variants.slice(ad.variants as usize, ad.nvariants as usize) {
                if let Type(x) = self.fields(v.fields, v.nfields, args, false) {
                    return Type(x);
                }
            }
            return No;
        }
        if ad.repr & (attr::C | attr::TRANSPARENT) == 0 {
            return bad();
        }
        if ad.nfields == 0 {
            return bad();
        }
        self.fields(ad.fields, ad.nfields, args, ad.repr & attr::TRANSPARENT != 0)
    }
    fn fields(&mut self, f: u32, n: u32, args: &[Ty], transparent: bool) -> Bad {
        let g = self.g;
        let mut all = n != 0;
        let l: Vec<Ty> = g
            .fields
            .slice(f as usize, n as usize)
            .iter()
            .map(|x| g.subst(x.ty, args))
            .collect();
        for x in l {
            if x == t::UNIT {
                all = false;
                continue;
            }
            // Of a transparent one only what is not empty is passed.
            if transparent && n > 1 && g.plain(x) && !g.no_size(x) && g.layout(x).size == 0 {
                continue;
            }
            match self.of(x) {
                No => all = false,
                Phantom => {}
                Type(x) => return Type(x),
            }
        }
        if all {
            Phantom
        } else {
            No
        }
    }
    /// What an enum with two variants holds, if one is empty and the content of the other is never null.
    fn nullable(&self, ad: &Adt, args: &[Ty]) -> Option<Ty> {
        let g = self.g;
        if ad.nvariants != 2 || ad.repr != 0 {
            return None;
        }
        let v = g.variants.slice(ad.variants as usize, 2);
        let field = |i: u32| g.subst(g.fields[i as usize].ty, args);
        let empty = |x: Ty| mods(x) == 0 && g.plain(x) && !g.no_size(x) && g.layout(x).size == 0;
        let (one, other) = if v[0].nfields == 1 && !empty(field(v[0].fields)) {
            (v[0], v[1])
        } else if v[1].nfields == 1 {
            (v[1], v[0])
        } else {
            return None;
        };
        if other.nfields > 1 || other.nfields == 1 && !empty(field(other.fields)) {
            return None;
        }
        let x = field(one.fields);
        self.never_null(x).then_some(x)
    }
    fn never_null(&self, x: Ty) -> bool {
        let g = self.g;
        if x & BASE & LOCAL != 0 {
            return true;
        }
        if is_ptr(x) {
            return g.deref(x).0 < 3;
        }
        match g.tys[x as usize] {
            Tk::FnPtr(_, _) | Tk::Param(_) => true,
            Tk::Proj(it, _) => !g.opaque(it),
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => {
                let args = if let Tk::App(_, s, n) = g.tys[x as usize] {
                    g.tylist.slice(s as usize, n as usize)
                } else {
                    &[]
                };
                let ad = &g.adts[a as usize];
                if g.is_box(x) || g.lang[La::NON_NULL as usize] == a || non_zero(g, a) || promised(g, ad) {
                    return true;
                }
                // The only field that is not empty.
                ad.repr & attr::TRANSPARENT != 0 && g.lang[La::UNSAFE_CELL as usize] != a && {
                    crate::ceval::fields(g, a);
                    let ad = &g.adts[a as usize];
                    g.fields
                        .slice(ad.f0 as usize, ad.nf as usize)
                        .iter()
                        .any(|f| self.never_null(g.subst(f.ty, args)))
                }
            }
            _ => false,
        }
    }
}
fn non_zero(g: &G, a: u32) -> bool {
    g.lang[La::NON_ZERO as usize] == a
}
/// `#[rustc_nonnull_optimization_guaranteed]`.
fn promised(g: &G, a: &Adt) -> bool {
    let mut q = a.tok;
    while q > 0 && !matches!(g.tok(q), x if x == kw(s::STRUCT)) {
        if a.tok - q > 3 {
            return false;
        }
        q -= 1;
    }
    crate::collect::item_attr(g, q, "rustc_nonnull_optimization_guaranteed").is_some()
}
