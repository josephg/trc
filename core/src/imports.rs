//! Resolves `use` declarations, in rounds: first what each import finds, given what is known so far, then the results
//! are entered, both in parallel. What an import finds in a round does not depend on the others in it, so the order of
//! work does not matter.
use crate::marks::Extent;
use crate::{glob::*, lex::*, mac::MACSYM};

/// Not known yet: something that is not resolved could still turn up under the name, or hide what is there.
const WAIT: Def = UNSURE;
/// An import that is not done: its index, and what it found so far, per namespace. `NO`: nothing, for good. `ok`: some
/// of it may be seen wherever the import may.
#[derive(Clone, Copy)]
struct Open {
    i: u32,
    found: [Def; 2],
    ok: bool,
}
const NO: Def = Def::of_bits(NONE - 1);

/// What is left to do, globs apart from the others; imports that name nothing, and that say `pub` of something private;
/// how many have been seen.
#[derive(Default)]
pub struct Imports {
    more: Vec<Open>,
    globs: Vec<u32>,
    none: Vec<u32>,
    wide: Vec<u32>,
    n: usize,
    // with a glob of this crate in a module that has others
    several: bool,
    // something was entered in a round that was not strict: more than that may have been meant
    loose: bool,
    // items of the library that need no feature
    fine: Fine,
}
#[derive(Default)]
struct Fine([std::sync::atomic::AtomicU32; 32]);
impl Fine {
    /// Rejects an import at `q` of `x`, or through it, if that is an item of a library that needs a feature.
    fn look(&self, g: &G, x: Def, q: u32) {
        let at = &self.0[x.bits().wrapping_mul(0x9E37_79B9) as usize >> 27 & 31];
        if at.load(std::sync::atomic::Ordering::Relaxed) == x.bits() || !crate::collect::older(g, x) {
            return;
        }
        crate::collect::stable(g, x, q);
        // What a macro of a library names says nothing about others.
        if g.own(q) && crate::collect::by_hand(g, q) {
            at.store(x.bits(), std::sync::atomic::Ordering::Relaxed);
        }
    }
    /// The same for `x` that import `im` names, and all modules before it.
    fn path(&self, g: &G, im: &Import, x: Def) {
        self.look(g, x, im.tok);
        let mut up = im.up;
        if up != 0 && g.staged.peek() > g.old.modules && crate::collect::through(g, x) {
            return;
        }
        while up != 0 {
            let st = g.steps[up as usize - 1];
            let x = path(g, im.module, up, false);
            if x.is_some() && x != WAIT {
                self.look(g, x, st.tok);
            }
            up = st.up;
        }
    }
}

/// In a round that is not strict: does it still wait for what another import will define? That goes before all that
/// globs bring, so the first round of that kind takes only names that no import has. Often it is enough: `pub use lib
/// as path; pub use fill::*;` with a glob in `fill` that needs `path`.
static CAREFUL: [std::sync::atomic::AtomicBool; crate::shared::CRATES] =
    [const { std::sync::atomic::AtomicBool::new(false) }; crate::shared::CRATES];
