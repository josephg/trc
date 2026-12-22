//! Generation of fn bodies. Types, integer intervals and borrows are tracked, so the result passes rustc and
//! cannot panic.

use crate::ast::*;
use crate::kinds::*;
use crate::macros::defs::{self, Def, ItemDef, Names, Pool, A};
use crate::names;
use crate::real::Kind;
use crate::rng::Rng;
use crate::world::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// Marks a reference into a temporary of the current statement.
const TEMP: u16 = u16::MAX;
const TABLES: &[(P, S)] = &[(P::U8, "BYTES"), (P::U16, "HALVES"), (P::U32, "WORDS"), (P::U64, "LONGS"), (P::Usize, "SIZES")];

/// Results of earlier rounds that all modules may read.
pub struct Shared {
    pub cost: Vec<AtomicU64>,
    pub called: Vec<AtomicBool>,
}

#[derive(Clone)]
struct Local {
    name: S,
    ty: Ty,
    iv: Iv,
    is_mut: bool,
    dead: bool,
    /// Pending shared borrows: may be read, not written.
    ro: u16,
    /// Pending exclusive borrows: may not be used at all.
    fz: u16,
    /// Locals this reference points into (or came from).
    org: Vec<u16>,
    excl: bool,
    uses: u16,
    mult: u64,
    /// For accumulators: how much may still be added.
    head: i128,
    /// Largest value that may be assigned.
    top: Iv,
    /// This local is a valid index into that slice.
    idx_of: Option<u16>,
    param: bool,
    /// Set for variables of owning types (`--drop`).
    own: Option<Owned>,
}

/// An expression with what is known about its value.
#[derive(Clone)]
pub struct X {
    pub e: E,
    iv: Iv,
    org: Vec<u16>,
    excl: bool,
}
fn val(e: E) -> X {
    X { e, iv: Iv(0, 0), org: vec![], excl: false }
}
fn int(e: E, iv: Iv) -> X {
    X { e, iv, org: vec![], excl: false }
}

#[derive(Clone, Copy, Debug)]
struct Pl {
    l: u16,
    n: u8,
    path: [u16; 2],
    /// Reached through the reference in the local.
    deref: bool,
    ty: Ty,
}

#[derive(Clone)]
enum Mode {
    Val(Vec<u16>),
    Ref(Vec<u16>, bool),
}

#[derive(Clone, Copy, PartialEq)]
enum LoopKind {
    For,
    While,
    Loop,
}

pub struct Gen<'w> {
    w: &'w World,
    sh: &'w Shared,
    pub m: ModId,
    pub rng: Rng,
    pub cnt: [u32; NK],
    pub tot: u32,
    pub code_lines: usize,
    pub comments: usize,
    pub blanks: usize,
    paths: HashMap<Item, S>,
    cur: FnId,
    level: u8,
    ctor: bool,
    this: Option<AdtId>,
    ret: Ty,
    locals: Vec<Local>,
    pub spent: u64,
    cap: u64,
    mult: u64,
    loops: Vec<LoopKind>,
    pre: Vec<St>,
    hoist: bool,
    /// References must point into these locals (or static data).
    allow: Option<Vec<u16>>,
    below: usize,
    early: bool,
    pub called: Vec<FnId>,
    scratch: String,
    /// Receiver of the pending `&mut self` call: its reference arguments must not borrow from it.
    avoid: Vec<u16>,
    /// Lines printed beyond the plan so far.
    debt: i32,
    /// Whether the next statement opens the fn.
    first: bool,
    /// Locals from here on belong to the pattern being made: no shadowing among them.
    pat_from: usize,
    /// Nesting of call arguments.
    nest: u32,
    /// Traits whose methods are called.
    pub needs: std::collections::BTreeSet<u32>,
    /// Whether the context fixes the type of the value being made.
    known: bool,
    /// Imports added while generating, and what they cover.
    pub uses: Vec<(String, Vec<S>)>,
    pub imported: std::collections::HashSet<Item>,
    pub taken: std::collections::HashSet<S>,
    /// Associated type of the impl, while its result type is printed.
    proj: Option<(S, Ty)>,
    pub x: Extra,
}

type R<T> = Option<T>;

fn cast_iv(p: P, iv: Iv, to: P) -> Iv {
    let _ = p;
    if iv.within(to.full()) { iv } else { to.full() }
}

