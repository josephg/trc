//! `[const]` and `const` before the traits in bounds, of a crate with `const_trait_impl`: does each hold where a
//! constant calls the fn or an impl leans on it? `G::cmarks` has them as the headers are read, each with its token;
//! which of them are about a fn, a trait or an impl shows by where that is.
use super::*;

/// The end of the header that `q` is in.
pub(super) fn end(g: &G, mut q: u32) -> u32 {
    loop {
        let t = g.tok(q);
        match t.kind() {
            k::LC | k::SEMI | k::EOF => return q,
            k::LP | k::LB => q += t.payload(),
            _ => {}
        }
        q += 1;
    }
}
fn trait_head(g: &G, tr: TraitId) -> (u32, u32) {
    let t = &g.traits[tr];
    if t.tok == 0 || tr < g.base.traits {
        (0, 0)
    } else {
        (if t.gt != 0 { t.gt & !GC } else { t.tok }, end(g, t.tok))
    }
}
/// Of the impl that an alias is, the alias; one from a `derive` has none.
fn impl_head(g: &G, im: u32) -> (u32, u32) {
    if im < g.base.timpls {
        return (0, 0);
    }
    let x = &g.timpls[im as usize];
    if g.traits[x.tr].is_alias() {
        return trait_head(g, x.tr);
    }
    let mut q = x.tok;
    while g.tok(q) != kw(s::IMPL) {
        if matches!(g.tok(q).kind(), k::SEMI | k::LC | k::RC | k::EOF) {
            return (0, 0);
        }
        q -= 1;
    }
    (q, end(g, q))
}
fn fn_head(g: &G, f: &Func) -> (u32, u32) {
    // The `main` that calls the tests has no header: it is said to be where the crate begins.
    let is_made = f.import == 3 && f.body == 0;
    if f.sig == 0 || is_made || f.module < *g.root {
        return (0, 0);
    }
    (if f.gt != 0 { f.gt & !GC } else { f.sig }, if f.body > f.sig { f.body } else { end(g, f.sig) })
}
fn item_head(g: &G, it: u32) -> (u32, u32) {
    let x = &g.atys[it as usize];
    if it < g.base.atys || x.of.is_opaque() {
        (0, 0)
    } else {
        (x.tok, end(g, x.tok))
    }
}