/// A definition, and where it is visible under the name that was looked up.
type Seen = (Def, u32);
/// What `sym` is in module `m` for module `from`: nothing if it is private there. `strict`: `WAIT` if that may change;
/// otherwise whatever is found now.
fn look(g: &G, m: u32, sym: u32, ns: usize, strict: bool, from: u32) -> Seen {
    if m == 0 {
        if let Some(r) = g.root15(from).filter(|r| *r != 0) {
            let x = look(g, r, sym, ns, strict, from);
            if x.0.is_some() {
                return x;
            }
        }
        return (if ns == 0 { g.outside(from, sym) } else { Def::NONE }, 0);
    }
    let e = g.names.get(m, sym);
    let r = if ns == 0 { (e.ty, e.tvis) } else { (e.val, e.vvis) };
    let x = &g.modules[m as usize];
    let r = if r.0.is_some() && dk(r.0) != d::IMPORT {
        r
    } else if r.0.is_some() && (strict || CAREFUL[g.win.no as usize].load(std::sync::atomic::Ordering::Relaxed)) {
        return (WAIT, 0);
    } else if x.globs != 0 {
        if !g.mac.awaited.is_empty()
            && g.mac.awaited.contains(&(m, sym))
            && !g.mac.last.load(std::sync::atomic::Ordering::Relaxed)
        {
            return (WAIT, 0);
        }
        if strict {
            g.lookup_globs::<true, true>(m, sym, ns, from)
        } else {
            g.lookup_globs::<false, true>(m, sym, ns, from)
        }
    } else if strict && x.open != 0 {
        (WAIT, 0)
    } else {
        (Def::NONE, 0)
    };
    if g.sees(r.1, from) {
        r
    } else {
        (Def::NONE, 0)
    }
}
/// `sym` at the start of a path that a macro of edition 2015 has written into a crate of another, whose root is `r`.
#[cold]
fn first15(g: &G, r: u32, m: u32, sym: u32, ns: usize, strict: bool) -> Seen {
    match look(g, r, sym, ns, strict, m) {
        (Def::NONE, _) if ns == 0 => (
            match g.outside(m, sym) {
                Def::NONE => g.global(m, sym),
                x => x,
            },
            0,
        ),
        x => x,
    }
}
/// `sym`, not qualified, in namespace `ns`.
fn first(g: &G, m: u32, sym: u32, ns: usize, strict: bool) -> Seen {
    if !matches!(sym, s::CRATE | s::SELF | s::SUPER | s::UNDERSCORE) {
        if let Some(r) = g.root15(m) {
            return match look(g, r, sym, ns, strict, m) {
                (Def::NONE, _) if ns == 0 => (g.global(m, sym), 0),
                x => x,
            };
        }
    }
    // Blocks see what is around them.
    if g.modules[m as usize].block && !matches!(sym, s::CRATE | s::SELF | s::SUPER | s::UNDERSCORE) {
        let r = look(g, m, sym, ns, strict, m);
        return if r.0.is_some() {
            r
        } else {
            first(g, g.modules[m as usize].parent, sym, ns, strict)
        };
    }
    match sym {
        s::CRATE | s::SELF | s::SUPER => (g.first(m, sym, ns), 0),
        // `::`
        s::UNDERSCORE => (mkdef(d::MOD, 0), 0),
        _ => match look(g, m, sym, ns, strict, m) {
            (Def::NONE, _) => (
                match if ns == 0 { g.global(m, sym) } else { Def::NONE } {
                    Def::NONE => g.in_prel(m, sym, ns),
                    r => r,
                },
                0,
            ),
            r => r,
        },
    }
}
fn member(g: &G, x: Def, sym: u32, ns: usize, strict: bool, from: u32) -> Seen {
    if dk(x) == d::MOD {
        let r = look(g, di(x) as u32, sym, ns, strict, from);
        return if ns == 1 && matches!(dk(r.0), d::CTOR | d::VARIANT) && g.no_value(r.0, from) {
            (Def::NONE, 0)
        } else {
            r
        };
    }
    // Variants are as visible as their enum.
    match g.member(x, sym, ns, from) {
        r if dk(r) == d::VARIANT && ns == 1 && g.no_value(r, from) => (Def::NONE, 0),
        r if dk(r) == d::VARIANT => (r, g.adts[g.variants[di(r)].adt].vis),
        r => (r, 0),
    }
}
/// The module from which the name at `q` in module `m` is seen.
fn from(g: &G, q: u32, m: u32) -> u32 {
    if q < crate::load::X0 || !g.mac.decls.peek() {
        m
    } else {
        g.site(q, m)
    }
}
/// What the path in module `m` that ends with step `i` (+ 1) names, perhaps nothing.
pub fn path(g: &G, m: u32, i: u32, strict: bool) -> Def {
    let st = g.steps[i as usize - 1];
    let old = if st.up == 0 || g.steps[st.up as usize - 1].sym == s::UNDERSCORE {
        g.virt15(m, st.tok)
    } else {
        None
    };
    let r = if let Some(r) = old {
        first15(g, r, m, st.sym, 0, strict).0
    } else if st.up == 0 {
        first(g, g.near(st.tok, m, st.sym), st.sym, 0, strict).0
    } else {
        let x = path(g, m, st.up, strict);
        if x.is_none() || x == WAIT {
            return x;
        }
        if st.sym == s::SUPER {
            if !matches!(g.steps[st.up as usize - 1].sym, s::SUPER | s::SELF) {
                return Def::NONE;
            }
            g.up(x)
        } else {
            member(g, x, st.sym, 0, strict, from(g, st.tok, m)).0
        }
    };
    if dk(r) != d::ALIAS {
        return r;
    }
    match alias_target(g, r) {
        Def::NONE if strict => WAIT,
        r => r,
    }
}
/// Alias to a nominal type used as a path prefix; only simple path aliases can be prefixes.
fn alias_target(g: &G, a: Def) -> Def {
    let al = &g.aliases[AliasId::of(a)];
    let (mut p, mut cur) = (al.tok, Def::NONE);
    for hop in 0.. {
        let t = g.tok(p);
        if !matches!(t.kind(), k::IDENT | k::KW) || hop > 64 {
            return Def::NONE;
        }
        cur = if hop == 0 {
            g.first(al.module, t.payload(), 0)
        } else {
            g.member(cur, t.payload(), 0, al.module)
        };
        if g.tok(p + 1) != k::PATH {
            break;
        }
        p += 2;
    }
    if dk(cur) == d::ALIAS && di(cur) != di(a) {
        alias_target(g, cur)
    } else {
        cur
    }
}
/// Where a module, enum or trait is visible by its own definition. Only that counts for `E::{self}`, not how the path
/// leads there.
#[cold]
fn own_vis(g: &G, x: Def) -> Option<u32> {
    let (m, name) = match dk(x) {
        d::MOD => {
            let m = &g.modules[di(x)];
            (m.parent, m.name)
        }
        d::TRAIT => {
            let t = &g.traits[TraitId::at(di(x) as u32)];
            (t.module, t.name)
        }
        d::TYPE => {
            let a = g.adt(x.ty()).filter(|a| a.is_enum())?;
            (a.module, a.name)
        }
        _ => return None,
    };
    let e = g.names.get(m, name);
    (e.ty == x).then_some(e.tvis)
}
/// Is `m` a crate, and may a `pub use` pass on the name that an `extern crate` gave it? That is a lint,
/// `pub_use_of_private_extern_crate`.
#[cold]
fn lent_crate(g: &G, m: u32) -> bool {
    g.crates.iter().any(|c| c.root == m) && crate::opts::lint_named(g, "pub_use_of_private_extern_crate")
}
/// What import `im` finds in both namespaces. `last`: the path before the last name, which imports of one `use` share,
/// and what it is.
fn find(g: &G, im: &Import, strict: bool, last: &mut ((u32, u32), Def)) -> [Seen; 2] {
    let whole = im.flags & GLOB != 0 || matches!(im.sym, s::CRATE | s::SELF | s::SUPER);
    let m = im.module;
    if im.up == 0 || g.steps[im.up as usize - 1].sym == s::UNDERSCORE {
        if let Some(r) = g.virt15(m, im.tok) {
            let r = [0, 1].map(|ns| first15(g, r, m, im.sym, ns, strict));
            return if whole {
                [
                    (
                        if dk(r[0].0) == d::ALIAS {
                            alias_target(g, r[0].0)
                        } else {
                            r[0].0
                        },
                        0,
                    ),
                    (Def::NONE, 0),
                ]
            } else {
                r
            };
        }
    }
    if im.up == 0 {
        let m = g.near(im.tok, m, im.sym);
        if !whole {
            return [first(g, m, im.sym, 0, strict), first(g, m, im.sym, 1, strict)];
        }
        let r = first(g, m, im.sym, 0, strict).0;
        return [(if dk(r) == d::ALIAS { alias_target(g, r) } else { r }, 0), (Def::NONE, 0)];
    }
    // `extern crate` means no name in the root, and also a crate that has no name here (`--extern noprelude:`).
    if im.flags & XCRATE != 0 && (g.e15.1 || im.sym == s::ALLOC || g.outside(m, im.sym).is_none()) {
        let x = g.krate(m, im.sym);
        if x.is_some() {
            return [(x, 0), (Def::NONE, 0)];
        }
    }
    if last.0 != (im.module, im.up) {
        *last = ((im.module, im.up), path(g, im.module, im.up, strict));
    }
    let x = last.1;
    if x.is_none() || x == WAIT {
        return [(x, 0); 2];
    }
    if im.sym == s::SUPER {
        return [
            (
                if matches!(g.steps[im.up as usize - 1].sym, s::SUPER | s::SELF) {
                    g.up(x)
                } else {
                    Def::NONE
                },
                0,
            ),
            (Def::NONE, 0),
        ];
    }
    // Variants are types too.
    if dk(x) == d::TYPE && !whole {
        return [0, 1].map(|ns| match member(g, x, im.sym, ns, strict, from(g, im.tok, m)) {
            r if ns == 1 || dk(r.0) == d::VARIANT => r,
            _ => (Def::NONE, 0),
        });
    }
    let a = if dk(x) == d::TYPE {
        (Def::NONE, 0)
    } else {
        member(g, x, im.sym, 0, strict, from(g, im.tok, m))
    };
    if whole {
        return [(if dk(a.0) == d::ALIAS { alias_target(g, a.0) } else { a.0 }, a.1), (Def::NONE, 0)];
    }
    [a, member(g, x, im.sym, 1, strict, from(g, im.tok, m))]
}
impl Open {
    /// Enters what was found just now. `fin`: nothing else will ever be defined. Returns false if the name is taken.
    fn settle(&mut self, g: &G, new: [Seen; 2], fin: bool, any: &mut bool, fine: &Fine) -> bool {
        let im = &g.imports[self.i as usize];
        // As rustc does it: the value counts if there is one.
        let x = if new[1].0.is_some() { new[1].0 } else { new[0].0 };
        if x != WAIT && im.module >= g.root.peek() && im.flags & XCRATE == 0 && crate::collect::older(g, x) {
            fine.path(g, im, x);
        }
        let mut ok = true;
        let e = g.names.at(im.module, im.name);
        for ns in 0..2 {
            let (x, v) = new[ns];
            if self.found[ns].is_some() || x == WAIT || x.is_none() && !fin {
                continue;
            }
            let slot = im.name != s::UNDERSCORE && !(ns == 1 && im.flags & TYPE_ONLY != 0);
            *any = true;
            if x.is_none() {
                self.found[ns] = NO;
                if slot {
                    e.release(ns);
                }
                continue;
            }
            self.found[ns] = x;
            let v = if im.flags & TYPE_ONLY != 0 && im.name != s::UNDERSCORE && !g.is_visible(v, im.vis) {
                own_vis(g, x).unwrap_or(v)
            } else {
                v
            };
            // `self` and `super` are names within the crate only, but for its root.
            let v = if matches!(im.sym, s::SELF | s::SUPER) && dk(x) == d::MOD && di(x) as u32 != g.root.peek() {
                g.root.peek()
            } else {
                v
            };
            // Not visible in more places than what it names.
            let v = if im.vis == im.module
                || g.is_visible(v, im.vis)
                || ns == 0 && dk(x) == d::MOD && lent_crate(g, di(x) as u32)
                || by_glob(g, im, x, ns)
            {
                self.ok = true;
                im.vis
            } else {
                v
            };
            if ns == 0 && dk(x) == d::TRAIT && g.fn_ptr_trait(TraitId::at(di(x) as u32)) && !g.in_core(im.module) {
                g.needs(im.tok, crate::mac::FNSTATIC);
            }
            if ns == 0 && dk(x) == d::TRAIT {
                let e = g.names.at(im.module, SCOPE | di(x) as u32);
                e.widen(g, 0, x, v);
                // Under another name than its own: see `G::outrun`.
                if im.name != g.traits[TraitId::at(di(x) as u32)].name {
                    e.widen(g, 1, x, v);
                }
            }
            if !slot {
                continue;
            }
            if !e.define(ns, x, v) {
                ok = false;
            }
            if ns == 1 && matches!(dk(x), d::CONST | d::CTOR | d::VARIANT) {
                g.mark(im.name, 1);
            }
        }
        ok
    }
    fn nothing(&self) -> bool {
        self.found.iter().all(|x| matches!(*x, Def::NONE | NO))
    }
    fn done(&self, g: &G) -> bool {
        self.found[0].is_some() && (self.found[1].is_some() || g.imports[self.i as usize].flags & TYPE_ONLY != 0)
    }
}
impl Imports {
    /// Resolves as many as possible. `fin`: all other names are known.
    pub fn resolve(&mut self, g: &G, fin: bool) {
        for i in self.n..g.imports.len() {
            let im = &g.imports[i];
            if im.flags & GLOB == 0 {
                self.more.push(Open { i: i as u32, found: [Def::NONE; 2], ok: false });
            } else {
                g.modules.at(im.module as usize).open += 1;
                self.globs.push(i as u32);
            }
        }
        self.n = g.imports.len();
        let mut strict = true;
        while !self.more.is_empty() || !self.globs.is_empty() {
            // All are looked up before any name is entered: what one finds must not depend on those before it.
            let mut last = ((NONE, 0), Def::NONE);
            let mut look = |i: u32| find(g, &g.imports[i as usize], strict, &mut last);
            let found: Vec<_> = self.more.iter().map(|o| look(o.i)).collect();
            let targets: Vec<Def> = self.globs.iter().map(|i| look(*i)[0].0).collect();
            let traits = found.iter().filter(|x| dk(x[0].0) == d::TRAIT).count();
            g.names.get_mut().reserve(traits);
            let mut any = false;
            let mut twice = vec![];
            for (mut o, new) in std::mem::take(&mut self.more).into_iter().zip(found) {
                if !o.settle(g, new, fin && strict, &mut any, &self.fine) {
                    twice.push(o.i);
                }
                if !o.done(g) {
                    self.more.push(o);
                } else if o.nothing() {
                    self.none.push(o.i);
                } else if !o.ok {
                    self.wide.push(o.i);
                }
            }
            if !twice.is_empty() {
                self.twice(g, &twice);
            }
            let mut targets = targets.into_iter();
            self.globs.retain(|i| {
                let x = targets.next().unwrap();
                if x.is_none() || x == WAIT {
                    return true;
                }
                let im = &g.imports[*i as usize];
                if x == mkdef(d::MOD, im.module) {
                    let start = crate::spans::path_start(g, im.tok);
                    CompileError::new(start, format!("unresolved import `{}`", path_of(g, im)))
                        .marking(Extent::Import)
                        .label("cannot glob-import a module into itself")
                        .raise();
                }
                if im.module >= g.root.peek() && crate::collect::older(g, x) {
                    self.fine.path(g, im, x);
                }
                let m = g.modules.at(im.module as usize);
                self.several |= m.globs != 0;
                m.globs = g.globs.push(Glob { target: x, vis: im.vis, next: m.globs }) + 1;
                m.open -= 1;
                any = true;
                false
            });
            let careful = CAREFUL[g.win.no as usize].load(std::sync::atomic::Ordering::Relaxed);
            if !any && !strict && !careful {
                break;
            }
            self.loose |= any && !strict;
            CAREFUL[g.win.no as usize].store(strict && !any, std::sync::atomic::Ordering::Relaxed);
            strict = any;
        }
    }
    /// Rejects those that name neither anything nor a macro.
    pub fn check(&self, g: &G) {
        // Names that this crate does not have are in none of its imports, unless a macro of another one made them.
        let made = g.mac.taken.load(std::sync::atomic::Ordering::Relaxed) != 0;
        let has = |n: &str| {
            if made {
                g.syms.find(n)
            } else {
                g.syms.occurs(n).then(|| g.syms.find(n).unwrap())
            }
        };
        let cp = has("ConstParamTy_");
        let n = has("intrinsics");
        if cp.is_some() || n.is_some() {
            let n = n.unwrap_or(NONE);
            for i in 0..g.imports.len() {
                let im = &g.imports[i];
                if Some(im.sym) == cp {
                    g.needs(im.tok, crate::mac::CPTT);
                }
                if im.up == 0 || im.sym != n && g.steps[im.up as usize - 1].sym != n || g.in_core(im.module) {
                    continue;
                }
                let x = path(g, im.module, im.up, false);
                let y = if dk(x) == d::MOD && im.sym == n {
                    member(g, x, n, 0, false, im.module).0
                } else {
                    Def::NONE
                };
                if dk(y) == d::MOD && g.gated(di(y) as u32, NONE) || dk(x) == d::MOD && g.gated(di(x) as u32, im.sym) {
                    if g.own(im.tok) {
                        fail(
                            im.tok,
                            format!("use of unstable library feature `core_intrinsics`: `{}`", g.name(im.sym)),
                        );
                    }
                }
                if dk(x) == d::MOD {
                    g.by_accident(di(x) as u32, im.sym, im.tok);
                }
            }
        }
        let left = self.more.iter().filter(|o| o.nothing()).map(|o| o.i);
        let bad: Vec<u32> = left
            .chain(self.none.iter().copied())
            .filter(|i| {
                let im = &g.imports[*i as usize];
                (if im.name == s::UNDERSCORE {
                    !unnamed_macro(g, im)
                } else {
                    g.names.get(im.module, MACSYM | im.name).ty.is_none()
                }) && !attribute(g, im)
            })
            .chain(self.globs.iter().copied())
            .collect();
        if let Some(i) = bad.iter().copied().min() {
            if g.lenient.on {
                g.all_unresolved(&bad);
            } else {
                unresolved(g, &g.imports[cause(g, i, &bad) as usize]);
            }
        }
        if self.loose {
            g.alone(|| self.again(g));
        }
        if g.e15.0 && g.root.peek() != 0 && !crate::inside() {
            g.alone(|| twice15(g));
        }
        if g.e15.0 {
            for i in 0..g.imports.len() {
                g.alone(|| bare15(g, &g.imports[i]));
            }
        }
        if g.globs.len() != 0 || g.mac.taken.load(std::sync::atomic::Ordering::Relaxed) != 0 {
            let mut seen = (NONE, NONE);
            for i in 0..g.imports.len() {
                let im = &g.imports[i];
                if im.module < g.root.peek()
                    || g.modules[im.module as usize].globs == 0
                        && !g.modules[im.module as usize].block
                        && !by_macro(g, im.module, first_name(g, im))
                    || im.flags & XCRATE != 0
                    || im.up != 0 && (im.up, im.name) == seen
                {
                    continue;
                }
                seen = (im.up, im.name);
                let (mut up, mut sym, mut tok) = (im.up, im.sym, im.tok);
                while up != 0 {
                    let st = g.steps[up as usize - 1];
                    (up, sym, tok) = (st.up, st.sym, st.tok);
                }
                let alone = im.up == 0 && im.flags & GLOB == 0;
                if (0..if alone { 2 } else { 1 }).any(|ns| {
                    doubtful(g, g.near(tok, im.module, sym), sym, ns, tok, im.flags & GLOB == 0 && im.name == sym)
                }) {
                    g.fault(CompileError::new(tok, format!("`{}` is ambiguous", g.name(sym))));
                }
            }
        }
        // Only in a module with several globs can they clash.
        let mut last = ((NONE, 0), Def::NONE);
        for i in 0..if self.several || g.others.peek() && g.all(&g.globs).any(|i| g.globs[i].next != 0) {
            g.imports.len()
        } else {
            0
        } {
            let im = &g.imports[i];
            if im.flags & GLOB != 0 || im.up == 0 {
                continue;
            }
            if last.0 != (im.module, im.up) {
                last = ((im.module, im.up), path(g, im.module, im.up, false));
            }
            let x = last.1;
            if dk(x) == d::MOD && g.modules[di(x)].globs != 0 && (0..2).any(|ns| g.clash(di(x) as u32, im.sym, ns)) {
                g.fault(g.ambiguous(im.tok, im.sym, di(x) as u32));
            }
        }
        // A `use` may bring a module with the name of a tool.
        let tools = ["rustfmt", "clippy", "diagnostic", "miri", "rust_analyzer"].map(|n| g.syms.find(n));
        for im in (0..g.imports.len()).map(|i| &g.imports[i]).filter(|im| {
            tools.contains(&Some(im.name)) && im.module >= g.root.peek() && im.flags & (GLOB | XCRATE) == 0
        }) {
            if dk(g.names.get(im.module, im.name).ty) != d::MOD {
                continue;
            }
            if let Some(at) = [im.tok, im.tok + 2].into_iter().find(|p| g.tok(*p) == tok(k::IDENT, im.name)) {
                crate::attrform::hidden_tool(g, at);
            }
        }
        // A macro of the name may be as public as that.
        let left = self.more.iter().filter(|o| !o.ok).map(|o| o.i);
        let mut wide: Vec<u32> = left
            .chain(self.wide.iter().chain(&self.none).copied())
            .filter(|i| {
                let im = &g.imports[*i as usize];
                let e = g.names.get(im.module, MACSYM | im.name);
                (if im.name == s::UNDERSCORE {
                    !unnamed_macro(g, im)
                } else {
                    e.ty.is_none() || !g.is_visible(e.tvis, im.vis)
                }) && !attribute(g, im)
                    && !bad.contains(i)
            })
            .collect();
        wide.sort_unstable();
        for i in wide {
            let im = &g.imports[i as usize];
            let msg = format!(
                "`{}` is not visible in all places where this import is, and cannot be re-exported",
                g.name(im.sym)
            );
            g.fault(CompileError::new(im.tok, msg));
        }
    }
    /// The first of the imports that import `i` needs and that need it: `use ops::{self as std}; use
    /// std::collections::{self as ops};`.
    #[cold]
    fn first_around(&self, g: &G, i: usize) -> usize {
        let (mut at, mut first) = (i, i);
        for _ in 0..self.n {
            let im = &g.imports[at];
            let name = first_name(g, im);
            let Some(j) = (0..self.n).find(|j| {
                (g.imports[*j].module, g.imports[*j].name) == (im.module, name) && g.imports[*j].flags & GLOB == 0
            }) else {
                return i;
            };
            if j == i {
                return first;
            }
            // One that finds a value is right as far as that goes.
            let x = &g.imports[j];
            let value = x.up == 0 && {
                let v = g.names.get(x.module, x.sym).val;
                v.is_some() && dk(v) != d::IMPORT
            };
            (at, first) = (j, if value { first } else { first.min(j) });
        }
        i
    }
    /// Do all imports still find what they have found, now that everything is known? If not, no order of them is right.
    #[cold]
    fn again(&self, g: &G) {
        let none: Vec<u32> = self
            .none
            .iter()
            .copied()
            .chain(self.more.iter().filter(|o| o.nothing()).map(|o| o.i))
            .collect();
        let mut last = ((NONE, 0), Def::NONE);
        for i in 0..self.n {
            let im = &g.imports[i];
            if im.module < g.root.peek() || im.flags & (GLOB | XCRATE) != 0 || none.contains(&(i as u32)) {
                continue;
            }
            let new = if im.up != 0 {
                without(g, im, &mut last)
            } else {
                find(g, im, false, &mut last)
            };
            if new[0].0.is_none() && new[1].0.is_none() {
                let im = &g.imports[self.first_around(g, i)];
                undecided(g, im);
            }
            let e = g.names.get(im.module, im.name);
            for (ns, has) in [e.ty, e.val].into_iter().enumerate() {
                if im.name != s::UNDERSCORE
                    && new[ns].0.is_some()
                    && has.is_some()
                    && dk(has) != d::IMPORT
                    && has != new[ns].0
                    && !(ns == 1 && im.flags & TYPE_ONLY != 0)
                {
                    undecided(g, im);
                }
            }
        }
    }
    /// Reports the names that the imports in `bad` define once more: each at the last definition of that name, as the
    /// order in a round is not known.
    #[cold]
    fn twice(&self, g: &G, bad: &[u32]) {
        let key = |i: u32| {
            let im = &g.imports[i as usize];
            (im.module, im.name)
        };
        let last = |i: u32| {
            (0..self.n as u32)
                .rev()
                .find(|j| key(*j) == key(i) && g.imports[*j as usize].flags & GLOB == 0)
                .unwrap()
        };
        let mut bad: Vec<u32> = bad.iter().map(|i| last(*i)).collect();
        bad.sort_unstable();
        bad.dedup();
        for i in bad {
            g.fault(named_twice(g, i));
        }
    }
}
/// The error that import `i` is one of several definitions of its name.
#[cold]
fn named_twice(g: &G, i: u32) -> CompileError {
    let e = g.names.get(g.imports[i as usize].module, g.imports[i as usize].name);
    let import = g.imports[i as usize].tok;
    let item = [e.ty, e.val]
        .map(|x| item_tok(g, x, g.imports[i as usize].module))
        .into_iter()
        .fold(0, u32::max);
    let at = import.max(item);
    let own = last_self(g, import).filter(|_| at == import && g.imports[i as usize].flags & TYPE_ONLY != 0);
    // Of a path that a macro made, the last name may be from its arguments.
    let mut at = at;
    while at > crate::X0 && g.tok(at - 1) == crate::lex::k::PATH {
        at -= 2;
    }
    let at = own.unwrap_or(if at == item { crate::attr::head_of(g, at) } else { at });
    let external = [import, at].iter().any(|q| g.tok(q - 1) == kw(s::CRATE));
    CompileError::new(at, format!("the name `{}` is defined multiple times", g.name(g.imports[i as usize].name)))
        .with_code(match (external, item != 0) {
            (false, false) => 252,
            (false, true) => 255,
            (true, false) if is_twice_external(g, i) => 259,
            (true, false) => 254,
            (true, true) => 260,
        })
}
/// Is there another `extern crate` that gives import `i` its name?
#[cold]
fn is_twice_external(g: &G, i: u32) -> bool {
    let own = &g.imports[i as usize];
    let same = (0..g.imports.len())
        .map(|i| &g.imports[i])
        .filter(|x| (x.module, x.name) == (own.module, own.name));
    same.filter(|x| x.flags & XCRATE != 0).count() > 1
}
/// The last `self` in `a::{b, self}`, whose `a` is at `q`: the import has only that place.
#[cold]
fn last_self(g: &G, q: u32) -> Option<u32> {
    use crate::lex::k;
    if g.tok(q + 1) != k::PATH || g.tok(q + 2).kind() != k::LC {
        return None;
    }
    let mut depth = 0;
    let end = q + 2 + g.tok(q + 2).payload();
    let mut found = None;
    for q in q + 3..end {
        match g.tok(q).kind() {
            k::LC => depth += 1,
            k::RC => depth -= 1,
            _ if depth == 0 && g.tok(q) == kw(s::SELF) && g.tok(q + 1) != k::PATH => found = Some(q),
            _ => {}
        }
    }
    found
}
/// What is said beside `sym`, which is not in `parent`: the last name of the path, or one of the others.
#[cold]
fn missing_name(g: &G, sym: u32, parent: Option<u32>, path_text: &str, last: bool) -> String {
    let name = g.name(sym);
    let is_root = |parent: u32| matches!(parent, s::CRATE | s::SELF | s::SUPER);
    match parent {
        None if !last => format!("use of unresolved module or unlinked crate `{name}`"),
        None => format!("no `{name}` in the root"),
        Some(parent) if is_root(parent) && last => format!("no `{name}` in the root"),
        Some(parent) if is_root(parent) => format!("could not find `{name}` in the crate root"),
        Some(_) if last => {
            format!("no `{name}` in `{}`", path_text.strip_suffix(name).unwrap_or("").trim_end_matches("::"))
        }
        Some(parent) => format!("could not find `{name}` in `{}`", g.name(parent)),
    }
}
/// Fails: what `im` brings depends on itself.
#[cold]
fn undecided(g: &G, im: &Import) -> ! {
    CompileError::new(crate::spans::path_start(g, im.tok), format!("unresolved import `{}`", path_of(g, im)))
        .marking(Extent::Import)
        .raise()
}
/// The path of `im` as it is written.
#[cold]
fn path_of(g: &G, im: &Import) -> String {
    let start = crate::spans::path_start(g, im.tok);
    (start..im.tok + 1).map(|q| g.tok_text(g.tok(q))).collect()
}
/// Is one of the items in trait `tr` called `sym`?
#[cold]
fn is_item_of_trait(g: &G, tr: TraitId, sym: u32) -> bool {
    let of = &g.traits[tr];
    (0..of.nf).any(|i| g.fns[of.f0.nth(i)].name == sym)
        || of.t0.run(of.nt).any(|i| g.atys[i].name == sym)
        || (0..of.nc).any(|i| g.consts[of.c0.nth(i)].name == sym)
}
/// Fails: `im` finds nothing. Which name of its path is the wrong one?
#[cold]
fn unresolved(g: &G, im: &Import) -> ! {
    // One that a macro has written; those in the source were looked for before.
    if im.flags & XCRATE != 0 {
        crate::realstd::want(g.name(im.sym));
        fail(im.tok, format!("can't find crate for `{}`", g.name(im.sym)));
    }
    let mut steps = vec![(im.up, im.sym, im.tok)];
    let mut up = im.up;
    while up != 0 {
        let step = g.steps[up as usize - 1];
        steps.push((step.up, step.sym, step.tok));
        up = step.up;
    }
    steps.reverse();
    let mut path_text = String::new();
    for (i, &(up, sym, tok)) in steps.iter().enumerate() {
        let last = i + 1 == steps.len();
        if up != 0 && !matches!(sym, s::SELF | s::SUPER | s::CRATE) {
            let parent = path(g, im.module, up, false);
            let is_item = || is_item_of_trait(g, TraitId::at(di(parent) as u32), sym);
            if last && dk(parent) == d::TRAIT && is_item() {
                CompileError::new(crate::spans::path_start(g, tok), "`use` associated items of traits is unstable")
                    .marking(Extent::Import)
                    .raise();
            }
            if dk(parent) == d::MOD {
                let m = di(parent) as u32;
                let hidden = (0..2).map(|ns| g.lookup_vis(m, sym, ns, im.module).0).find(|x| x.is_some());
                if let Some(hidden) = hidden.filter(|_| last || member(g, parent, sym, 0, false, im.module).0.is_none())
                {
                    crate::wording::private(g, m, sym, hidden, tok).raise();
                }
            }
        }
        if !path_text.is_empty() {
            path_text += "::";
        }
        if sym != s::UNDERSCORE {
            path_text += g.name(sym);
        }
        let wrong = last || path(g, im.module, steps[i + 1].0, false).is_none();
        if wrong {
            let at = if last && im.flags & GLOB == 0 {
                crate::spans::path_start(g, tok)
            } else {
                tok
            };
            let parent = i.checked_sub(1).map(|i| steps[i].1);
            let label = missing_name(g, sym, parent, &path_text, last);
            let mut error = CompileError::new(at, format!("unresolved import `{path_text}`"));
            if parent.is_none() && !last {
                error = error.help(crate::labels::missing_crate(g.name(sym)));
            }
            if at == tok {
                error.label(label).raise();
            }
            error.marking(Extent::Import).beside(tok, Extent::Token, label).raise();
        }
    }
    unreachable!()
}

