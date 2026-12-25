//! Associated types with parameters of their own. Lifetimes are none: `type Item<'a>` is like any other. With types or constants the arguments of the
//! `Tk::Proj` are a pair: those of the trait, and a tuple of the type's own (`G::own_split`). Its parameters come behind those of the trait or impl.
use super::*;

impl Fx<'_> {
    /// The arguments `<..>` at the cursor of associated type `it`, whose trait has the arguments `a`: those of `Tk::Proj`.
    #[inline]
    pub(super) fn own_args(&mut self, it: u32, a: Ty, tk: u32) -> Ty {
        let turbo = self.t() == k::PATH && self.at_lt(1);
        let x = &self.g.atys[it as usize];
        if x.np == 0 && !self.at_lt(0) && !turbo { if !self.inbody && matches!(self.g.tok(x.tok - 1), k::GT | k::SHR) { fail(tk, format!("missing generics for associated type `{}`", self.g.name(x.name))); } if (x.sized || x.nw != 0) && self.inbody { self.own_where(it, a, tk); } return a; }
        self.own_args1(it, a, tk, turbo)
    }
    #[cold]
    #[inline(never)]
    fn own_args1(&mut self, it: u32, a: Ty, tk: u32, turbo: bool) -> Ty {
        let g = self.g;
        let x = g.atys[it as usize];
        if turbo { self.p += 1; }
        let old = self.binds.len();
        let mut l = if self.at_lt(0) { self.argof = 0; self.targ_list() } else { vec![] };
        if self.binds.len() != old { fail(tk, "associated item constraints are not allowed here"); }
        // `T::Item::new()`: they are found out, as those of `Vec::new()`.
        if l.is_empty() && !turbo && self.inbody && self.t() == k::PATH { l = (0..x.np).map(|_| self.newvar(false)).collect(); }
        if l.len() as u32 != x.np { fail(tk, format!("associated type takes {} generic arguments but {} were supplied", x.np, l.len())); }
        if x.np == 0 { if self.inbody { self.own_where(it, a, tk); } return a; }
        self.fit(x.gt, g.traits[x.tr as usize].module, &mut l, tk);
        let own = self.tuple(&l);
        let r = self.tuple(&[a, own]);
        if self.inbody { self.own_where(it, r, tk); }
        r
    }
    /// Requires what the `where` of associated type `it` says; `a`: as in `Tk::Proj`.
    #[cold]
    #[inline(never)]
    pub(super) fn own_where(&mut self, it: u32, a: Ty, tk: u32) {
        let g = self.g;
        let x = g.atys[it as usize];
        let gv = self.gat_args(it, a);
        for b in g.bounds.slice(x.w0 as usize, x.nw as usize) { let args = self.inst(b.args, gv); self.oblige(b.tr, args, tk); }
        if x.sized { let t = self.inst(t::PARAM0, gv); let t = self.sh(t); if self.lacking(t) || self.may_open(t) && !g.asks_size(t, &self.env) { self.no_size(t, tk); } }
    }
    /// The arguments of the trait and the type's own.
    pub(super) fn own_split(&self, it: u32, a: Ty) -> (Ty, Option<Ty>) { if self.g.atys[it as usize].np == 0 { (a, None) } else { let (a, o) = self.pair(a); (a, Some(o)) } }
    /// All of them as a list for `inst`.
    #[cold]
    pub(super) fn gat_args(&mut self, it: u32, a: Ty) -> u32 {
        let (a, o) = self.own_split(it, a);
        let mut l = if self.g.opaque(it) { if a == t::UNIT { vec![] } else { self.elems(a) } } else if self.g.traits[self.g.atys[it as usize].tr as usize].np == 1 { vec![a] } else { self.elems(a) };
        if let Some(o) = o { l.extend(self.elems(o)); }
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        gv
    }
    /// The first `np` of the list at `gv`, then the type's own arguments.
    #[cold]
    pub(super) fn with_own(&mut self, gv: u32, np: u32, own: Ty) -> u32 {
        let mut l = self.ltl[gv as usize..(gv + np) as usize].to_vec();
        l.extend(self.elems(own));
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        gv
    }
    /// `Item<..> =` or `Item<..>:` at the cursor, a constraint on an associated type with parameters: where the `=` or `:` is.
    /// Its arguments, a tuple, or `()` without any.
    #[cold]
    pub(super) fn bind_args(&mut self) -> Ty { let n = self.binds.len(); let l = self.targ_list(); if self.binds.len() != n { self.err("associated item constraints are not allowed here"); } if l.is_empty() { t::UNIT } else { self.tuple(&l) } }
    /// The arguments `a` of the trait and those that `bind_args` read, for item `it`.
    #[inline]
    pub(super) fn bind_own(&mut self, it: u32, a: Ty, own: Ty, tk: u32) -> Ty {
        let np = self.g.atys[it as usize].np;
        if np == 0 && own == t::UNIT { return a; }
        let mut l = if own == t::UNIT { vec![] } else { self.elems(own) };
        if l.len() as u32 != np { fail(tk, format!("associated type takes {np} generic arguments but {} were supplied", l.len())); }
        let x = self.g.atys[it as usize];
        self.fit(x.gt, self.g.traits[x.tr as usize].module, &mut l, tk);
        let own = self.tuple(&l);
        self.tuple(&[a, own])
    }
    pub(super) fn gat_bind(&self) -> Option<u32> {
        if self.t() & 63 != k::IDENT || !(self.at_lt(1) || self.peek(1) == k::PATH && self.at_lt(2)) { return None; }
        let (mut q, mut d) = (self.p + 1 + (self.peek(1) == k::PATH) as u32, 0);
        loop {
            let t = self.g.tok(q);
            match t & 63 { k::LT => d += 1, k::SHL => d += 2, k::GT => d -= 1, k::SHR => d -= 2, k::LP | k::LB | k::LC => q += t >> 6, /* `Item<'a>=` */ k::GE if d == 1 => return Some(q), k::SHREQ if d == 2 => return Some(q), k::GE | k::SHREQ | k::EOF | k::SEMI => return None, _ => {} }
            q += 1;
            // Below 0: the end of the list around it.
            if d <= 0 { return (d == 0 && matches!(self.g.tok(q), k::EQ | k::COLON)).then_some(q); }
        }
    }
    /// `const` or `[const]` before a trait. That a bound without it is not enough in a constant shows only when that is evaluated.
    #[inline]
    pub(super) fn const_mark(&mut self) -> bool { (self.t() & 63 == k::LB || self.t() == kw(s::CONST)) && self.const_mark1() }
    #[cold]
    fn const_mark1(&mut self) -> bool {
        self.g.needs(self.p, crate::mac::CONSTT);
        if self.eat(kw(s::CONST)) { return true; }
        self.p += 1; self.want(kw(s::CONST), "`const`"); self.want(k::RB, "`]`");
        true
    }
    /// Has `trait_ref` read `Item = Type` or `Item: Bounds`?
    #[inline]
    pub fn constrained(&self) -> bool { !self.binds.is_empty() }
    /// Goes over the bounds at the cursor, in a list of arguments of a trait: `Item: A + B<C>`.
    #[cold]
    pub(super) fn skip_bounds(&mut self) {
        let mut d = 0;
        loop {
            let t = self.t();
            match t & 63 {
                k::COMMA | k::GT | k::GE if d == 0 => return,
                // The first half may end a list in them.
                k::SHR | k::SHREQ if d < 2 => { self.half = d == 1; return; }
                k::LT => d += 1, k::SHL => d += 2, k::GT => d -= 1, k::SHR => d -= 2, k::LP | k::LB | k::LC => self.p += t >> 6, k::EOF | k::SEMI => self.err("expected `,` or `>`"), _ => {}
            }
            self.p += 1;
        }
    }
    /// The bounds at `at` on associated type `it` of the trait arguments `a`.
    #[cold]
    pub(super) fn item_bounds(&mut self, it: u32, a: Ty, at: u32, out: &mut Vec<Bound>) {
        let save = (self.p, self.half, self.halfo, self.eqp);
        (self.p, self.half, self.halfo) = (at, false, false);
        let me = self.proj(it, a, at);
        self.bound_list(me, out);
        if let Some(q) = (at..self.p).find(|q| self.g.tok(*q) == odd::QUEST) { fail(q, "this relaxed bound is not permitted here"); }
        if !matches!(self.t(), k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ) { self.err("expected `,` or `>`"); }
        (self.p, self.half, self.halfo, self.eqp) = save;
    }
    /// Has the associated type of an impl, whose parameters or `=` are at the cursor, as many lifetimes as `it` in the trait?
    pub fn same_lifetimes(&self, it: u32) {
        let (g, tok) = (self.g, self.g.atys[it as usize].tok);
        let list = tok != 0 && matches!(g.tok(tok - 1) & 63, k::GT | k::SHR);
        if list || self.t() == k::LT { self.same_lifetimes1(tok, list); }
    }
    #[cold]
    fn same_lifetimes1(&self, tok: u32, list: bool) {
        let g = self.g;
        // Each that begins an entry of the list at `q`.
        let count = |q: u32| (q + 1..g.skip_angles(q)).filter(|p| g.tok(*p) & 63 == k::LIFE && matches!(g.tok(*p - 1) & 63, k::LT | k::COMMA | k::RB)).count();
        let theirs = if list { count((0..tok).rev().find(|q| g.tok(*q - 1) == kw(s::TYPE)).unwrap() + 1) } else { 0 };
        let own = self.t() == k::LT;
        if theirs == if own { count(self.p) } else { 0 } { return; }
        fail(if own { self.p } else { self.p - 1 }, format!("lifetime parameters or bounds on associated type `{}` do not match the trait declaration", g.name(g.tok(self.p - 1) >> 6)));
    }
    /// Reads the parameters and bounds of associated type `a` of trait `i`, whose parameters are in scope.
    #[cold]
    pub fn gat_decl(&mut self, i: u32, a: u32) {
        let g = self.g;
        let (t, x) = (g.traits[i as usize], g.atys[a as usize]);
        self.enter_trait(i, &t);
        let (n, m) = self.generics(t.gt, x.gt, true);
        let args = self.identity(i);
        let args = if m == n { args } else { let l: Vec<Ty> = (n..m).map(|i| t::PARAM0 + i).collect(); let own = g.intern_tuple(&l); g.intern_tuple(&[args, own]) };
        let mut w = vec![];
        if x.gt != 0 { self.param_bounds(x.gt, &mut w, false); }
        let mut l = vec![];
        self.p = x.tok;
        let me = g.intern(Tk::Proj(a, args));
        self.relaxes = false;
        if self.eat(k::COLON) { self.bound_list(me, &mut l); }
        let rlx = self.relaxes;
        self.sized = false;
        self.where_bounds(&mut w);
        if self.t() != k::SEMI { fail(self.p, "expected `;`"); }
        let x = g.atys.at(a as usize);
        (x.b0, x.nb, x.rlx, x.sized) = (g.bounds.extend(&l), l.len() as u32, rlx, self.sized);
        (x.w0, x.nw) = (g.bounds.extend(&w), w.len() as u32);
    }
    /// With the cursor behind the name of an associated type in impl `im`: reads its parameters and goes to the type. The bounds are kept for `check_impl`.
    #[cold]
    pub fn gat_value(&mut self, im: &Impl, id: u32, it: u32) {
        let g = self.g;
        let at = self.p;
        let mut gt = 0;
        if self.at_lt(0) {
            let mut c = 0;
            let (n, end) = g.generics(at, |_, q| if g.tok(q - 1) == kw(s::CONST) { c = GC; });
            if n != 0 { gt = at | c; }
            self.p = end;
        }
        let x = g.atys[it as usize];
        if self.p != at { longer_type(g, at, &x); }
        let (n, m) = if gt | x.np != 0 { self.generics(im.gt, gt, false) } else { (0, 0) };
        if m - n != x.np { fail(at - 1, format!("type `{}` has {} generic parameters but its trait declaration has {}", g.name(x.name), m - n, x.np)); }
        if (gt | x.gt) & GC != 0 && self.cpars(gt, self.module) != self.cpars(x.gt, g.traits[x.tr as usize].module) { fail(at - 1, format!("type `{}` has an incompatible generic parameter for its trait", g.name(x.name))); }
        let mut l = vec![];
        self.szd = 0;
        self.where_bounds(&mut l);
        self.want(k::EQ, "`=`");
        let p = self.p;
        if gt != 0 { self.param_bounds(gt, &mut l, false); }
        self.p = p;
        let _ = self.ty_unsized();
        self.where_bounds(&mut l);
        if self.t() != k::SEMI { fail(self.p, "expected `;`"); }
        self.p = p;
        for i in 0..64 { if self.szd >> i & 1 != 0 { l.push(Bound { tr: g.lang[La::TSIZED as usize], args: t::PARAM0 + i }); } }
        if !l.is_empty() { g.wheres.lock().unwrap().push((id, it, l)); }
    }
    /// For `check_impl`: brings into scope what the trait says of the parameters of its associated type `it`, and returns the arguments of that type in the impl.
    #[cold]
    pub fn gat_impl(&mut self, id: u32, im: &TImpl, it: u32) -> Vec<Ty> {
        let g = self.g;
        let x = g.atys[it as usize];
        let mut l = g.trargs(im.tr, &im.args).to_vec();
        l.extend((0..x.np).map(|i| t::PARAM0 + im.np + i));
        let w: Vec<Bound> = g.bounds.slice(x.w0 as usize, x.nw as usize).iter().map(|b| Bound { tr: b.tr, args: g.subst(b.args, &l) }).collect();
        // What does not depend on its parameters must hold of the impl, the rest is up to who names it.
        let but: Vec<Ty> = (0..im.np + x.np).map(|i| if i < im.np { t::PARAM0 + i } else { t::UNIT }).collect();
        let own: Vec<Bound> = g.wheres.lock().unwrap().iter().filter(|w| (w.0, w.1) == (id, it)).flat_map(|w| w.2.clone()).collect();
        let sized = g.lang[La::TSIZED as usize];
        // What the item of the impl says itself holds for that.
        let (e, s) = (self.env.len(), self.seenp.len());
        self.assume_all(&own);
        for b in &w { if g.subst(b.args, &but) == b.args { self.oblige(b.tr, b.args, im.tok); } }
        self.cut_env(e); self.seenp.truncate(s);
        // What `Self` ends in, if that may have no size.
        let tail = |mut t: Ty| { while mods(t) == 0 && g.tail_type(t) != t::UNIT { t = g.tail_type(t); } t };
        let me = tail(l[0]);
        let open = |t: Ty| t.wrapping_sub(t::PARAM0) < 64 && im.rlx >> (t - t::PARAM0) & 1 != 0 && !g.asks_size(t, g.bounds.slice(im.b0 as usize, im.nb as usize));
        if x.sized && (g.no_size(me) || open(me) && !g.asks_size(me, &own) && !g.asks_size(l[0], &own)) { self.no_size(l[0], im.tok); }
        self.assume_all(&w);
        for b in own { if b.tr != sized { self.prove(b.tr, b.args, im.tok); } else if !(x.sized && b.args == l[0]) && open(tail(b.args)) && !g.asks_size(b.args, &w) { fail(im.tok, format!("impl has stricter requirements than trait: `{}` must have a size", g.tyname(b.args))); } }
        l
    }
}
/// A type with a lifetime that methods only give away as `Self::Item<'l>` of a `&'l self` must have `where Self: 'a`, as rustc asks; see
/// `check_gat_where_clauses` there. What is not plain from the text is accepted.
#[cold]
pub fn lent_by_self(g: &G, i: usize) {
    let t = &g.traits[i];
    // One bound of the trait on a lifetime may give it already.
    let mut q = t.tok;
    while !matches!(g.tok(q) & 63, k::LC | k::EOF) { if g.tok(q) & 63 == k::LIFE { return; } q += if g.tok(q) & 63 == k::LP { g.tok(q) >> 6 } else { 0 } + 1; }
    let (from, to) = (q + 1, q + (g.tok(q) >> 6));
    for a in g.atys.slice(t.t0 as usize, t.nt as usize) {
        if a.tok <= from || a.tok >= to || g.tok(a.tok - 1) != k::GT { continue; }
        let mut q = a.tok - 1;
        while g.tok(q) != k::LT { q -= 1; if q <= from { return; } }
        let at = q - 1;
        if g.tok(at) != tok(k::IDENT, a.name) { continue; }
        // The lifetimes come first. With any other on them this is not plain.
        let mut n = 0;
        while g.tok(q + 1) & 63 == k::LIFE && matches!(g.tok(q + 2), k::COMMA | k::GT) { n += 1; q += 2; }
        if g.tok(q) != k::GT && g.tok(q + 1) != k::GT { continue; }
        let end = (a.tok..to).find(|q| g.tok(*q) == k::SEMI).unwrap_or(to);
        if (a.tok..end).any(|q| g.tok(q) & 63 == k::LIFE) { continue; }
        if (0..n).any(|x| lent(g, from, to, at, end, x) == Some(true)) { fail(at, format!("missing required bound on `{0}`: `where Self: 'a`, as all methods that return it borrow `self` for as long", g.name(a.name))); }
    }
}
/// Do all fns in `q..to` that name the type declared at `at..end` have a `&'l self`, with `'l` as its lifetime number `n`? `None` if that is not known.
#[cold]
fn lent(g: &G, mut q: u32, to: u32, at: u32, end: u32, n: u32) -> Option<bool> {
    let name = g.tok(at);
    let mut all = false;
    while q < to {
        if q == at { q = end; continue; }
        let t = g.tok(q);
        // What is made by a macro, left out or named elsewhere is not looked at.
        if t == k::BANG || t == name && g.tok(q - 1) == k::PATH || t == k::HASH && g.tok(q + 2) & 63 == k::IDENT && g.name(g.tok(q + 2) >> 6).starts_with("cfg") { return None; }
        if t & 63 == k::NTO { return None; }
        if t != kw(s::FN) || g.tok(q + 1) & 63 != k::IDENT { q += if matches!(t & 63, k::LP | k::LB | k::LC) { t >> 6 } else { 0 } + 1; continue; }
        if g.tok(q - 1) == kw(s::ASYNC) || g.tok(q - 2) == kw(s::ASYNC) { return None; }
        let mut p = q + 2;
        if g.tok(p) == k::LT { p = g.skip_angles(p); }
        if g.tok(p) & 63 != k::LP { return None; }
        let ret = p + (g.tok(p) >> 6) + 1;
        let mut e = ret;
        while !matches!(g.tok(e) & 63, k::SEMI | k::LC) && g.tok(e) != kw(s::WHERE) { e += if matches!(g.tok(e) & 63, k::LP | k::LB) { g.tok(e) >> 6 } else { 0 } + 1; if e >= to { return None; } }
        // `&self`, `&'l self`, `&mut self`, `&'l mut self`.
        let mut r = p + 1;
        let mut me = None;
        if g.tok(r) == k::AND {
            r += 1;
            let l = if g.tok(r) & 63 == k::LIFE { r += 1; g.tok(r - 1) >> 6 } else { s::UNDERSCORE };
            if g.tok(r) == kw(s::MUT) { r += 1; }
            if g.tok(r) == kw(s::SELF) && matches!(g.tok(r + 1) & 63, k::COMMA | k::RP) && l != s::STATIC { me = Some(l); }
        }
        let (mut named, mut by_self) = (false, false);
        for q in p..e {
            let t = g.tok(q);
            if t & 63 == k::NTO || t == kw(s::IMPL) || t == kw(s::FOR) || t == kw(s::DYN) { return None; }
            if t != name || g.tok(q - 1) != k::PATH { continue; }
            if g.tok(q - 2) != kw(s::SELFTY) || g.tok(q + 1) != k::LT { return None; }
            named = true;
            let l = q + 2 + 2 * n;
            if (0..n).any(|i| g.tok(q + 2 + 2 * i) & 63 != k::LIFE) || g.tok(l) & 63 != k::LIFE { return None; }
            let l = g.tok(l) >> 6;
            // An elided one is that of `self` only in the result.
            by_self |= me.is_some_and(|m| if l == s::UNDERSCORE { q >= ret } else { m == l });
        }
        if named { if !by_self { return Some(false); } all = true; }
        q = e;
    }
    Some(all)
}
/// The bounds of a list or a `where`, from `q` on, that are lifetimes: `on` gets the name before the `:`, as a token, and where the lifetime is.
fn long_bounds(g: &G, mut q: u32, end: u32, on: &mut impl FnMut(u32, u32)) {
    let mut who = 0;
    while q < end {
        let t = g.tok(q);
        match t & 63 {
            k::LC | k::SEMI | k::EOF | k::SHL => return,
            k::LP | k::LB => q += t >> 6,
            k::LT => { q = g.skip_angles(q); continue; }
            _ if t == k::COMMA => who = 0,
            k::IDENT | k::LIFE if g.tok(q + 1) == k::COLON && (matches!(g.tok(q - 1), k::COMMA | k::LT) || g.tok(q - 1) == kw(s::WHERE)) => who = t,
            k::LIFE if who != 0 && matches!(g.tok(q - 1), k::COLON | k::PLUS) => on(who, q),
            _ => {}
        }
        q += 1;
    }
}
/// Where the text of an item from `q` on has a body or ends.
fn head_end(g: &G, mut q: u32) -> u32 { while !matches!(g.tok(q) & 63, k::LC | k::SEMI | k::EOF) { q += if matches!(g.tok(q) & 63, k::LP | k::LB) { g.tok(q) >> 6 } else { 0 } + 1; } q }
fn forever(g: &G, a: u32, b: u32) -> bool { (a..b).any(|q| g.tok(q) == tok(k::LIFE, s::STATIC)) }
const STRICTER: &str = "impl has stricter requirements than trait";
/// `f` of impl `im` must not ask for `F: 'static` if `tf` of the trait does not. Where that may follow from anything else there it is accepted.
pub fn longer(g: &G, im: &TImpl, f: &Func, tf: &Func) {
    let gt = f.gt & !GC;
    let mut hits = vec![];
    let mut on = |who: u32, q: u32| if who & 63 == k::IDENT && g.tok(q) >> 6 == s::STATIC { hits.push((who >> 6, q)); };
    long_bounds(g, gt + 1, g.skip_angles(gt), &mut on);
    let q = f.sig + (g.tok(f.sig) >> 6) + 1;
    let end = head_end(g, q);
    if let Some(q) = (q..end).find(|q| g.tok(*q) == kw(s::WHERE)) { long_bounds(g, q + 1, end, &mut on); }
    if !hits.is_empty() { longer1(g, im, f, tf, &hits); }
}
#[cold]
fn longer1(g: &G, im: &TImpl, f: &Func, tf: &Func, hits: &[(u32, u32)]) {
    let from = if tf.gt != 0 { tf.gt & !GC } else { tf.sig };
    let mut head = im.tok; while head > 0 && g.tok(head) != kw(s::IMPL) { head -= 1; }
    if forever(g, from, head_end(g, tf.sig)) || forever(g, head, head_end(g, im.tok)) { return; }
    // A bound on a trait that is `'static` itself, as `Any` is.
    let (mut todo, mut seen): (Vec<u32>, Vec<u32>) = (g.bounds.slice(tf.b0 as usize, tf.nb as usize).iter().filter(|b| b.tr & BIND == 0).map(|b| b.tr).collect(), vec![]);
    while let Some(tr) = todo.pop() {
        if seen.contains(&tr) { continue; }
        seen.push(tr);
        let t = &g.traits[tr as usize];
        if forever(g, t.tok, head_end(g, t.tok)) { return; }
        todo.extend(g.bounds.slice(t.b0 as usize, t.ns as usize).iter().filter(|b| b.tr & BIND == 0).map(|b| b.tr));
    }
    let mut names = vec![];
    g.generics(f.gt, |n, _| names.push(n));
    for &(who, q) in hits {
        let Some(i) = names.iter().position(|n| *n == who) else { continue };
        let p = t::PARAM0 + tf.nig as u32 + i as u32;
        // `W<F>` among the parameters may imply it.
        let implied = g.tylist.slice(tf.params as usize, tf.nparams as usize).iter().chain([&tf.ret]).any(|t| { let mut t = *t; while mods(t) != 0 { t = g.deref(t).1; } t != p && g.swap(t, p, t::UNIT) != t });
        if !implied { fail(q, STRICTER); }
    }
}
/// The same for a type with the parameters at `at`, of `x` in the trait: also `'a: 'b`.
#[cold]
fn longer_type(g: &G, at: u32, x: &AType) {
    let mut from = x.tok;
    while g.tok(from) != tok(k::IDENT, x.name) { from -= 1; }
    let told = |a: u32, b: u32| { let mut any = false; let mut on = |_: u32, _: u32| any = true; let e = if g.tok(a) == k::LT { g.skip_angles(a) } else { a }; if e != a { long_bounds(g, a + 1, e, &mut on); } if let Some(q) = (e..b).find(|q| g.tok(*q) == kw(s::WHERE)) { long_bounds(g, q + 1, b, &mut on); } any };
    if told(from + 1, head_end(g, x.tok)) || !told(at, head_end(g, at)) { return; }
    let (end, stop) = (g.skip_angles(at), head_end(g, at));
    let own = |t: u32| (at..end).any(|q| g.tok(q) == t && matches!(g.tok(q - 1), k::LT | k::COMMA));
    let mut on = |who: u32, q: u32| if own(who) && (g.tok(q) >> 6 == s::STATIC || own(g.tok(q)) && g.tok(q) != who) { fail(q, STRICTER); };
    long_bounds(g, at + 1, end, &mut on);
    if let Some(q) = (end..stop).find(|q| g.tok(*q) == kw(s::WHERE)) { long_bounds(g, q + 1, stop, &mut on); }
}
