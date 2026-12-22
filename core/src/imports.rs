//! Resolves `use` declarations, in rounds: first what each import finds, given what is known so far, then the results are entered, both in
//! parallel. What an import finds in a round does not depend on the others in it, so the order of work does not matter.
use crate::{glob::*, lex::*, mac::MACSYM, par};

/// Not known yet: something that is not resolved could still turn up under the name, or hide what is there.
const WAIT: Def = NONE;
/// An import that is not done: its index, and what it found so far, per namespace. `NO`: nothing, for good.
#[derive(Clone, Copy)]
struct Open { i: u32, found: [Def; 2] }
const NO: Def = NONE - 1;

/// What is left to do, globs apart from the others; imports that name nothing; how many have been seen.
#[derive(Default)]
pub struct Imports { more: Vec<Open>, globs: Vec<u32>, none: Vec<u32>, n: usize }

/// What `sym` is in module `m`. `strict`: `WAIT` if that may change; otherwise whatever is found now.
fn look(g: &G, m: u32, sym: u32, ns: usize, strict: bool) -> Def {
    if !strict { return g.lookup(m, sym, ns); }
    let e = g.names.get(m, sym);
    let r = if ns == 0 { e.ty } else { e.val };
    if r != 0 { return if dk(r) == d::IMPORT { WAIT } else { r }; }
    let x = &g.modules[m as usize];
    if x.globs != 0 { g.lookup_globs::<true>(m, sym, ns) } else if x.open != 0 { WAIT } else { 0 }
}
fn first(g: &G, m: u32, sym: u32, ns: usize, strict: bool) -> Def {
    match sym {
        s::CRATE | s::SELF | s::SUPER => g.first(m, sym, ns),
        _ => match look(g, m, sym, ns, strict) { 0 if ns == 0 => prim(sym), r => r },
    }
}
fn member(g: &G, x: Def, sym: u32, ns: usize, strict: bool) -> Def { if dk(x) == d::MOD { look(g, di(x) as u32, sym, ns, strict) } else { g.member(x, sym, ns) } }
/// What the path in module `m` that ends with step `i` (+ 1) names: 0 if nothing.
pub fn path(g: &G, m: u32, i: u32, strict: bool) -> Def {
    let st = g.steps[i as usize - 1];
    let r = if st.up == 0 { first(g, m, st.sym, 0, strict) } else {
        let x = path(g, m, st.up, strict);
        if x == 0 || x == WAIT { return x; }
        if st.sym == s::SUPER { if !matches!(g.steps[st.up as usize - 1].sym, s::SUPER | s::SELF) { return 0; } mkdef(d::MOD, g.modules[di(x)].parent) } else { member(g, x, st.sym, 0, strict) }
    };
    if dk(r) != d::ALIAS { return r; }
    match alias_target(g, r) { 0 if strict => WAIT, r => r }
}
/// Alias to a nominal type used as a path prefix; only simple path aliases can be prefixes.
fn alias_target(g: &G, a: Def) -> Def {
    let al = g.aliases[di(a)];
    let (mut p, mut cur) = (al.tok, 0);
    for hop in 0.. {
        let t = g.tok(p);
        if !matches!(t & 63, k::IDENT | k::KW) || hop > 64 { return 0; }
        cur = if hop == 0 { g.first(al.module, t >> 6, 0) } else { g.member(cur, t >> 6, 0) };
        if g.tok(p + 1) != k::PATH { break; }
        p += 2;
    }
    if dk(cur) == d::ALIAS && di(cur) != di(a) { alias_target(g, cur) } else { cur }
}
/// What import `im` finds in both namespaces. `last`: the path before the last name, which imports of one `use` share, and what it is.
fn find(g: &G, im: &Import, strict: bool, last: &mut ((u32, u32), Def)) -> [Def; 2] {
    let whole = im.flags & GLOB != 0 || matches!(im.sym, s::CRATE | s::SELF | s::SUPER);
    if im.up == 0 {
        if !whole { return [first(g, im.module, im.sym, 0, strict), look(g, im.module, im.sym, 1, strict)]; }
        let r = first(g, im.module, im.sym, 0, strict);
        return [if dk(r) == d::ALIAS { alias_target(g, r) } else { r }, 0];
    }
    if last.0 != (im.module, im.up) { *last = ((im.module, im.up), path(g, im.module, im.up, strict)); }
    let x = last.1;
    if x == 0 || x == WAIT { return [x; 2]; }
    if im.sym == s::SUPER { return [if matches!(g.steps[im.up as usize - 1].sym, s::SUPER | s::SELF) { mkdef(d::MOD, g.modules[di(x)].parent) } else { 0 }, 0]; }
    let a = if dk(x) == d::TYPE { 0 } else { member(g, x, im.sym, 0, strict) };
    if whole { return [if dk(a) == d::ALIAS { alias_target(g, a) } else { a }, 0]; }
    [a, member(g, x, im.sym, 1, strict)]
}
impl Open {
    /// Enters what was found just now. `fin`: nothing else will ever be defined. Returns false if the name is taken.
    fn settle(&mut self, g: &G, new: [Def; 2], fin: bool, any: &mut bool) -> bool {
        let im = &g.imports[self.i as usize];
        let mut ok = true;
        for ns in 0..2 {
            let x = new[ns];
            if self.found[ns] != 0 || x == WAIT || x == 0 && !fin { continue; }
            let slot = im.name != s::UNDERSCORE && !(ns == 1 && im.flags & TYPE_ONLY != 0);
            *any = true;
            if x == 0 { self.found[ns] = NO; if slot { g.names.release(im.module, im.name, ns); } continue; }
            self.found[ns] = x;
            if !slot { continue; }
            if !g.names.define(im.module, im.name, ns, x, im.vis) {
                let e = g.names.get(im.module, im.name);
                // The same thing twice does no harm, but a name cannot import itself.
                if (if ns == 0 { e.ty } else { e.val }) != x || im.up == 0 && im.sym == im.name { ok = false; } else { g.names.widen(g, im.module, im.name, ns, x, im.vis); }
            }
            if ns == 1 && matches!(dk(x), d::CONST | d::CTOR | d::VARIANT) { g.mark(im.name); }
        }
        if dk(self.found[0]) == d::TRAIT && new[0] == self.found[0] { g.names.widen(g, im.module, SCOPE | di(new[0]) as u32, 0, new[0], im.vis); }
        ok
    }
    fn nothing(&self) -> bool { self.found.iter().all(|x| matches!(*x, 0 | NO)) }
    fn done(&self, g: &G) -> bool { self.found[0] != 0 && (self.found[1] != 0 || g.imports[self.i as usize].flags & TYPE_ONLY != 0) }
}
impl Imports {
    /// Resolves as many as possible. `fin`: all other names are known.
    pub fn resolve(&mut self, g: &G, fin: bool, threads: usize) {
        for i in self.n..g.imports.len() {
            let im = &g.imports[i];
            if im.flags & GLOB == 0 { self.more.push(Open { i: i as u32, found: [0; 2] }); } else { g.modules.at(im.module as usize).open += 1; self.globs.push(i as u32); }
        }
        self.n = g.imports.len();
        let mut strict = true;
        const N: usize = 256;
        while !self.more.is_empty() || !self.globs.is_empty() {
            let more = &self.more;
            let w = threads.min(more.len() / N + 1);
            let part = |i: usize| &more[i * N..more.len().min((i + 1) * N)];
            let found = par::map(w, more.len().div_ceil(N), |_| ((NONE, 0), 0), |last, i| part(i).iter().map(|o| find(g, &g.imports[o.i as usize], strict, last)).collect::<Vec<_>>());
            crate::subt(&format!("  find {}", more.len()));
            // Globs go in one after the other, for the order of their lists.
            let mut last = ((NONE, 0), 0);
            let targets: Vec<Def> = self.globs.iter().map(|i| find(g, &g.imports[*i as usize], strict, &mut last)[0]).collect();
            let traits = found.iter().flatten().filter(|x| dk(x[0]) == d::TRAIT).count();
            g.names.get_mut().reserve(traits);
            let r = par::map(w, found.len(), |_| (), |_, i| {
                let (mut left, mut none, mut bad, mut any) = (vec![], vec![], vec![], false);
                for (o, new) in part(i).iter().zip(&found[i]) {
                    let mut o = *o;
                    if !o.settle(g, *new, fin && strict, &mut any) { bad.push(o.i); }
                    if !o.done(g) { left.push(o); } else if o.nothing() { none.push(o.i); }
                }
                (left, none, bad, any)
            });
            crate::subt("  settle");
            let mut any = false;
            let mut left = vec![];
            let mut twice = vec![];
            for (l, n, b, a) in r { left.extend(l); self.none.extend(n); twice.extend(b); any |= a; }
            if !twice.is_empty() { self.twice(g, &twice); }
            self.more = left;
            let mut targets = targets.into_iter();
            self.globs.retain(|i| {
                let x = targets.next().unwrap();
                if x == 0 || x == WAIT { return true; }
                let im = &g.imports[*i as usize];
                let m = g.modules.at(im.module as usize);
                m.globs = g.globs.push(Glob { target: x, vis: im.vis, next: m.globs }) + 1;
                m.open -= 1; any = true;
                false
            });
            if !any && !strict { break; }
            strict = any;
        }
    }
    /// Rejects those that name neither anything nor a macro.
    pub fn check(&self, g: &G) {
        let left = self.more.iter().filter(|o| o.nothing()).map(|o| o.i);
        if let Some(i) = left.chain(self.none.iter().copied()).filter(|i| { let im = &g.imports[*i as usize]; im.name == s::UNDERSCORE || g.names.get(im.module, MACSYM | im.name).ty == 0 }).chain(self.globs.iter().copied()).min() {
            let im = &g.imports[i as usize];
            fail(im.tok, format!("unresolved import `{}`", g.name(im.sym)));
        }
    }
    /// Reports the first name that an import in `bad` defines once more: at the last import of that name, as the order in a round is not known.
    #[cold]
    fn twice(&self, g: &G, bad: &[u32]) -> ! {
        let key = |i: u32| { let im = &g.imports[i as usize]; (im.module, im.name) };
        let last = |i: u32| (0..self.n as u32).rev().find(|j| key(*j) == key(i) && g.imports[*j as usize].flags & GLOB == 0).unwrap();
        let i = bad.iter().map(|i| last(*i)).min().unwrap();
        fail(g.imports[i as usize].tok, format!("`{}` is defined multiple times", g.name(g.imports[i as usize].name)))
    }
}