impl G {
    /// The imports `bad` find nothing. Those that name another one of them are not told.
    #[cold]
    fn all_unresolved(&self, bad: &[u32]) {
        for &i in bad {
            if cause(self, i, bad) == i {
                self.alone(|| unresolved(self, &self.imports[i as usize]));
            }
        }
        for &i in bad {
            let im = &self.imports[i as usize];
            if im.flags & GLOB == 0 {
                self.lose(im.name);
            } else {
                self.lose_names();
            }
        }
    }
}

/// Of the names in one `use` that are not there rustc tells in one error, at the first.
#[cold]
pub fn told_together(g: &G, errs: &mut Vec<CompileError>) {
    let path = |e: &CompileError| e.msg.strip_prefix("unresolved import `").map(|p| p[..p.len() - 1].to_string());
    let statement = |e: &CompileError| (1..e.tok).rev().find(|q| g.tok(*q) == kw(s::USE)).unwrap_or(0);
    // By `use`: the first error of it, and the paths.
    let mut together: Vec<(u32, usize, Vec<String>)> = vec![];
    let mut all = std::mem::take(errs);
    all.sort_by_key(|e| e.tok);
    for e in all {
        let Some(path) = path(&e) else {
            errs.push(e);
            continue;
        };
        let of = statement(&e);
        match together.last_mut().filter(|x| x.0 == of) {
            Some(x) => x.2.push(path),
            None => {
                together.push((of, errs.len(), vec![path]));
                errs.push(e);
            }
        }
    }
    for (_, first, paths) in together.into_iter().filter(|x| x.2.len() > 1) {
        let paths: Vec<String> = paths.iter().map(|p| format!("`{p}`")).collect();
        errs[first].msg = format!("unresolved imports {}", paths.join(", "));
        errs[first].placed = true;
    }
}