/// Rejects `[const]` where nothing says when it holds: not in a `const fn`, a `const` trait or a `const` impl.
#[cold]
pub fn places(g: &G) {
    let l: Vec<u32> = g.cmarks.lock().unwrap().iter().filter(|m| !m.1).map(|m| m.0).collect();
    if l.is_empty() {
        return;
    }
    let bad = |r: (u32, u32)| {
        if let Some(q) = l.iter().find(|q| r.0 <= **q && **q < r.1) {
            fail(*q, "`[const]` is not allowed here");
        }
    };
    for i in g.own_fns() {
        let f = &g.fns[i];
        if f.derived() || f.module < *g.root {
            continue;
        }
        let by = match f.home.get() {
            Home::Own => false,
            Home::Impl(im) => g.timpls[im as usize].konst,
            Home::Trait(tr) => g.traits[tr].konst,
        };
        if !f.konst && !by {
            bad(fn_head(g, f));
        }
    }
    for i in g.own_traits() {
        let t = &g.traits[i];
        if !t.konst {
            bad(trait_head(g, i));
            for a in t.t0..t.t0 + t.nt {
                bad(item_head(g, a));
            }
        }
    }
}
impl Fx<'_> {
    /// The bounds that say so between the tokens `r`; does each always hold, or if those of the fn around do?
    fn cmarks(&self, r: (u32, u32)) -> Vec<(bool, Bound)> {
        if r.1 == 0 {
            return vec![];
        }
        self.g
            .cmarks
            .lock()
            .unwrap()
            .iter()
            .filter(|m| r.0 <= m.0 && m.0 < r.1)
            .map(|m| (m.1, m.2))
            .collect()
    }
    /// All that is known to be `const` in the headers `heads`, with what follows from it.
    fn cfacts(&mut self) -> Vec<(bool, Bound)> {
        let g = self.g;
        let mut l = vec![];
        if self.cheads.is_empty() && self.cur.is_some() {
            let f = &g.fns[self.cur.unwrap()];
            l = self.cmarks(fn_head(g, f));
            if f.home.is_impl() {
                l.extend(self.cmarks(impl_head(g, f.home.expect_impl())));
            } else if !f.home.is_own() {
                let tr = f.home.expect_trait();
                l.extend(self.cmarks(trait_head(g, tr)));
                if g.traits[tr].konst {
                    l.push((false, Bound { tr: tr.into(), args: self.identity(tr) }));
                }
            } else if f.igt != 0 {
                let q = f.igt & !GC;
                l.extend(self.cmarks((q, end(g, q))));
            }
        }
        for h in self.cheads.clone() {
            l.extend(self.cmarks(h));
        }
        let mut i = 0;
        while i < l.len() && l.len() < 200 {
            let (a, b) = l[i];
            i += 1;
            if !b.tr.is_trait() {
                continue;
            }
            let more = if let Some(tr) = b.tr.as_trait().filter(|tr| *tr < g.base.traits) {
                let t = &g.traits[tr];
                g.bounds
                    .slice(t.b0 as usize, t.ns as usize)
                    .iter()
                    .filter(|x| x.tr.is_trait())
                    .map(|x| (false, *x))
                    .collect()
            } else {
                self.cmarks(trait_head(g, b.tr.expect_trait()))
            };
            for (_, x) in more {
                let x = (a, Bound { tr: x.tr, args: self.nz(g.subst(x.args, g.trargs(b.tr.expect_trait(), &b.args))) });
                if !l.contains(&x) {
                    l.push(x);
                }
            }
        }
        l
    }
    /// Does `args: const tr` hold, if the bounds of the fn around do unless `always`? True if that is not known.
    #[cold]
    pub(super) fn cholds(&mut self, always: bool, tr: Asks, args: Ty, depth: u32) -> bool {
        let g = self.g;
        if !tr.is_trait() || !g.traits[tr.expect_trait()].konst || depth > 16 {
            return true;
        }
        let args = self.nz(args);
        if tr == g.lang_tr(La::DESTRUCT) {
            let t = self.sh(args);
            return !self.sure_drop(t);
        }
        let n = (self.ltl.len(), self.lt.len(), self.env.len(), self.seenp.len());
        let old = std::mem::replace(&mut self.spec, true);
        self.fuel = FUEL;
        let r = match self.select(tr.expect_trait(), args, 0) {
            Pick::Impl(i, gv) => {
                let konst = g.timpls[i as usize].konst;
                konst
                    && self.cmarks(impl_head(g, i)).into_iter().all(|(a, b)| {
                        let t = self.inst(b.args, gv);
                        self.cholds(a | always, b.tr, t, depth + 1)
                    })
            }
            Pick::Env(_) => self.cknown(always, tr.expect_trait(), args, depth),
            _ => true,
        };
        self.spec = old;
        self.ltl.truncate(n.0);
        self.cut_lt(n.1);
        self.env.truncate(n.2);
        self.seenp.truncate(n.3);
        r
    }
    fn cknown(&mut self, always: bool, tr: TraitId, args: Ty, depth: u32) -> bool {
        let g = self.g;
        if self.cur.is_some_and(|f| g.fns[f].derived()) {
            return true;
        }
        let l = self.cfacts();
        if l.iter().any(|(a, b)| {
            b.tr == tr && (*a || !always) && {
                let t = self.nz(b.args);
                self.same(t, args) != 0
            }
        }) {
            return true;
        }
        // What the trait of an associated type says of it.
        let me = self.trself(tr, args);
        if me & LOCAL != 0 {
            return true;
        }
        let (Tk::Proj(it, a), 0) = (g.tys[(me & BASE) as usize], mods(me)) else {
            return false;
        };
        let x = g.atys[it as usize];
        if it < g.base.atys || x.of.is_opaque() {
            return true;
        }
        let (a, own) = self.own_split(it, a);
        let l = self.cmarks(item_head(g, it));
        let at = |b: &Bound| matches!(g.tys[(g.bself(b) & BASE) as usize], Tk::Proj(i, _) if i == it);
        if !l.iter().any(|(_, b)| at(b)) {
            return false;
        }
        // One that says `const` holds for every impl.
        if !l.iter().any(|(c, b)| *c && b.tr == tr && at(b))
            && !self.cholds(always, x.of.expect_trait().into(), a, depth + 1)
        {
            return false;
        }
        let gv = self.ltl.len() as u32;
        let mut to = if g.traits[x.of.expect_trait()].np == 1 {
            vec![a]
        } else {
            self.elems(a)
        };
        if let Some(o) = own {
            to.extend(self.elems(o));
        }
        self.ltl.extend(to);
        l.iter().filter(|(_, b)| !at(b)).all(|(c, b)| {
            let t = self.inst(b.args, gv);
            self.cholds(c | always, b.tr, t, depth + 1)
        })
    }
    fn cunmet(&self, always: bool, tr: TraitId, args: Ty, tk: u32) -> ! {
        let tk = if tr == self.g.lang_tr(La::DESTRUCT) {
            crate::spans::argument(self.g, self.p - 1, Some(tr.into()))
        } else {
            self.sign_at(tr, tk)
        };
        let t = self.tn(self.trself(tr, args));
        fail(
            tk,
            format!(
                "the trait bound `{t}: {} {}` is not satisfied",
                if always { "const" } else { "[const]" },
                self.g.name(self.g.traits[tr].name)
            ),
        )
    }
    /// A constant calls `fun` with the generic arguments at `gv`.
    #[cold]
    pub(super) fn ccall(&mut self, fun: &Func, gv: u32) {
        let g = self.g;
        if self.past() || self.of_lib() || !g.own(self.p) {
            return;
        }
        let always = self.cur.is_none();
        if let Some(tr) = fun.of_trait() {
            if !fun.home.is_impl() {
                let l = self.ltl[gv as usize..(gv + g.traits[tr].np) as usize].to_vec();
                let args = if l.len() == 1 { l[0] } else { self.tuple(&l) };
                if !self.cholds(always, tr.into(), args, 0) {
                    self.cunmet(always, tr, args, self.p - 1);
                }
            }
        }
        if fun.derived() {
            return;
        }
        let mut l = self.cmarks(fn_head(g, fun));
        if fun.home.is_own() && fun.igt != 0 && fun.module >= *g.root {
            let q = fun.igt & !GC;
            l.extend(self.cmarks((q, end(g, q))));
        }
        for (a, b) in l {
            if !b.tr.is_trait() {
                continue;
            }
            let t = self.inst(b.args, gv);
            if !self.cholds(a | always, b.tr, t, 0) {
                let t = self.nz(t);
                self.cunmet(a | always, b.tr.expect_trait(), t, crate::spans::argument(self.g, self.p - 1, Some(b.tr)));
            }
        }
    }
    /// A `const` impl needs `const` ones of the supertraits and for its associated types, where the trait says so.
    #[cold]
    pub(super) fn cimpl(&mut self, id: u32, im: &TImpl) {
        let g = self.g;
        let t = g.traits[im.tr];
        self.cheads = vec![impl_head(g, id)];
        for (a, b) in self.cmarks(trait_head(g, im.tr)) {
            let x = self.nz(g.subst(b.args, g.trargs(im.tr, &im.args)));
            if !self.cholds(a, b.tr, x, 0) {
                self.cunmet(a, b.tr.expect_trait(), x, im.tok);
            }
        }
        for it in t.t0..t.t0 + t.nt {
            if g.atys[it as usize].np == 0 && g.atys[it as usize].name != s::IMPL {
                for (a, b) in self.cmarks(item_head(g, it)) {
                    let x = self.nz(g.subst(b.args, g.trargs(im.tr, &im.args)));
                    if !self.cholds(a, b.tr, x, 0) {
                        self.cunmet(a, b.tr.expect_trait(), x, g.given_at(im, it));
                    }
                }
            }
        }
        self.cheads.clear();
    }
}