impl<'w> Gen<'w> {
    pub fn new(w: &'w World, sh: &'w Shared, m: ModId) -> Self {
        Gen {
            w, sh, m, rng: Rng::stream(w.cfg.seed, 1000 + m as u64), cnt: [0; NK], tot: 0, code_lines: 0, comments: 0,
            blanks: 0, paths: HashMap::new(), cur: 0, level: 0, ctor: false, this: None, ret: Ty::Unit, locals: vec![],
            spent: 0, cap: 0, mult: 1, loops: vec![], pre: vec![], hoist: false, allow: None, below: usize::MAX,
            early: false, called: vec![], scratch: String::new(), nest: 0, pat_from: usize::MAX, first: true, debt: 0,
            avoid: vec![], needs: Default::default(), known: false, uses: vec![], imported: Default::default(), taken: Default::default(), proj: None, x: Default::default(),
        }
    }
    pub fn world(&self) -> &'w World {
        self.w
    }
    pub fn is_this(&self, a: AdtId) -> bool {
        self.this == Some(a)
    }

    // ---- statistics feedback ----

    fn hit(&mut self, k: K) {
        self.cnt[k as usize] += 1;
        self.tot += 1;
        self.spent += self.mult;
    }
    /// Above 1 if this kind is rarer than its target so far.
    fn want(&self, k: K) -> f64 {
        let t = if self.w.real() { TARGET_REAL[k as usize] } else { TARGET[k as usize].1 };
        let r = t * (self.tot as f64 + 150.0) / (self.cnt[k as usize] as f64 * 1000.0 + t * 150.0);
        (r * r * r).clamp(0.02, 12.0)
    }

    // ---- printing helpers ----

    pub fn path(&mut self, it: Item) -> S {
        if let Some(s) = self.paths.get(&it) {
            return s;
        }
        let mut s = self.w.path(self.m, it);
        if self.w.real() {
            s = self.real_import(it, s);
        }
        self.paths.insert(it, s);
        s
    }
    /// Whether `Self` may stand for `a`. With a lifetime parameter it means `T<'a>`, which is too specific.
    fn selfish(&self, a: AdtId) -> bool {
        self.this == Some(a) && !self.w.adt(a).lifetime
    }
    pub fn set_this(&mut self, a: Option<AdtId>) {
        self.this = a;
    }
    pub fn ty(&mut self, t: Ty, lt: S) -> String {
        if let Some(a) = self.w.mods[self.m as usize].aliases.iter().find(|a| a.ty == t) {
            if self.rng.pct(50) {
                return a.name.to_string();
            }
        }
        if self.w.real() {
            if let Some((n, p)) = self.proj {
                if p == t && self.rng.pct(85) {
                    return format!("Self::{n}");
                }
            }
            if let Ty::Adt(a) = t {
                if let Some(s) = self.real_ty(a) {
                    return s;
                }
            }
        }
        match t {
            Ty::P(p) => p.name().into(),
            Ty::Unit => "()".into(),
            Ty::Adt(a) if self.selfish(a) && self.rng.pct(50) => "Self".into(),
            Ty::Adt(a) => self.path(Item::Adt(a)).into(),
            Ty::Str => format!("&{lt}str"),
            Ty::Ref(t) => format!("&{lt}{}", self.ty(*t, "")),
            Ty::Mut(t) => format!("&{lt}mut {}", self.ty(*t, "")),
            Ty::Slice(t) => format!("&{lt}[{}]", self.ty(*t, "")),
            Ty::SliceMut(t) => format!("&{lt}mut [{}]", self.ty(*t, "")),
            Ty::Arr(t, n) => format!("[{}; {n}]", self.ty(*t, lt)),
            Ty::Tup(v) => {
                let v: Vec<String> = v.iter().map(|&t| self.ty(t, lt)).collect();
                format!("({})", v.join(", "))
            }
            Ty::Ptr(t) => format!("*const {}", self.ty(*t, "")),
        }
    }
    fn apath(&mut self, s: S) -> E {
        self.hit(if s.contains("::") { K::MPath } else { K::Path });
        E::A(s)
    }
    /// The callee path is a node of its own.
    fn callee(&mut self, s: S) {
        self.hit(if s.contains("::") { K::MPath } else { K::Path });
        let last = s.rsplit("::").next().unwrap();
        self.hit(if last.as_bytes()[0].is_ascii_uppercase() { K::Ctor } else { K::Call });
    }
    fn lit(&mut self, s: String) -> E {
        self.hit(K::Lit);
        E::A(leak(s))
    }
    fn b(&mut self, k: K, op: S, a: E, b: E) -> E {
        self.hit(k);
        E::B(op, a.bx(), b.bx())
    }
    fn meth(&mut self, r: E, m: S, a: Vec<E>) -> E {
        self.hit(K::Method);
        E::M(r.bx(), m, a)
    }

    // ---- locals ----

    fn fresh_name(&mut self) -> S {
        for i in 0.. {
            let v = &self.w.vocab;
            let s = v[self.rng.zipf(v.len())];
            let clash = self.locals.iter().rposition(|l| !l.dead && l.name == s);
            match clash {
                None => return s,
                // Shadow now and then.
                Some(c) if i > 0 && c < self.pat_from && self.rng.pct(6) && self.locals[c].ro == 0 && self.locals[c].fz == 0 && !self.locals[c].param => {
                    self.locals[c].dead = true;
                    return s;
                }
                _ if i > 30 => return leak(format!("{s}_{}", self.locals.len())),
                _ => {}
            }
        }
        unreachable!()
    }
    fn push(&mut self, name: S, ty: Ty, is_mut: bool) -> usize {
        let iv = match ty.peel() {
            Ty::P(p) => p.inv(),
            _ => Iv(0, 0),
        };
        self.locals.push(Local {
            name, ty, iv, is_mut, dead: false, ro: 0, fz: 0, org: vec![], excl: false, uses: 0, mult: self.mult, head: 0,
            top: iv, idx_of: None, param: false, own: None,
        });
        self.locals.len() - 1
    }
    fn usable(&self, i: usize) -> bool {
        let l = &self.locals[i];
        !l.dead && l.fz == 0
    }
    /// Locals considered for use: parameters and the most recent ones.
    fn window(&self, n: usize) -> impl Iterator<Item = usize> + '_ {
        let len = self.locals.len();
        let from = len.saturating_sub(n);
        let np = self.locals.iter().take(12).take_while(|l| l.param).count().min(from);
        (0..np).chain(from..len).filter(|&i| self.usable(i))
    }
    /// A read of local `i` ends exclusive borrows of it.
    fn read(&mut self, i: usize) {
        self.locals[i].uses += 1;
        for j in i + 1..self.locals.len() {
            if self.locals[j].excl && self.locals[j].org.contains(&(i as u16)) {
                self.locals[j].dead = true;
            }
        }
    }
    /// A write to local `i` (or through it) ends all borrows of it.
    fn write(&mut self, i: usize) {
        self.locals[i].uses += 1;
        for j in 0..self.locals.len() {
            if j != i && !self.locals[j].org.is_empty() && self.locals[j].org.contains(&(i as u16)) {
                self.locals[j].dead = true;
            }
        }
    }
    fn hold(&mut self, x: &X) {
        for &o in &x.org {
            if o != TEMP {
                let l = &mut self.locals[o as usize];
                if x.excl { l.fz += 1 } else { l.ro += 1 }
            }
        }
    }
    fn release(&mut self, x: &X) {
        for &o in &x.org {
            if o != TEMP {
                let l = &mut self.locals[o as usize];
                if x.excl { l.fz -= 1 } else { l.ro -= 1 }
            }
        }
    }
    fn org_ok(&self, org: &[u16]) -> bool {
        if org.iter().any(|o| self.avoid.contains(o)) {
            return false;
        }
        if self.allow.is_none() && self.below == usize::MAX {
            return true;
        }
        org.iter().all(|&o| {
            o != TEMP && (o as usize) < self.below && self.allow.as_ref().map_or(true, |a| a.contains(&o))
        })
    }

    // ---- places ----

    fn vis_fields(&self, t: Ty) -> &'w [Field] {
        match t {
            Ty::Adt(a) => self.w.adt(a).fields(),
            _ => &[],
        }
    }
    fn sees(&self, t: Ty, f: &Field) -> bool {
        !f.private || matches!(t, Ty::Adt(a) if self.w.adt(a).module == self.m)
    }
    fn each_place(&self, window: usize, mut f: impl FnMut(Pl)) {
        for i in self.window(window) {
            let l = &self.locals[i];
            let li = i as u16;
            f(Pl { l: li, n: 0, path: [0; 2], deref: false, ty: l.ty });
            let base = l.ty.peel();
            let isref = matches!(l.ty, Ty::Ref(_) | Ty::Mut(_));
            if isref {
                f(Pl { l: li, n: 0, path: [0; 2], deref: true, ty: base });
            }
            let sub = |t: Ty, k: usize, g: &mut dyn FnMut(Ty, u16)| match t {
                Ty::Adt(a) => {
                    let _ = k;
                    for (j, fl) in self.w.adt(a).fields().iter().enumerate() {
                        if self.sees(t, fl) {
                            g(fl.ty, j as u16);
                        }
                    }
                }
                Ty::Tup(v) => v.iter().enumerate().for_each(|(j, &t)| g(t, j as u16)),
                _ => {}
            };
            let mut second = vec![];
            sub(base, 0, &mut |t, j| {
                f(Pl { l: li, n: 1, path: [j, 0], deref: isref, ty: t });
                if matches!(t, Ty::Adt(_) | Ty::Tup(_)) {
                    second.push((t, j));
                }
            });
            for (t, j) in second {
                sub(t, 1, &mut |t2, k| f(Pl { l: li, n: 2, path: [j, k], deref: isref, ty: t2 }));
            }
        }
    }
    fn mutable(&self, p: &Pl) -> bool {
        let l = &self.locals[p.l as usize];
        l.ro == 0 && l.fz == 0 && if p.deref { matches!(l.ty, Ty::Mut(_)) } else { l.is_mut }
    }
    /// Roots that a borrow of this place depends on.
    fn place_org(&self, p: &Pl) -> Vec<u16> {
        let l = &self.locals[p.l as usize];
        if p.deref && matches!(l.ty, Ty::Ref(_)) || !p.deref && l.ty.is_ref() {
            return l.org.clone();
        }
        let mut o = l.org.clone();
        if !o.contains(&p.l) {
            o.push(p.l);
        }
        o
    }
    fn weight(&self, p: &Pl) -> f64 {
        let l = &self.locals[p.l as usize];
        let fresh = if l.uses == 0 { 4.0 } else { 1.0 };
        let near = 1.0 + 4.0 / (1.0 + (self.locals.len() - p.l as usize) as f64 / 3.0);
        fresh * near * if p.n == 2 { 0.4 } else { 1.0 } * if p.n > 0 { self.want(K::Field).clamp(0.3, 3.0) } else { 1.0 }
    }
    /// A random place accepted by `ok`.
    fn find(&mut self, window: usize, ok: impl Fn(&Self, &Pl) -> bool) -> R<Pl> {
        let mut v: Vec<Pl> = vec![];
        self.each_place(window, |p| {
            if ok(self, &p) {
                v.push(p)
            }
        });
        if v.is_empty() {
            return None;
        }
        let w: Vec<f64> = v.iter().map(|p| self.weight(p)).collect();
        Some(v[self.rng.weighted(&w)])
    }
    fn field_name(&self, t: Ty, j: u16) -> S {
        match t {
            Ty::Adt(_) => self.vis_fields(t)[j as usize].name,
            _ => ["0", "1", "2", "3", "4", "5"][j as usize],
        }
    }
    /// The place as an expression. With `star`, a dereferenced local without projections is written `*x`.
    fn place(&mut self, p: &Pl, star: bool) -> E {
        let l = p.l as usize;
        self.read(l);
        let (name, lty) = (self.locals[l].name, self.locals[l].ty);
        self.hit(K::Path);
        let mut e = E::A(name);
        let mut t = lty.peel();
        for k in 0..p.n as usize {
            self.hit(K::Field);
            e = E::F(e.bx(), self.field_name(t, p.path[k]));
            t = match t {
                Ty::Adt(_) => self.vis_fields(t)[p.path[k] as usize].ty,
                Ty::Tup(v) => v[p.path[k] as usize],
                _ => unreachable!(),
            };
        }
        if p.deref && p.n == 0 && star {
            self.hit(K::Deref);
            e = E::U("*", e.bx());
        }
        e
    }
    fn place_iv(&self, p: &Pl) -> Iv {
        match p.ty {
            Ty::P(q) if p.n > 0 || p.deref => q.inv(),
            _ => self.locals[p.l as usize].iv,
        }
    }
    fn copy_of(&mut self, p: &Pl) -> X {
        let iv = self.place_iv(p);
        let org = if self.w.has_lt(p.ty) { self.place_org_copy(p) } else { vec![] };
        let excl = !org.is_empty() && self.locals[p.l as usize].excl;
        let e = self.place(p, true);
        X { e, iv, org, excl }
    }
    /// Roots that a reference copied out of this place depends on.
    fn place_org_copy(&self, p: &Pl) -> Vec<u16> {
        let l = &self.locals[p.l as usize];
        let mut o = l.org.clone();
        if (p.deref || l.param) && !matches!(l.ty, Ty::Ref(_)) && !o.contains(&p.l) {
            o.push(p.l);
        }
        o
    }

    // ---- calls ----

    fn callable(&self, f: FnId) -> bool {
        let fu = self.w.func(f);
        if fu.ctor {
            return !self.ctor || self.w.rank(fu.of.unwrap()) < self.w.rank(self.this.unwrap());
        }
        if self.ctor || fu.level >= self.level || (fu.vis.is_empty() && fu.module != self.m) {
            return false;
        }
        if self.w.real() && !self.suits(f) {
            return false;
        }
        self.spent + self.mult * self.sh.cost[self.w.slot(f)].load(Relaxed) <= self.cap
    }
    /// Methods of values at hand whose result satisfies `ok`.
    fn methods(&self, ok: impl Fn(&Func) -> bool) -> Vec<(Pl, FnId)> {
        let mut v = vec![];
        if self.ctor || self.level == 0 || self.nest > 2 {
            return v;
        }
        let refs = self.allow.is_some() || self.below != usize::MAX || !self.avoid.is_empty();
        self.each_place(12, |p| {
            let Ty::Adt(a) = p.ty else { return };
            if p.n == 2 {
                return;
            }
            for &f in &self.w.adt(a).methods {
                let fu = self.w.func(f);
                let fits = match fu.recv {
                    Recv::None => false,
                    Recv::Ref | Recv::Val => true,
                    Recv::Mut => self.mutable(&p) && fu.params.iter().all(|q| self.can_without(q.ty, p.l)),
                };
                if fits && ok(fu) && self.callable(f) {
                    if refs && fu.ret.is_ref() && !(self.org_ok(&self.place_org(&p)) && self.early_ok(&p)) {
                        continue;
                    }
                    v.push((p, f));
                }
            }
        });
        v
    }
    /// Before the end of the fn, results may not go through a local that borrows from an exclusive parameter:
    /// the loan would extend over the rest of the fn.
    fn early_ok(&self, p: &Pl) -> bool {
        let l = &self.locals[p.l as usize];
        !self.early || l.param || l.org.iter().all(|&o| o != TEMP && matches!(self.locals[o as usize].ty, Ty::Ref(_) | Ty::Str | Ty::Slice(_)))
    }
    fn choose_method(&mut self, v: &[(Pl, FnId)]) -> (Pl, FnId) {
        let mut best = v[self.rng.below(v.len())];
        if self.w.real() {
            // Generic code mostly uses its parameters.
            let on: Vec<(Pl, FnId)> = v.iter().copied().filter(|x| matches!(x.0.ty, Ty::Adt(a) if self.w.adt(a).g.kind == Kind::Stand)).collect();
            if !on.is_empty() && on.len() < v.len() && self.rng.pct(75) {
                return self.choose_method(&on);
            }
        }
        if v.len() > 1 {
            let mut score = self.awkward(best.1);
            for _ in 0..if self.w.real() { 8 } else { 3 } {
                let x = v[self.rng.below(v.len())];
                let s = self.awkward(x.1);
                if s < score {
                    (best, score) = (x, s);
                }
            }
        }
        best
    }
    /// Lower for fns whose arguments are at hand and that nothing calls yet.
    fn awkward(&self, f: FnId) -> u32 {
        let fu = self.w.func(f);
        let mut n = (self.sh.called[f as usize].load(Relaxed) || fu.module != self.m) as u32;
        for p in &fu.params {
            let t = p.ty.peel();
            let mut found = false;
            self.each_place(10, |q| found |= q.ty == t || q.ty == p.ty);
            n += !found as u32 * 2;
        }
        n
    }
    fn mark(&mut self, f: FnId) {
        self.spent += self.mult * self.sh.cost[self.w.slot(f)].load(Relaxed);
        self.called.push(f);
        self.needs.extend(self.w.func(f).x.tr);
    }
    fn args(&mut self, f: FnId, d: i32, held: &mut Vec<X>, recv: &[u16]) -> Vec<E> {
        let fu = self.w.func(f);
        let mut out = vec![];
        let (allow, below, early) = (self.allow.take(), self.below, self.early);
        self.below = usize::MAX;
        self.early = false;
        self.nest += 1;
        let avoid = std::mem::take(&mut self.avoid);
        for p in &fu.params {
            self.avoid = if self.w.has_lt(p.ty) { recv.to_vec() } else { vec![] };
            if self.w.has_lt(p.ty) && fu.ret.is_ref() {
                self.avoid.extend(&avoid);
            }
            let x = self.gen(p.ty, d - 1, !fu.x.loose);
            self.hold(&x);
            out.push(x.e.clone());
            held.push(X { e: E::A(""), ..x });
        }
        self.nest -= 1;
        self.avoid = avoid;
        self.allow = allow;
        self.below = below;
        self.early = early;
        out
    }
    fn call_method(&mut self, p: Pl, f: FnId, d: i32) -> X {
        let fu = self.w.func(f);
        let r = self.place(&p, false);
        if fu.recv == Recv::Mut {
            self.write(p.l as usize);
        }
        let mut recv = X { e: E::A(""), iv: Iv(0, 0), org: self.place_org(&p), excl: self.locals[p.l as usize].excl };
        if fu.recv == Recv::Val {
            recv.org.clear();
            recv.excl = false;
        }
        // Two-phase borrows allow reads of the receiver in the arguments of `&mut self` methods.
        self.hold(&recv);
        let mut held = vec![];
        let root = if fu.recv == Recv::Mut { recv.org.clone() } else { vec![] };
        let a = self.args(f, d, &mut held, &root);
        for h in &held {
            self.release(h);
        }
        self.release(&recv);
        self.mark(f);
        let e = self.meth(r, fu.name, a);
        let (org, excl) = if fu.ret.is_ref() { (recv.org, matches!(fu.ret, Ty::Mut(_)) || fu.recv == Recv::Mut || recv.excl) } else { (vec![], false) };
        X { e, iv: self.inv(fu.ret), org, excl }
    }
    /// `x.f(..).g(..)`, where `g` returns a value accepted by `ok`.
    fn chain(&mut self, ok: impl Fn(&Func) -> bool, d: i32) -> R<(X, Ty)> {
        let w = self.w;
        let second = |g: &Self, t: Ty| -> Vec<FnId> {
            let Ty::Adt(a) = t.peel() else { return vec![] };
            let fits = |f: &&FnId| {
                let fu = w.func(**f);
                matches!(fu.recv, Recv::Ref | Recv::Val) && !w.has_lt(fu.ret) && fu.ret != Ty::Unit && ok(fu) && g.callable(**f)
            };
            w.adt(a).methods.iter().filter(fits).copied().collect()
        };
        let ms = self.methods(|f| matches!(f.ret.peel(), Ty::Adt(_)));
        if ms.is_empty() {
            return None;
        }
        for _ in 0..6 {
            let (q, f) = self.choose_method(&ms);
            let v = second(self, w.func(f).ret);
            if v.is_empty() {
                continue;
            }
            let r = self.call_method(q, f, d - 1);
            let mut g = v[self.rng.below(v.len())];
            for &x in &v {
                if self.awkward(x) < self.awkward(g) {
                    g = x;
                }
            }
            let fu = w.func(g);
            self.hold(&r);
            let mut held = vec![];
            let a = self.args(g, d, &mut held, &[]);
            for h in &held {
                self.release(h);
            }
            self.release(&r);
            self.mark(g);
            let e = self.meth(r.e, fu.name, a);
            return Some((int(e, self.inv(fu.ret)), fu.ret));
        }
        None
    }
    fn inv(&self, t: Ty) -> Iv {
        match t {
            Ty::P(p) => p.inv(),
            _ => Iv(0, 0),
        }
    }
    fn fn_path(&mut self, f: FnId) -> S {
        let fu = self.w.func(f);
        match fu.of {
            None => self.path(Item::Fn(f)),
            Some(a) => {
                if self.w.real() {
                    if let Some(s) = self.real_fn_path(f, a) {
                        return s;
                    }
                }
                if self.selfish(a) && self.rng.pct(70) {
                    return leak(format!("Self::{}", fu.name));
                }
                let key = Item::Fn(f);
                if let Some(s) = self.paths.get(&key) {
                    return s;
                }
                let s = leak(format!("{}::{}", self.path(Item::Adt(a)), fu.name));
                self.paths.insert(key, s);
                s
            }
        }
    }
    fn call_fn(&mut self, f: FnId, d: i32) -> X {
        let fu = self.w.func(f);
        let path = self.fn_path(f);
        self.callee(path);
        let mut held = vec![];
        let a = self.args(f, d, &mut held, &[]);
        for h in &held {
            self.release(h);
        }
        self.mark(f);
        let mut org = vec![];
        let mut excl = false;
        if fu.ret.is_ref() {
            for h in &held {
                excl |= h.excl;
                org.extend(h.org.iter().copied().filter(|o| !org.contains(o)).collect::<Vec<_>>());
            }
        }
        X { e: E::Call(path, a), iv: self.inv(fu.ret), org, excl }
    }
    /// A fn without receiver whose result satisfies `ok`.
    fn find_call(&mut self, ok: impl Fn(&Func) -> bool) -> R<FnId> {
        if self.ctor || self.level == 0 || self.nest > 2 {
            return None;
        }
        let md = &self.w.mods[self.m as usize];
        let refs_ok = self.hoist && self.allow.is_none() && self.below == usize::MAX;
        let try_list = |g: &mut Self, v: &[FnId]| -> R<FnId> {
            let mut found = None;
            if v.is_empty() {
                return None;
            }
            let mut score = u32::MAX;
            for _ in 0..10 {
                let f = v[g.rng.zipf(v.len())];
                let fu = g.w.func(f);
                if found != Some(f) && ok(fu) && (refs_ok || !fu.ret.is_ref()) && g.callable(f) {
                    let s = g.awkward(f);
                    if s < score {
                        found = Some(f);
                        score = s;
                    }
                }
            }
            found
        };
        let calls = &self.w.func(self.cur).x.calls;
        if self.level < 100 && !calls.is_empty() && self.rng.pct(40) {
            if let Some(f) = try_list(self, calls) {
                return Some(f);
            }
        }
        if self.rng.pct(60) {
            try_list(self, &md.calls_own).or_else(|| try_list(self, &md.calls_ext))
        } else {
            try_list(self, &md.calls_ext).or_else(|| try_list(self, &md.calls_own))
        }
    }

    // ---- values ----

    fn wrap_iv(p: P, iv: Iv) -> R<Iv> {
        iv.within(p.full()).then_some(iv)
    }

    /// Narrows an integer to `want` if necessary.
    fn fit(&mut self, p: P, x: X, want: Iv) -> X {
        if x.iv.within(want) {
            return x;
        }
        let lo = if x.iv.0 < 0 { -1 } else { 0 };
        let max = want.1;
        if (self.want(K::Bit) > self.want(K::Arith) || want.0 > lo * max) && want.0 <= 0 {
            let m = *[0xffff, 0xfff, 0x3ff, 0xff, 0x7f, 0x3f, 0x1f, 0xf, 7, 3, 1].iter().filter(|&&m| m <= max).nth(self.rng.below(2)).unwrap_or(&0);
            let l = self.lit(format!("{m:#x}"));
            return int(self.b(K::Bit, "&", x.e, l), Iv(0, m));
        }
        let ms: Vec<i128> = [10_000, 4096, 1000, 997, 256, 100, 64, 10, 7, 3, 2].into_iter().filter(|&m| m - 1 <= max && m <= p.full().1).collect();
        let m = if ms.is_empty() { 1 } else { ms[self.rng.below(ms.len().min(4))] };
        let l = self.lit(m.to_string());
        int(self.b(K::Arith, "%", x.e, l), Iv(lo * (m - 1), m - 1))
    }

    fn int_lit(&mut self, p: P, typed: bool, hi: i128) -> X {
        let hi = hi.min(p.inv().1).max(0) as i64;
        let v = match self.rng.below(10) {
            0..=4 => self.rng.range(0, 4.min(hi)),
            5..=7 => self.rng.range(0, 64.min(hi)),
            _ => self.rng.range(0, 1000.min(hi)),
        };
        let mut s = if v > 9 && self.rng.pct(15) { format!("{v:#x}") } else { v.to_string() };
        if typed {
            s = if p == P::U8 && s.starts_with("0x") { format!("{v}_u8") } else { s + p.name() };
        }
        let mut e = self.lit(s);
        let mut iv = Iv(v as i128, v as i128);
        if p.signed() && v > 0 && self.rng.pct(8) {
            self.hit(K::Other);
            e = E::U("-", e.bx());
            iv = Iv(-iv.1, -iv.1);
        }
        int(e, iv)
    }

    fn find_const(&mut self, t: Ty) -> R<X> {
        let md = &self.w.mods[self.m as usize];
        let mut v: Vec<(ConstId, bool)> = vec![];
        for &c in md.consts.iter().chain(&md.consts_ext) {
            let k = self.w.konst(c);
            if k.ty == t && !k.is_mut {
                v.push((c, false));
            }
        }
        if let Some(a) = self.this {
            for &c in &self.w.adt(a).consts {
                let k = self.w.konst(c);
                if k.ty == t && (k.module == self.m || k.vis != "") {
                    v.push((c, true));
                    v.push((c, true));
                }
            }
        }
        if v.is_empty() {
            return None;
        }
        let (c, assoc) = v[self.rng.below(v.len())];
        let k = self.w.konst(c);
        self.needs.extend(self.w.r.consts.get(&c));
        let s = if assoc { leak(format!("Self::{}", k.name)) } else { self.path(Item::Const(c)) };
        Some(int(self.apath(s), k.iv))
    }

    /// An integer of type `p` with any interval. `known`: the context fixes the type of a bare literal.
    fn num(&mut self, p: P, d: i32, known: bool) -> X {
        let t = Ty::P(p);
        let place = self.find(36, |_, q| q.ty == t);
        let leaf = d <= 0;
        let methods = if leaf && self.rng.pct(50) { vec![] } else { self.methods(|f| f.ret == t) };
        let mut o: Vec<(u8, f64)> = vec![];
        if place.is_some() {
            o.push((0, 7.0));
        }
        let lw = self.want(K::Lit) * if known { 1.6 } else { 0.12 };
        o.push((1, if place.is_none() { lw.max(0.1) } else { lw }));
        o.push((2, 1.5 * self.want(K::Path).max(0.3)));
        if !methods.is_empty() {
            o.push((3, 8.0 * self.want(K::Method)));
        }
        if !leaf {
            o.push((4, 1.6 * self.want(K::Call)));
            o.push((6, 0.7 * self.want(K::Arith)));
            o.push((7, 0.5 * self.want(K::Bit)));
            o.push((9, 0.25 * self.want(K::Method)));
        }
        if d > -2 {
            o.push((11, 5.0 * self.want(K::Method)));
            o.push((5, 1.0 * self.want(K::Index)));
        }
        o.push((8, if place.is_some() || leaf { 0.5 } else { 1.0 } * self.want(K::Cast)));
        if p == P::Usize {
            o.push((10, 1.2 * self.want(K::Method)));
        }
        for _ in 0..6 {
            let w: Vec<f64> = o.iter().map(|x| x.1).collect();
            match o[self.rng.weighted(&w)].0 {
                0 => return self.copy_of(&place.unwrap()),
                1 => return self.int_lit(p, !known, 1 << 20),
                2 => {
                    if let Some(x) = self.find_const(t) {
                        return x;
                    }
                    if self.rng.pct(8) {
                        let max = self.rng.pct(70);
                        let s = leak(format!("{}::{}", p.name(), if max { "MAX" } else { "MIN" }));
                        let f = p.full();
                        let v = if max { f.1 } else { f.0 };
                        return int(self.apath(s), Iv(v, v));
                    }
                }
                3 => {
                    let (q, f) = self.choose_method(&methods);
                    return self.call_method(q, f, d);
                }
                4 => {
                    if let Some(f) = self.find_call(|f| f.ret == t) {
                        return self.call_fn(f, d);
                    }
                }
                5 => {
                    if let Some(x) = self.index(p, d) {
                        return x;
                    }
                }
                11 => {
                    if let Some((x, _)) = self.chain(|f| f.ret == t, d) {
                        return x;
                    }
                }
                6 => return self.arith(p, d),
                7 => return self.bits(p, d),
                8 => {
                    if let Some(x) = self.cast(p, d) {
                        return x;
                    }
                }
                9 => {
                    let a = self.num(p, d - 1, false);
                    let b = self.num(p, 0, true);
                    let m = self.rng.pick(&["wrapping_add", "wrapping_add", "wrapping_sub", "wrapping_mul"]);
                    let iv = match m {
                        "wrapping_add" => Iv(a.iv.0 + b.iv.0, a.iv.1 + b.iv.1),
                        "wrapping_sub" => Iv(a.iv.0 - b.iv.1, a.iv.1 - b.iv.0),
                        _ => Self::mul_iv(a.iv, b.iv),
                    };
                    return int(self.meth(a.e, m, vec![b.e]), Self::wrap_iv(p, iv).unwrap_or(p.full()));
                }
                _ => {
                    if let Some(q) = self.find(36, |_, q| matches!(q.ty, Ty::Slice(_) | Ty::Str | Ty::Arr(..))) {
                        let e = self.place(&q, false);
                        let iv = match q.ty {
                            Ty::Arr(_, n) => Iv(n as i128, n as i128),
                            Ty::Str => Iv(0, 100),
                            _ => Iv(1, 64),
                        };
                        return int(self.meth(e, "len", vec![]), iv);
                    }
                }
            }
        }
        match place {
            Some(q) => self.copy_of(&q),
            None => self.int_lit(p, !known, 1 << 20),
        }
    }
    fn mul_iv(a: Iv, b: Iv) -> Iv {
        let v = [a.0 * b.0, a.0 * b.1, a.1 * b.0, a.1 * b.1];
        Iv(*v.iter().min().unwrap(), *v.iter().max().unwrap())
    }

    fn arith(&mut self, p: P, d: i32) -> X {
        let a = self.num(p, d - 1, false);
        let op = self.rng.pick(&["+", "+", "+", "+", "-", "-", "*", "*", "/", "%"]);
        if op == "/" || op == "%" {
            let b = if self.rng.pct(70) || p.signed() {
                let v = self.rng.pick(&[2, 3, 4, 7, 8, 10, 16, 100]);
                int(self.lit(v.to_string()), Iv(v, v))
            } else {
                let x = self.num(p, 0, false);
                if x.iv.0 >= 1 {
                    x
                } else {
                    let one = self.lit("1".into());
                    int(self.b(K::Bit, "|", x.e, one), Iv(1, p.full().1))
                }
            };
            let iv = if op == "/" {
                let v = [a.iv.0 / b.iv.0, a.iv.0 / b.iv.1, a.iv.1 / b.iv.0, a.iv.1 / b.iv.1];
                Iv(*v.iter().min().unwrap(), *v.iter().max().unwrap())
            } else {
                let m = b.iv.1 - 1;
                Iv(if a.iv.0 < 0 { -m } else { 0 }, m.min(a.iv.1.max(-a.iv.0)))
            };
            return int(self.b(K::Arith, op, a.e, b.e), iv);
        }
        let b = if self.rng.pct(45) { self.int_lit(p, false, 100) } else { self.num(p, d - 2, true) };
        let iv = match op {
            "+" => Iv(a.iv.0 + b.iv.0, a.iv.1 + b.iv.1),
            "-" => Iv(a.iv.0 - b.iv.1, a.iv.1 - b.iv.0),
            _ => Self::mul_iv(a.iv, b.iv),
        };
        if let Some(iv) = Self::wrap_iv(p, iv) {
            return int(self.b(K::Arith, op, a.e, b.e), iv);
        }
        let m = match op {
            "+" => "wrapping_add",
            "-" => "wrapping_sub",
            _ => "wrapping_mul",
        };
        int(self.meth(a.e, m, vec![b.e]), p.full())
    }

    fn bits(&mut self, p: P, d: i32) -> X {
        let a = self.num(p, d - 1, false);
        let f = p.full();
        let up = |m: i128| (1i128 << (128 - (m.max(0) as u128).leading_zeros())) - 1;
        match self.rng.below(6) {
            0 | 1 => {
                let k = self.rng.below(p.bits() as usize - 1).min(12) as i128;
                let (op, iv) = if self.rng.pct(50) {
                    ("<<", if a.iv.0 >= 0 { Self::wrap_iv(p, Iv(a.iv.0 << k, a.iv.1 << k)).unwrap_or(f) } else { f })
                } else {
                    (">>", Iv(a.iv.0 >> k, a.iv.1 >> k))
                };
                let l = self.lit(k.to_string());
                int(self.b(K::Bit, op, a.e, l), iv)
            }
            2 | 3 => {
                let m = self.rng.pick(&[1i128, 3, 7, 0xf, 0x1f, 0x3f, 0x7f]);
                let l = self.lit(if m > 9 { format!("{m:#x}") } else { m.to_string() });
                int(self.b(K::Bit, "&", a.e, l), Iv(0, m))
            }
            _ => {
                let b = self.num(p, 0, true);
                let iv = if a.iv.0 >= 0 && b.iv.0 >= 0 { Iv(0, up(a.iv.1.max(b.iv.1))) } else { f };
                let op = self.rng.pick(&["|", "^"]);
                int(self.b(K::Bit, op, a.e, b.e), iv)
            }
        }
    }

    fn cast(&mut self, p: P, d: i32) -> R<X> {
        if self.rng.pct(15) {
            if let Some(q) = self.find(36, |g, q| matches!(q.ty, Ty::Adt(a) if g.w.adt(a).all_unit())) {
                let x = self.copy_of(&q);
                self.hit(K::Cast);
                return Some(int(E::C(x.e.bx(), p.name()), Iv(0, 2000).within(p.full()).then_some(Iv(0, 2000)).unwrap_or(p.full())));
            }
        }
        let q = self.find(36, |_, q| matches!(q.ty, Ty::P(o) if o != p))?;
        let Ty::P(o) = q.ty else { return None };
        let x = if d > 1 && o.is_int() && self.rng.pct(25) { self.num(o, d - 1, false) } else { self.copy_of(&q) };
        let iv = match o {
            P::Bool => Iv(0, 1),
            P::Char => cast_iv(o, Iv(0, 0x10ffff), p),
            _ => cast_iv(o, x.iv, p),
        };
        self.hit(K::Cast);
        Some(int(E::C(x.e.bx(), p.name()), iv))
    }

    /// An index expression below `n` (array), or valid for the slice held by local `s`.
    fn idx(&mut self, n: u32, s: Option<(u16, E)>, d: i32) -> E {
        if let Some((l, _)) = &s {
            let l = *l;
            if let Some(q) = self.find(36, |g, q| q.n == 0 && !q.deref && g.locals[q.l as usize].idx_of == Some(l)) {
                if self.rng.pct(85) {
                    return self.copy_of(&q).e;
                }
            }
        }
        let min_len = if s.is_some() { 1 } else { n as i128 };
        if self.rng.pct(30) {
            return self.int_lit(P::Usize, false, min_len - 1).e;
        }
        let ok = Iv(0, min_len - 1);
        if let Some(q) = self.find(36, |g, q| q.ty == Ty::P(P::Usize) && g.place_iv(q).within(ok)) {
            return self.copy_of(&q).e;
        }
        let x = self.num(P::Usize, d.min(2) - 1, true);
        if x.iv.within(ok) {
            return x.e;
        }
        match s {
            Some((_, se)) => {
                self.hit(K::Path);
                let l = self.meth(se, "len", vec![]);
                self.b(K::Arith, "%", x.e, l)
            }
            None => {
                let pow = n.is_power_of_two() && self.rng.pct(50);
                let l = self.lit(if pow { n - 1 } else { n }.to_string());
                if pow { self.b(K::Bit, "&", x.e, l) } else { self.b(K::Arith, "%", x.e, l) }
            }
        }
    }
    /// What stays borrowed while an index into `q` is evaluated.
    fn base_hold(&self, q: &Pl) -> X {
        let excl = self.locals[q.l as usize].excl;
        X { e: E::A(""), iv: Iv(0, 0), org: if excl { self.place_org(q) } else { vec![q.l] }, excl }
    }
    fn index(&mut self, p: P, d: i32) -> R<X> {
        let t = Ty::P(p);
        let elem = |x: Ty| matches!(x, Ty::Arr(e, _) | Ty::Slice(e) if *e == t);
        if let Some(q) = self.find(36, |_, q| elem(q.ty)) {
            let base = self.place(&q, false);
            // The index is evaluated while the base is not yet borrowed, but keep it simple.
            let held = self.base_hold(&q);
            self.hold(&held);
            let i = match q.ty {
                Ty::Arr(_, n) => self.idx(n, None, d),
                _ if q.n == 0 => self.idx(1, Some((q.l, base.clone())), d),
                _ => self.idx(1, None, d),
            };
            self.release(&held);
            self.hit(K::Index);
            return Some(int(E::I(base.bx(), i.bx()), p.inv()));
        }
        // A static table.
        let md = &self.w.mods[self.m as usize];
        let v: Vec<ConstId> = md.consts.iter().copied().filter(|&c| matches!(self.w.konst(c).ty, Ty::Arr(e, _) if *e == t)).collect();
        let (path, n, iv) = if v.is_empty() {
            let (_, s) = TABLES.iter().find(|x| x.0 == p)?;
            (self.path(Item::Support(s)), 64, p.inv())
        } else {
            let c = v[self.rng.below(v.len())];
            let Ty::Arr(_, n) = self.w.konst(c).ty else { return None };
            (self.path(Item::Const(c)), n, self.w.konst(c).iv)
        };
        let b = self.apath(path);
        let i = self.idx(n, None, d);
        self.hit(K::Index);
        Some(int(E::I(b.bx(), i.bx()), iv))
    }

    pub fn cond(&mut self, d: i32) -> E {
        self.boolean(d, true)
    }
    fn boolean(&mut self, d: i32, in_cond: bool) -> E {
        let t = Ty::P(P::Bool);
        let place = self.find(36, |_, q| q.ty == t);
        let methods = self.methods(|f| f.ret == t);
        let mut o = vec![(0u8, 5.0 * self.want(K::Cmp) + 0.1)];
        if place.is_some() {
            o.push((1, 4.0));
        }
        if !methods.is_empty() {
            o.push((2, 10.0 * self.want(K::Method)));
        }
        if d > 0 {
            o.push((3, 2.0 * self.want(K::Logic)));
            o.push((4, 1.0));
            o.push((7, 8.0 * self.want(K::Method)));
            o.push((5, 1.5 * self.want(K::Call)));
        }
        if !in_cond {
            o.push((6, 2.5 * self.want(K::Lit)));
        }
        for _ in 0..4 {
            let w: Vec<f64> = o.iter().map(|x| x.1).collect();
            match o[self.rng.weighted(&w)].0 {
                0 => break,
                1 => return self.copy_of(&place.unwrap()).e,
                2 => {
                    let (q, f) = self.choose_method(&methods);
                    return self.call_method(q, f, d).e;
                }
                3 => {
                    let a = self.boolean(d - 1, true);
                    let b = self.boolean(d - 1, true);
                    let op = self.rng.pick(&["&&", "||"]);
                    return self.b(K::Logic, op, a, b);
                }
                4 => {
                    let a = self.boolean(0, true);
                    if matches!(a, E::B(..)) {
                        return a;
                    }
                    self.hit(K::Other);
                    return E::U("!", a.bx());
                }
                7 => {
                    if let Some((x, _)) = self.chain(|f| f.ret == t, d) {
                        return x.e;
                    }
                }
                5 => {
                    if let Some(f) = self.find_call(|f| f.ret == t) {
                        return self.call_fn(f, d).e;
                    }
                }
                _ => {
                    let s = self.rng.pick(&["true", "false"]);
                    return self.lit(s.into());
                }
            }
        }
        self.compare(d)
    }
    fn compare(&mut self, d: i32) -> E {
        let q = self.find(36, |_, q| matches!(q.ty, Ty::P(p) if p != P::Bool) || matches!(q.ty, Ty::Slice(_) | Ty::Str | Ty::Ptr(_)));
        let op = self.rng.pick(&["==", "==", "==", "!=", "!=", "<", "<", ">", ">", "<=", ">="]);
        let (p, a) = match q {
            Some(q) => match q.ty {
                Ty::P(p) => (p, if d > 0 && p.is_int() && self.rng.pct(35) { self.num(p, d - 1, false).e } else { self.copy_of(&q).e }),
                Ty::Ptr(_) => {
                    let e = self.place(&q, false);
                    return self.meth(e, "is_null", vec![]);
                }
                _ => {
                    let e = self.place(&q, false);
                    (P::Usize, self.meth(e, "len", vec![]))
                }
            },
            None => {
                let p = self.rng.pick(&[P::U32, P::Usize]);
                (p, self.num(p, d, false).e)
            }
        };
        let b = if p == P::Char {
            let x = self.gen(Ty::P(p), 0, true).e;
            x
        } else if self.rng.pct(if self.w.real() { 25 } else { 40 }) {
            self.int_lit(p, false, 1000).e
        } else {
            self.num(p, d - 1, true).e
        };
        self.b(K::Cmp, op, a, b)
    }

    /// A value of type `t` that keeps the invariants of `t`.
    pub fn gen(&mut self, t: Ty, d: i32, known: bool) -> X {
        match t {
            Ty::P(P::Bool) => val(self.boolean(d, false)),
            Ty::P(P::Char) => self.character(d),
            Ty::P(p) => {
                let x = self.num(p, d, known);
                self.fit(p, x, p.inv())
            }
            Ty::Adt(a) => {
                self.known = known;
                self.adt(a, d)
            }
            Ty::Str => self.string(d),
            Ty::Ref(i) => self.reference(*i, d),
            Ty::Mut(i) => self.mutref(*i, d),
            Ty::Slice(e) => self.slice(*e, d),
            Ty::SliceMut(_) => unreachable!(),
            Ty::Unit => {
                self.hit(K::Tuple);
                val(E::T(vec![]))
            }
            Ty::Arr(e, n) => {
                if let Some(q) = self.find(36, |_, q| q.ty == t) {
                    if self.rng.pct(80) {
                        return self.copy_of(&q);
                    }
                }
                self.hit(K::Other);
                if n <= 4 {
                    let v = (0..n).map(|_| self.gen(*e, d.min(1) - 1, known).e).collect();
                    val(E::Arr(v))
                } else {
                    let x = self.gen(*e, 0, known);
                    self.hit(K::Lit);
                    val(E::Rep(x.e.bx(), leak(n.to_string())))
                }
            }
            Ty::Tup(v) => {
                if let Some(q) = self.find(36, |_, q| q.ty == t) {
                    if self.rng.pct(30) {
                        return self.copy_of(&q);
                    }
                }
                let ms = self.methods(|f| f.ret == t);
                if !ms.is_empty() && self.rng.pct(40) {
                    let (q, f) = self.choose_method(&ms);
                    return self.call_method(q, f, d);
                }
                let e = v.iter().map(|&t| self.gen(t, d - 1, known).e).collect();
                self.hit(K::Tuple);
                val(E::T(e))
            }
            Ty::Ptr(e) => {
                if let Some(q) = self.find(36, |_, q| q.ty == t) {
                    if self.rng.pct(85) {
                        return self.copy_of(&q);
                    }
                }
                let Ty::P(p) = *e else { unreachable!() };
                if self.rng.pct(20) {
                    self.hit(K::Cast);
                    let z = self.lit("0usize".into());
                    return val(E::C(z.bx(), leak(format!("*const {}", p.name()))));
                }
                let s = TABLES.iter().find(|x| x.0 == p).unwrap().1;
                let path = self.path(Item::Support(s));
                let b = self.apath(path);
                let z = self.lit("0".into());
                self.hit(K::Index);
                self.hit(K::Ref);
                let r = E::U("&", E::I(b.bx(), z.bx()).bx());
                if known {
                    return val(r);
                }
                self.hit(K::Cast);
                val(E::C(r.bx(), leak(format!("*const {}", p.name()))))
            }
        }
    }

    fn character(&mut self, d: i32) -> X {
        let t = Ty::P(P::Char);
        if self.rng.pct(65) {
            if let Some(q) = self.find(36, |_, q| q.ty == t) {
                return self.copy_of(&q);
            }
        }
        let ms = self.methods(|f| f.ret == t);
        if !ms.is_empty() && self.rng.pct(50) {
            let (q, f) = self.choose_method(&ms);
            return self.call_method(q, f, d);
        }
        if self.rng.pct(35) {
            if let Some(q) = self.find(36, |_, q| q.ty == Ty::P(P::U8)) {
                let e = self.place(&q, true);
                self.hit(K::Cast);
                return val(E::C(e.bx(), "char"));
            }
        }
        let s = self.rng.pick(&["'a'", "'z'", "'0'", "' '", "'_'", "'\\n'", "'\\''", "'x'", "'-'", "'\\u{3b1}'", "'é'"]);
        val(self.lit(s.into()))
    }

    fn string(&mut self, d: i32) -> X {
        let place = self.find(36, |g, q| q.ty == Ty::Str && g.org_ok(&g.place_org_copy(q)) && g.early_ok(q));
        if let Some(q) = place {
            if self.rng.pct(65) {
                return self.copy_of(&q);
            }
        }
        let ms = self.methods(|f| f.ret == Ty::Str);
        if !ms.is_empty() && self.rng.pct(60) {
            let (q, f) = self.choose_method(&ms);
            return self.call_method(q, f, d);
        }
        if self.rng.pct(12) {
            if let Some(x) = self.find_const(Ty::Str) {
                return x;
            }
        }
        let n = self.rng.pick(&[1, 1, 1, 2, 3, 5]);
        let s = names::sentence(&mut self.rng, n);
        let s = if self.rng.pct(50) { s.to_lowercase() } else { s };
        val(self.lit(format!("\"{s}\"")))
    }

    fn adt(&mut self, a: AdtId, d: i32) -> X {
        let t = Ty::Adt(a);
        let ad = self.w.adt(a);
        if ad.g.kind == Kind::Stand {
            return self.stand_in(a, d);
        }
        let known = self.known;
        let me = self.ctor && self.this == Some(a);
        let place = if me { None } else { self.find(36, |g, q| q.ty == t && (!ad.lifetime || g.org_ok(&g.place_org_copy(q)) && g.early_ok(q))) };
        let methods = self.methods(|f| f.ret == t);
        let mut o: Vec<(u8, f64)> = vec![];
        if place.is_some() {
            o.push((0, 5.0));
        }
        if !me && !ad.g.no_ctor && self.suits(ad.ctor) && (!self.ctor || self.w.rank(a) < self.w.rank(self.this.unwrap())) {
            o.push((1, 0.8 * self.want(K::Call)));
        }
        if !methods.is_empty() {
            o.push((2, 4.0 * self.want(K::Method)));
        }
        if d > 0 && !me {
            o.push((3, 3.0 * self.want(K::Call)));
        }
        let open = ad.is_enum || ad.module == self.m || ad.fields().iter().all(|f| !f.private);
        if open && (d > 0 || me || ad.is_enum) && (ad.is_enum || ad.fields().len() <= 12 || me) {
            o.push((4, if ad.is_enum || ad.variants[0].shape == Shape::Tuple { 4.0 * self.want(K::Ctor).max(0.2) } else { 3.0 * self.want(K::SLit) }));
        }
        for _ in 0..4 {
            if o.is_empty() {
                break;
            }
            let w: Vec<f64> = o.iter().map(|x| x.1).collect();
            match o[self.rng.weighted(&w)].0 {
                0 => return self.copy_of(&place.unwrap()),
                1 => break,
                2 => {
                    let (q, f) = self.choose_method(&methods);
                    return self.call_method(q, f, d);
                }
                3 => {
                    if let Some(f) = self.find_call(|f| f.ret == t && !f.ctor) {
                        return self.call_fn(f, d);
                    }
                }
                _ => {
                    self.known = known;
                    return self.build(a, d);
                }
            }
        }
        if me || ad.g.no_ctor {
            self.known = known;
            return self.build(a, d);
        }
        if let (Some(q), false) = (&place, self.suits(ad.ctor)) {
            return self.copy_of(q);
        }
        self.call_fn(ad.ctor, d)
    }
    /// Struct literal, tuple struct or variant.
    fn build(&mut self, a: AdtId, d: i32) -> X {
        let ad = self.w.adt(a);
        if self.w.real() {
            return self.build_real(a, d);
        }
        let vi = if ad.is_enum {
            let mut i = self.rng.below(ad.variants.len());
            let j = self.rng.below(ad.variants.len());
            if self.want(K::Ctor) > 1.0 {
                i = (0..3).map(|_| self.rng.below(ad.variants.len())).find(|&i| ad.variants[i].shape == Shape::Tuple).unwrap_or(i);
            }
            if d < 0 && ad.variants[j].fields.len() < ad.variants[i].fields.len() { j } else { i }
        } else {
            0
        };
        self.build_variant(a, vi, d)
    }
    fn build_variant(&mut self, a: AdtId, vi: usize, d: i32) -> X {
        let ad = self.w.adt(a);
        let v = &ad.variants[vi];
        let known = std::mem::replace(&mut self.known, true);
        let of = self.w.generic(a).map(|g| g.0);
        let path: S = if ad.is_enum && !known && of.is_some_and(|g| !self.w.determined(g, vi)) {
            leak(format!("{}::{}", self.turbofish(a), v.name))
        } else if ad.is_enum {
            if (self.selfish(a) || self.ctor && self.this == Some(a)) && self.rng.pct(60) {
                leak(format!("Self::{}", v.name))
            } else {
                self.path(Item::Variant(a, vi as u16))
            }
        } else if (self.selfish(a) || self.ctor && self.this == Some(a)) && self.rng.pct(60) {
            "Self"
        } else {
            self.path(Item::Adt(a))
        };
        if v.shape == Shape::Unit {
            return val(self.apath(path));
        }
        if v.shape == Shape::Tuple {
            self.callee(path);
        }
        let mut es = vec![];
        let mut held: Vec<X> = vec![];
        let base = !ad.is_enum && !self.ctor && v.shape == Shape::Named && v.fields.len() > 2 && self.rng.pct(20);
        let base = if base { self.find(36, |g, q| q.ty == Ty::Adt(a) && (!ad.lifetime || g.org_ok(&g.place_org_copy(q)) && g.early_ok(q))) } else { None };
        for (i, f) in v.fields.iter().enumerate() {
            if base.is_some() && self.rng.pct(60) {
                continue;
            }
            let x = self.gen(f.ty, d - 1, known || !of.is_some_and(|g| self.w.dependent(g, vi, i)));
            self.hold(&x);
            es.push((f.name, x.e.clone()));
            held.push(X { e: E::A(""), ..x });
        }
        for h in &held {
            self.release(h);
        }
        let mut excl = held.iter().any(|h| h.excl);
        let mut org: Vec<u16> = held.into_iter().flat_map(|h| h.org).collect();
        let base = base.map(|q| {
            let x = self.copy_of(&q);
            org.extend(x.org);
            excl |= x.excl;
            x.e.bx()
        });
        org.sort();
        org.dedup();
        let e = if v.shape == Shape::Tuple {
            E::Call(path, es.into_iter().map(|x| x.1).collect())
        } else {
            self.hit(K::SLit);
            E::SL(path, es, base)
        };
        X { e, iv: Iv(0, 0), org, excl }
    }

    // ---- profile `real` ----

    /// Whether a value of this type can be made here: those of stand-ins only come from places and calls.
    fn can(&self, t: Ty) -> bool {
        self.can_without(t, u16::MAX)
    }
    /// The same without help from one local, which is borrowed at the time.
    fn can_without(&self, t: Ty, l: u16) -> bool {
        if !self.w.open(t) {
            return true;
        }
        match t {
            Ty::Adt(a) if self.w.adt(a).is_enum => self.w.adt(a).variants.iter().any(|v| v.fields.iter().all(|f| self.can_without(f.ty, l))),
            Ty::Adt(a) => {
                let mut found = self.maker(a).is_some();
                self.each_place(36, |q| found |= q.ty == t && q.l != l);
                found || self.w.generic(a).is_some_and(|g| g.1.iter().all(|&t| self.can_without(t, l)))
            }
            Ty::Ref(t) | Ty::Mut(t) | Ty::Slice(t) | Ty::Arr(t, _) => self.can_without(*t, l),
            _ => true,
        }
    }
    /// Whether `f` is a fn to call as it is, with arguments at hand.
    fn suits(&self, f: FnId) -> bool {
        let fu = self.w.func(f);
        (fu.x.own.is_empty() || fu.x.master.is_some()) && fu.params.iter().all(|p| self.can(p.ty))
    }
    /// `T::make()` without arguments, for stand-ins whose bounds offer it.
    fn maker(&self, a: AdtId) -> Option<FnId> {
        let ad = self.w.adt(a);
        let ok = |f: &Func| f.recv == Recv::None && f.ret == Ty::Adt(a) && f.params.is_empty() && f.level < self.level;
        ad.methods.iter().copied().find(|&f| ad.g.kind == Kind::Stand && !self.ctor && ok(self.w.func(f)))
    }
    fn stand_in(&mut self, a: AdtId, d: i32) -> X {
        let t = Ty::Adt(a);
        let place = self.find(36, |_, q| q.ty == t);
        let ms = if place.is_none() || d > 0 { self.methods(|f| f.ret == t) } else { vec![] };
        // A value from nothing is the last resort, but the only one in the arguments of the methods above.
        let last = place.is_none() && self.nest > 0 && self.maker(a).is_some();
        if !ms.is_empty() && !last && (place.is_none() || self.rng.pct(40)) {
            let (q, f) = self.choose_method(&ms);
            return self.call_method(q, f, d);
        }
        if let Some(q) = place {
            return self.copy_of(&q);
        }
        match self.maker(a) {
            Some(f) => self.call_fn(f, d),
            None => val(self.never()),
        }
    }
    /// `build` for this profile, whose enums include options and results.
    fn build_real(&mut self, a: AdtId, d: i32) -> X {
        let ad = self.w.adt(a);
        let known = self.known;
        let v: Vec<usize> = (0..ad.variants.len()).filter(|&i| ad.variants[i].fields.iter().all(|f| self.can(f.ty))).collect();
        if v.is_empty() {
            let t = Ty::Adt(a);
            return match self.find(36, |_, q| q.ty == t) {
                Some(q) => self.copy_of(&q),
                None => val(self.never()),
            };
        }
        let mut i = v[self.rng.below(v.len())];
        if self.w.generic(a).is_some_and(|g| self.w.adt(g.0).module == 0) && self.rng.pct(35) {
            // Success is written more often than failure.
            i = *v.iter().rev().find(|&&i| ad.variants[i].name != "Err").unwrap_or(&i);
        }
        if d < 0 {
            i = v.into_iter().min_by_key(|&j| ad.variants[j].fields.len()).unwrap();
        }
        self.known = known;
        self.build_variant(a, i, d)
    }

    /// `&t`
    fn reference(&mut self, t: Ty, d: i32) -> X {
        let want = Ty::Ref(lt(t));
        let methods = self.methods(|f| f.ret == want);
        if !methods.is_empty() && self.rng.pct(35) {
            let (q, f) = self.choose_method(&methods);
            return self.call_method(q, f, d);
        }
        if let Some(q) = self.find(36, |g, q| {
            (q.ty == t && !matches!(t, Ty::Str) || q.ty == want) && g.org_ok(&g.place_org(q)) && g.early_ok(q)
        }) {
            return self.borrow(&q, false);
        }
        if self.hoist && self.allow.is_none() && self.below == usize::MAX {
            if let Some(f) = self.find_call(|f| f.ret == want) {
                if self.rng.pct(50) {
                    return self.call_fn(f, d);
                }
            }
        }
        if self.hoist && self.allow.is_none() {
            let i = self.hoisted(t, false);
            return self.borrow(&Pl { l: i as u16, n: 0, path: [0; 2], deref: false, ty: t }, false);
        }
        if self.allow.is_some() || self.below != usize::MAX {
            return val(self.never());
        }
        let x = self.temporary(t);
        self.hit(K::Ref);
        let mut org = x.org;
        org.push(TEMP);
        X { e: E::U("&", x.e.bx()), iv: Iv(0, 0), org, excl: false }
    }
    /// A new value rather than a place, so that borrowing it borrows nothing else.
    fn temporary(&mut self, t: Ty) -> X {
        match t {
            t if self.w.open(t) => {
                let x = self.gen(t, 0, false);
                val(E::Blk(blk1(x.e)))
            }
            Ty::Adt(a) if !self.w.adt(a).g.no_ctor => self.call_fn(self.w.adt(a).ctor, 0),
            Ty::P(p) if p.is_int() => self.int_lit(p, true, 1000),
            _ => {
                let n = self.locals.len();
                let old = std::mem::take(&mut self.locals);
                let x = self.gen(t, 0, false);
                self.locals = old;
                debug_assert_eq!(n, self.locals.len());
                x
            }
        }
    }
    fn never(&mut self) -> E {
        let p = self.path(Item::Support("stop"));
        self.callee(p);
        E::Call(p, vec![])
    }
    /// Borrows a place, or passes on the reference that is already there.
    fn borrow(&mut self, q: &Pl, m: bool) -> X {
        let org = self.place_org(q);
        let is_ref = q.ty.is_ref();
        let whole = q.n == 0 && q.deref;
        let e = if m {
            self.write(q.l as usize);
            self.place(q, false)
        } else {
            self.place(q, false)
        };
        // `x` for `&*x`.
        let e = if is_ref || whole && !(m == false && matches!(self.locals[q.l as usize].ty, Ty::Mut(_))) {
            e
        } else if whole {
            self.hit(K::Ref);
            self.hit(K::Deref);
            E::U("&", E::U("*", e.bx()).bx())
        } else {
            self.hit(K::Ref);
            E::U(if m { "&mut " } else { "&" }, e.bx())
        };
        X { e, iv: Iv(0, 0), org, excl: m || self.locals[q.l as usize].excl }
    }
    /// Declares a local before the current statement and returns its index.
    fn hoisted(&mut self, t: Ty, m: bool) -> usize {
        self.hoist = false;
        // This runs before what has been generated of the current statement, so it must not end any borrow.
        let mut held = vec![];
        for j in 0..self.locals.len() {
            self.locals[j].ro += 1;
            if self.locals[j].excl && !self.locals[j].dead {
                held.extend(self.locals[j].org.iter().map(|&o| o as usize));
            }
        }
        for &o in &held {
            self.locals[o].fz += 1;
        }
        let n = self.locals.len();
        let x = self.gen(t, 0, false);
        for &o in &held {
            self.locals[o].fz -= 1;
        }
        for l in &mut self.locals[..n] {
            l.ro -= 1;
        }
        self.hoist = true;
        // Nor may it shadow a name that the statement has already used.
        let pat = std::mem::replace(&mut self.pat_from, 0);
        let name = self.fresh_name();
        self.pat_from = pat;
        let mu = m || self.rng.pct(20);
        self.pre.push(St::Let(if mu { leak(format!("mut {name}")) } else { name }, None, Some(x.e)));
        let i = self.push(name, t, mu);
        self.locals[i].org = x.org;
        i
    }
    fn mutref(&mut self, t: Ty, d: i32) -> X {
        let want = Ty::Mut(lt(t));
        if let Some(q) = self.find(36, |g, q| {
            q.ty == t && g.mutable(q) && g.org_ok(&g.place_org(q)) && g.early_ok(q)
        }) {
            return self.borrow(&q, true);
        }
        if self.allow.is_some() || self.below != usize::MAX {
            return val(self.never());
        }
        let methods = self.methods(|f| f.ret == want);
        if !methods.is_empty() {
            let (q, f) = self.choose_method(&methods);
            return self.call_method(q, f, d);
        }
        if self.hoist {
            let i = self.hoisted(t, true);
            return self.borrow(&Pl { l: i as u16, n: 0, path: [0; 2], deref: false, ty: t }, true);
        }
        let x = self.temporary(t);
        self.hit(K::Ref);
        X { e: E::U("&mut ", x.e.bx()), iv: Iv(0, 0), org: vec![TEMP], excl: true }
    }
    fn slice(&mut self, e: Ty, d: i32) -> X {
        let want = Ty::Slice(lt(e));
        let q = self.find(36, |g, q| {
            (q.ty == want && g.org_ok(&g.place_org_copy(q)) || matches!(q.ty, Ty::Arr(x, _) if *x == e) && g.org_ok(&g.place_org(q)))
                && g.early_ok(q)
        });
        if let Some(q) = q {
            if self.rng.pct(75) || !matches!(e, Ty::P(p) if TABLES.iter().any(|t| t.0 == p)) {
                if q.ty == want {
                    let x = self.copy_of(&q);
                    if self.rng.pct(15) {
                        // A full range keeps the length; a sub-slice might become empty.
                        self.hit(K::Ref);
                        self.hit(K::Index);
                        self.hit(K::Other);
                        return X { e: E::U("&", E::R(x.e.bx(), None, None, false).bx()), ..x };
                    }
                    return x;
                }
                let Ty::Arr(_, n) = q.ty else { unreachable!() };
                let org = self.place_org(&q);
                let b = self.place(&q, false);
                self.hit(K::Ref);
                let r = self.rng.below(4);
                let e = if r == 0 || n < 3 {
                    if q.deref && q.n == 0 {
                        // Already a reference to the array.
                        return X { e: b, iv: Iv(0, 0), org, excl: self.locals[q.l as usize].excl };
                    }
                    b
                } else {
                    self.hit(K::Index);
                    self.hit(K::Other);
                    let k = self.rng.range(1, n as i64 - 1);
                    let l = self.lit(k.to_string()).bx();
                    match r {
                        1 => E::R(b.bx(), Some(l), None, false),
                        2 => E::R(b.bx(), None, Some(l), self.rng.pct(20)),
                        _ => E::R(b.bx(), None, None, false),
                    }
                };
                return X { e: E::U("&", e.bx()), iv: Iv(0, 0), org, excl: self.locals[q.l as usize].excl };
            }
        }
        let ms = self.methods(|f| f.ret == want);
        if !ms.is_empty() && self.rng.pct(60) {
            let (q, f) = self.choose_method(&ms);
            return self.call_method(q, f, d);
        }
        let Ty::P(p) = e else { return val(self.never()) };
        if p == P::U8 && self.rng.pct(50) {
            let n = self.rng.range(1, 3) as usize;
            let s = names::sentence(&mut self.rng, n);
            return val(self.lit(format!("b\"{s}\"")));
        }
        let md = &self.w.mods[self.m as usize];
        let v: Vec<ConstId> = md.consts.iter().copied().filter(|&c| self.w.konst(c).is_static && matches!(self.w.konst(c).ty, Ty::Arr(x, n) if *x == e && n <= 64)).collect();
        if let Some(&c) = v.first() {
            let s = self.path(Item::Const(c));
            let b = self.apath(s);
            self.hit(K::Ref);
            return val(E::U("&", b.bx()));
        }
        if let Some(&(_, s)) = TABLES.iter().find(|x| x.0 == p) {
            let s = self.path(Item::Support(s));
            let b = self.apath(s);
            let k = self.rng.pick(&[2, 4, 8, 16]);
            let l = self.lit(k.to_string());
            self.hit(K::Ref);
            self.hit(K::Index);
            self.hit(K::Other);
            return val(E::U("&", E::R(b.bx(), None, Some(l.bx()), false).bx()));
        }
        if self.allow.is_some() || self.below != usize::MAX {
            return val(self.never());
        }
        let x = self.gen(e, 0, false);
        self.hit(K::Ref);
        self.hit(K::Other);
        X { e: E::U("&", E::Arr(vec![x.e]).bx()), iv: Iv(0, 0), org: vec![TEMP], excl: false }
    }
}

include!("stmts.rs");
include!("extras.rs");
include!("extras_macros.rs");