/// Import `i` finds nothing. Perhaps only because its path names another one that finds nothing: rustc tells of that
/// alone.
#[cold]
fn cause(g: &G, i: u32, bad: &[u32]) -> u32 {
    let by_name = |m: u32, sym: u32| {
        bad.iter().copied().find(|j| {
            let im = &g.imports[*j as usize];
            (im.module, im.name) == (m, sym) && im.flags & GLOB == 0
        })
    };
    let (mut at, mut met) = (i, vec![]);
    while !met.contains(&at) {
        met.push(at);
        let im = &g.imports[at as usize];
        let of = if im.up == 0 {
            by_name(g.root15(im.module).unwrap_or_else(|| g.near(im.tok, im.module, im.sym)), im.sym)
        } else {
            let x = path(g, im.module, im.up, false);
            let there = if dk(x) == d::MOD {
                by_name(di(x) as u32, im.sym)
            } else {
                None
            };
            // The first name may also be that of another crate, but the import comes before that.
            there.or_else(|| match first_name(g, im) {
                s::UNDERSCORE => None,
                sym => by_name(g.root15(im.module).unwrap_or(im.module), sym),
            })
        };
        match of {
            Some(j) => at = j,
            None => return at,
        }
    }
    // Around in a circle: the first of those in it.
    met[met.iter().position(|j| *j == at).unwrap()..].iter().copied().min().unwrap()
}
/// In edition 2015 a path begins in the root of the crate, which has other crates only by `extern crate`.
#[cold]
fn bare15(g: &G, im: &Import) {
    if im.module < g.root.peek() || im.flags & XCRATE != 0 {
        return;
    }
    let (mut up, mut sym, mut tok) = (im.up, im.sym, im.tok);
    while up != 0 {
        let st = g.steps[up as usize - 1];
        if st.up == 0 && st.sym == s::UNDERSCORE {
            break;
        }
        (up, sym, tok) = (st.up, st.sym, st.tok);
    }
    if matches!(sym, s::CRATE | s::SELF | s::SUPER | s::UNDERSCORE | s::STD)
        || !g.own(tok)
        || crate::mac::dollar(g.tok(tok))
        || g.edition(g.written(tok)) != "2015"
    {
        return;
    }
    let r = g.root.peek();
    if sym == s::CORE && g.crates.iter().any(|c| c.root == r && c.feats & crate::mac::NOSTD != 0)
        || g.names.get(r, MACSYM | sym).ty.is_some()
    {
        return;
    }
    if (0..2).all(|ns| look(g, r, sym, ns, false, im.module).0.is_none()) && g.outside(im.module, sym).is_some() {
        fail(tok, format!("unresolved import `{}`", g.name(sym)));
    }
}
/// The name that the path of an import begins with.
fn first_name(g: &G, im: &Import) -> u32 {
    let (mut up, mut sym) = (im.up, im.sym);
    while up != 0 {
        let st = g.steps[up as usize - 1];
        (up, sym) = (st.up, st.sym);
    }
    sym
}
/// Is `sym` in `m` a module that a macro has made?
fn by_macro(g: &G, m: u32, sym: u32) -> bool {
    let x = g.names.get(m, sym).ty;
    dk(x) == d::MOD && {
        let k = &g.modules[di(x)];
        k.tok >= crate::load::X0 && k.parent == m && k.name == sym && di(x) as u32 > g.root.peek()
    }
}
/// What an import finds if the name that it defines itself is not there for the first part of its path.
#[cold]
fn without(g: &G, im: &Import, last: &mut ((u32, u32), Def)) -> [Seen; 2] {
    let mut l = vec![];
    let mut up = im.up;
    while up != 0 {
        l.push(up);
        up = g.steps[up as usize - 1].up;
    }
    let st = g.steps[l[l.len() - 1] as usize - 1];
    // An item of the module goes before all that globs bring, and the import cannot define its name again.
    let item = g.names.get(im.module, st.sym).ty;
    if item.is_some() && item_tok(g, item, im.module) != 0 {
        return find(g, im, false, last);
    }
    if st.sym != im.name
        || g.near(st.tok, im.module, st.sym) != im.module
        || g.root15(im.module).unwrap_or(im.module) != im.module
    {
        return find(g, im, false, last);
    }
    let m = im.module;
    let r = g.lookup_globs::<false, true>(m, st.sym, 0, m);
    let mut x = if r.0.is_some() {
        r.0
    } else if g.modules[m as usize].block {
        first(g, g.modules[m as usize].parent, st.sym, 0, false).0
    } else {
        g.global(m, st.sym)
    };
    for i in l[..l.len() - 1].iter().rev() {
        let st = g.steps[*i as usize - 1];
        if x.is_none() {
            break;
        }
        x = if st.sym == s::SUPER {
            g.up(x)
        } else {
            member(g, x, st.sym, 0, false, from(g, st.tok, m)).0
        };
    }
    // An alias, or what only the import itself defines.
    if x.is_none() || dk(x) == d::ALIAS {
        return find(g, im, false, last);
    }
    [member(g, x, im.sym, 0, false, m), member(g, x, im.sym, 1, false, m)]
}
/// Where an item is defined, if in module `m`, or 0.
#[cold]
fn item_tok(g: &G, x: Def, m: u32) -> u32 {
    let i = di(x);
    let (q, of) = match dk(x) {
        d::MOD => (g.modules[i].tok, g.modules[i].parent),
        d::TYPE => g.adt(x.ty()).map_or((0, 0), |a| (a.tok - 1, a.module)),
        d::CTOR => (g.adts[AdtId::of(x)].tok - 1, g.adts[AdtId::of(x)].module),
        d::ALIAS => (g.aliases[AliasId::of(x)].tok, g.aliases[AliasId::of(x)].module),
        d::FN => (g.fns[FnId::new(i)].sig - 1, g.fns[FnId::new(i)].module),
        d::CONST => (g.consts[ConstId::new(i)].tok - 1, g.consts[ConstId::new(i)].module),
        d::TRAIT => (g.traits[TraitId::new(i)].tok, g.traits[TraitId::new(i)].module),
        _ => (0, 0),
    };
    if of == m && q != 0 {
        q
    } else {
        0
    }
}
/// In edition 2015 the root has the name `std`, or `core`, before anything is defined.
#[cold]
fn twice15(g: &G) {
    let sym = if g.feat(crate::mac::NOSTD) { s::CORE } else { s::STD };
    let x = g.names.get(g.root.peek(), sym).ty;
    if x.is_none() || g.writes("no_core") {
        return;
    }
    let tok = (0..g.imports.len())
        .map(|i| &g.imports[i])
        .find(|i| i.module == g.root.peek() && i.name == sym)
        .map(|i| i.tok)
        .or_else(|| (dk(x) == d::MOD).then(|| g.modules[di(x)].tok));
    if let Some(p) = tok.filter(|p| *p != 0) {
        fail(p, format!("the name `{}` is defined multiple times", g.name(sym)));
    }
}
/// Is there anything else that `sym`, not qualified in module `m`, may mean there, if it comes from a glob import?
/// `own`: the import that asks defines it.
#[cold]
fn doubtful(g: &G, m: u32, sym: u32, ns: usize, tok: u32, own: bool) -> bool {
    doubtful_in(g, g.root15(m).or_else(|| g.virt15(m, tok)), m, sym, ns, tok, own)
}
/// `r15`: the module where a path of edition 2015 begins, if this is one.
pub fn doubtful_in(g: &G, r15: Option<u32>, m: u32, sym: u32, ns: usize, tok: u32, own: bool) -> bool {
    if matches!(sym, s::CRATE | s::SELF | s::SUPER | s::UNDERSCORE) {
        return false;
    }
    let (mut cur, mut found) = (r15.unwrap_or(m), Def::NONE);
    loop {
        let e = g.names.get(cur, sym);
        let e = if ns == 0 { e.ty } else { e.val };
        let of = own && cur == m;
        if e.is_some() && !of {
            if found.is_none() {
                if ns != 0 || tok >= crate::load::X0 || !by_macro(g, cur, sym) {
                    return false;
                }
                found = e;
            }
            if e != found {
                return true;
            }
        } else if g.modules[cur as usize].globs != 0 {
            let r = g.lookup_globs::<false, true>(cur, sym, ns, m);
            if r.0.is_some() && g.sees(r.1, m) {
                if found.is_none() {
                    if g.clash_of(cur, sym, ns) {
                        return true;
                    }
                    found = r.0;
                } else if r.0 != found {
                    return true;
                }
            }
        }
        if !g.modules[cur as usize].block {
            break;
        }
        cur = g.modules[cur as usize].parent;
    }
    let other = match if ns == 0 && r15.is_none() {
        g.global(m, sym)
    } else {
        Def::NONE
    } {
        Def::NONE => g.in_prel(m, sym, ns),
        r => r,
    };
    found.is_some() && other.is_some() && other != found
}
/// Is there a macro for the import `im`, which gives it no name: `use a::m as _;`?
#[cold]
fn unnamed_macro(g: &G, im: &Import) -> bool {
    let x = if im.up == 0 {
        mkdef(d::MOD, im.module)
    } else {
        path(g, im.module, im.up, false)
    };
    dk(x) == d::MOD && {
        let e = g.names.get(di(x) as u32, MACSYM | im.sym);
        e.ty.is_some() && g.is_visible(e.tvis, im.module)
    }
}
/// `im` finds `x` in its own module, which has that name twice, from an import that a macro has written and from a
/// glob. The glob may show it in more places, and then rustc only warns (`ambiguous_import_visibilities`).
#[cold]
fn by_glob(g: &G, im: &Import, x: Def, ns: usize) -> bool {
    if im.up != 0
        || g.modules[im.module as usize].globs == 0
        || !(0..g.imports.len()).any(|i| {
            let x = &g.imports[i];
            x.module == im.module && x.name == im.sym && x.flags & GLOB == 0 && x.tok >= crate::load::X0
        })
    {
        return false;
    }
    let (y, vis) = g.lookup_globs::<false, true>(im.module, im.sym, ns, im.module);
    y == x && g.is_visible(vis, im.vis)
}
/// `use core::prelude::v1::derive;`: an attribute, or a macro of `derive`, that the compiler knows by its name,
/// wherever that is.
#[cold]
fn attribute(g: &G, im: &Import) -> bool {
    if im.name != im.sym
        || im.up == 0
        || !matches!(
            g.name(im.sym),
            "derive" | "test" | "bench" | "global_allocator" | "cfg_eval" | "derive_const" | "Debug" | "Hash"
        )
    {
        return false;
    }
    let x = path(g, im.module, im.up, false);
    dk(x) == d::MOD
        && g.in_core(di(x) as u32)
        && matches!(g.name(g.modules[di(x)].name), "v1" | "rust_2015" | "rust_2018" | "rust_2021" | "rust_2024")
}
