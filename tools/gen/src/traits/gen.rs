//! Generation of types, traits, impls and bodies.
use super::model::*;
use super::render::Printer;
use super::vocab::{self, gens, Vocab};
use super::{Cfg, MAX_INSTANCES};
use crate::names;
use crate::rng::Rng;
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
struct Local {
    r: R,
    ty: Ty,
    depth: usize,
    mutable: bool,
    moved: bool,
}
#[derive(Clone)]
struct Place {
    r: R,
    ty: Ty,
    pk: Pk,
    root: usize,
}
impl Place {
    fn value(&self) -> R {
        if self.pk == Pk::Value { self.r.clone() } else { rp!["*", &self.r] }
    }
}

/// Dynamic cost allowed per fn; bounds the run time of the program.
const MAX_COST: u64 = 1500;

/// What a failed attempt at an expression has to undo.
struct Snap {
    frozen: usize,
    locked: usize,
    marks: usize,
    cost: u64,
    moved: Vec<bool>,
}

struct Gen {
    w: World,
    v: Vocab,
    rng: Rng,
    names: HashSet<String>,
    /// Receivers of the methods of each name, to tell which can share names.
    inherent: HashMap<String, Option<Recv>>,
    trait_methods: HashMap<String, Recv>,
    /// Methods of the vocabulary, of its traits and its types.
    vocab_names: HashSet<String>,
    /// Types used as arguments of `T` and `U`.
    pool: [Vec<Ty>; 2],
    next_level: u32,
    extra_impls: usize,
    decoys: bool,
    pads: Vec<usize>,
    // The module.
    module: usize,
    lines: usize,
    fns: Vec<usize>,
    adts: Vec<usize>,
    traits: Vec<usize>,
    /// The type that generic items are mostly used with where there is no parameter.
    usual: Option<Ty>,
    vis_fns: Vec<usize>,
    vis_adts: Vec<usize>,
    vis_traits: Vec<usize>,
    my_impls: Vec<usize>,
    // The fn.
    env: Vec<Pred>,
    /// Only code below this level may be called.
    cap: u32,
    max_cost: u64,
    level: u32,
    /// `T` and `U` will be replaced in what is written, so methods of the types standing for them could be found on
    /// references as well; paths are not open to that.
    driver: bool,
    types: Vec<Ty>,
    known: HashMap<Ty, Vec<(usize, Vec<Ty>)>>,
    ret: Ty,
    locals: Vec<Local>,
    taken: HashSet<String>,
    frozen: Vec<usize>,
    locked: Vec<usize>,
    marks: Vec<usize>,
    held: usize,
    depth: usize,
    mult: u64,
    cost: u64,
    out: R,
}

fn constant(e: &R) -> bool {
    plain(e).is_some_and(|e| e.split(|c: char| !c.is_alphanumeric()).all(|w| w.is_empty() || w.starts_with(|c: char| c.is_ascii_digit())))
}
/// Gives a bare literal a suffix, where nothing else fixes its type.
fn typed(e: R, t: &Ty) -> R {
    let Ty::Prim(p) = t else { return e };
    if plain(&e).is_some_and(|e| e.starts_with(|c: char| c.is_ascii_digit()) && e.chars().all(|c| c.is_ascii_hexdigit() || c == 'x')) {
        rp![e, *p]
    } else {
        e
    }
}
fn starred(e: &R) -> bool {
    matches!(e.first(), Some(P::Str(s)) if s.starts_with('*'))
}
/// In parentheses, if it has an operator outside of any brackets.
fn closed(e: R) -> R {
    let mut depth = 0;
    for p in &e {
        let P::Str(s) = p else { continue };
        for c in s.chars() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                ' ' | '!' | '*' if depth == 0 => {
                    // A struct literal is closed as it is.
                    if matches!(e.first(), Some(P::Ctor(..))) { return e; }
                    return rp!["(", e, ")"];
                }
                _ => {}
            }
        }
    }
    e
}
/// Is this a place, or a copy that might be written as `*x`?
fn needs_block(e: &R) -> bool {
    match e.as_slice() {
        [P::Call(c)] => matches!(c.f, Callee::Clone(_)),
        [P::Str(s)] if s.starts_with(|c: char| c.is_ascii_digit()) => false,
        _ => starred(e) || e.iter().all(|p| matches!(p, P::This) || matches!(p, P::Str(s) if !s.contains(['(', ' ']))),
    }
}
fn camel_free(n: &str) -> bool {
    !["Step", "Item"].contains(&n)
}

impl Gen {
    fn new(cfg: &Cfg) -> Gen {
        let mut w = World::default();
        let v = vocab::build(&mut w, cfg.level);
        let mut names: HashSet<String> = w.traits.iter().map(|t| t.name.clone()).chain(w.adts.iter().map(|a| a.name.clone())).collect();
        names.extend(["Drop", "Fn", "FnMut", "FnOnce", "vocab", "kinds", "pads", "more", "none", "mix", "hide", "grab"].map(String::from));
        let mut trait_methods = HashMap::new();
        for t in &w.traits {
            for m in &t.methods {
                trait_methods.insert(m.sig.name.clone(), m.sig.recv);
            }
        }
        trait_methods.insert("clone".into(), Recv::Ref);
        let vocab_names = trait_methods.keys().cloned().chain(w.funcs.iter().map(|f| f.sig.name.clone())).collect();
        let inherent = w.funcs.iter().map(|f| (f.sig.name.clone(), Some(f.sig.recv))).collect();
        Gen {
            w, v, rng: Rng::stream(cfg.seed, 9000), names, inherent, trait_methods, vocab_names, pool: [vec![], vec![]], next_level: vocab::LEVELS,
            extra_impls: cfg.extra_impls, decoys: cfg.decoys, pads: vec![],
            module: 2, lines: 0, fns: vec![], adts: vec![], traits: vec![], usual: None, vis_fns: vec![], vis_adts: vec![], vis_traits: vec![], my_impls: vec![],
            env: vec![], cap: u32::MAX - 1, max_cost: MAX_COST, level: 0, driver: false, types: vec![], known: HashMap::new(), ret: Ty::Unit,
            locals: vec![], taken: HashSet::new(), frozen: vec![], locked: vec![], marks: vec![], held: 0, depth: 0, mult: 1, cost: 0, out: vec![],
        }
    }
    fn two(&self) -> bool {
        self.v.level == 2
    }
    fn vocab_traits(&self) -> Vec<usize> {
        let mut v = vec![self.v.sink, self.v.make, self.v.digest, self.v.rank, self.v.dup];
        if self.two() { v.extend([self.v.tagged, self.v.conv, self.v.stream]); }
        v
    }

    // ---- names

    fn fresh(&mut self, f: impl Fn(&mut Rng) -> String) -> String {
        for n in 0.. {
            let mut s = f(&mut self.rng);
            if n > 50 { s = format!("{s}{}", self.rng.below(1000)); }
            if self.names.insert(s.clone()) { return s; }
        }
        unreachable!()
    }
    fn local_name(&mut self) -> String {
        let base = self.rng.pick(names::NOUNS);
        let mut s = base.to_string();
        let mut n = 2;
        while !self.taken.insert(s.clone()) {
            s = format!("{base}{n}");
            n += 1;
        }
        s
    }
    fn small(&mut self) -> i64 {
        self.rng.range(1, 60)
    }
    fn doc(&mut self) -> String {
        if !self.rng.pct(45) { return String::new(); }
        let mut s = String::new();
        for _ in 0..self.rng.range(1, 4) {
            let k = self.rng.range(4, 9) as usize;
            s += &format!("/// {}.\n", names::sentence(&mut self.rng, k));
        }
        s
    }

    // ---- facts about types

    fn proves(&self, t: &Ty, tr: usize) -> bool {
        self.w.prove(&self.env, t, tr, &[]).is_some()
    }
    fn makeable(&self, t: &Ty) -> bool {
        !t.mentions(SELF) && self.proves(t, self.v.make)
    }
    fn is_copy(&self, t: &Ty) -> bool {
        self.proves(t, COPY)
    }
    /// Traits of a type with callable methods, and their arguments.
    fn traits_of(&mut self, t: &Ty) -> Vec<(usize, Vec<Ty>)> {
        if let Some(v) = self.known.get(t) { return v.clone(); }
        let mut v: Vec<(usize, Vec<Ty>)> = vec![];
        let mut add = |tr: usize, args: Vec<Ty>| if tr > COPY && !v.contains(&(tr, args.clone())) { v.push((tr, args)) };
        for p in &self.env {
            if p.ty == *t { add(p.tr, p.args.clone()); }
        }
        if let Ty::Proj(_, r, a) = t {
            for b in &self.w.traits[*r].assoc[*a].1 {
                for c in self.w.closure(*b) { add(c, vec![]); }
            }
        }
        for &tr in &self.vis_traits {
            if tr <= COPY { continue; }
            for i in self.w.candidates(tr, t).collect::<Vec<_>>() {
                if let Some(s) = self.w.applies(i, &self.env, t, None) {
                    let args: Vec<Ty> = self.w.impls[i].args.iter().map(|a| a.subst(&s)).collect();
                    if self.w.prove(&self.env, t, tr, &args).is_some() { add(tr, args); }
                }
            }
        }
        self.known.insert(t.clone(), v.clone());
        v
    }
    fn method_types(&self, tr: usize, args: &[Ty], me: &Ty, m: usize) -> (Vec<Ty>, Ty) {
        let sig = &self.w.traits[tr].methods[m].sig;
        let mut s = NONE;
        s[SELF as usize] = Some(me.clone());
        s[X as usize] = args.first().cloned();
        (sig.params.iter().map(|p| self.w.norm(&self.env, &p.1.subst(&s))).collect(), self.w.norm(&self.env, &sig.ret.subst(&s)))
    }

    // ---- statements' plumbing

    fn line(&mut self, r: R) {
        let ind = "    ".repeat(self.depth);
        self.out.extend(rp![ind, r, "\n"].into_iter().fold(vec![], |mut v, p| { Piece::add(p, &mut v); v }));
    }
    fn declare(&mut self, name: &str, ty: Ty, mutable: bool) {
        self.locals.push(Local { r: rp![name], ty, depth: self.depth, mutable, moved: false });
    }
    fn nested<Q>(&mut self, mult: u64, f: impl FnOnce(&mut Gen) -> Q) -> Q {
        let (l, h, m, fr) = (self.locals.len(), self.held, self.mult, self.frozen.len());
        self.held = fr;
        self.depth += 1;
        self.mult *= mult;
        let r = f(self);
        self.mult = m;
        self.depth -= 1;
        self.held = h;
        self.frozen.truncate(fr);
        self.locals.truncate(l);
        r
    }
    fn snap(&self) -> Snap {
        Snap { frozen: self.frozen.len(), locked: self.locked.len(), marks: self.marks.len(), cost: self.cost, moved: self.locals.iter().map(|l| l.moved).collect() }
    }
    fn undo(&mut self, s: Snap) {
        self.frozen.truncate(s.frozen);
        self.locked.truncate(s.locked);
        for f in self.marks.drain(s.marks..) { self.w.funcs[f].called = false; }
        self.cost = s.cost;
        for (l, m) in self.locals.iter_mut().zip(s.moved) { l.moved = m; }
    }
    /// Runs `f`; if it fails, as if it had not run.
    fn attempt<Q>(&mut self, f: impl FnOnce(&mut Gen) -> Option<Q>) -> Option<Q> {
        let s = self.snap();
        let r = f(self);
        if r.is_none() { self.undo(s); }
        r
    }

    // ---- places

    fn places(&self, mutable: bool) -> Vec<Place> {
        let mut r = vec![];
        for (i, l) in self.locals.iter().enumerate() {
            if l.moved || self.locked.contains(&i) || (mutable && self.frozen.contains(&i)) { continue; }
            let (inner, pk) = match &l.ty {
                Ty::Ref(t, false) if !mutable => (&**t, Pk::Ref),
                Ty::Mut(t) => (&**t, Pk::Mut),
                Ty::Ref(_, false) => continue,
                _ if mutable && !l.mutable => continue,
                t => (t, Pk::Value),
            };
            self.fields(&l.r, inner, i, 2, &mut r);
            r.push(Place { r: l.r.clone(), ty: inner.clone(), pk, root: i });
        }
        r
    }
    fn fields(&self, base: &R, t: &Ty, root: usize, depth: usize, r: &mut Vec<Place>) {
        let Ty::Adt(a, args) = t else { return };
        let d = &self.w.adts[*a];
        if depth == 0 || d.kind != Kind::Struct { return; }
        let mut s = NONE;
        for (i, t) in args.iter().enumerate() { s[i] = Some(t.clone()); }
        for (n, t) in &d.variants[0].fields {
            let p = rp![base, ".", n];
            let t = t.subst(&s);
            if let Ty::Arr(t, n) = &t {
                r.extend((0..*n).map(|i| Place { r: rp![&p, format!("[{i}]")], ty: (**t).clone(), pk: Pk::Value, root }));
                continue;
            }
            self.fields(&p, &t, root, depth - 1, r);
            r.push(Place { r: p, ty: t, pk: Pk::Value, root });
        }
    }
    fn place(&mut self, want: &Ty, mutable: bool) -> Option<Place> {
        let mut v: Vec<Place> = self.places(mutable).into_iter().filter(|p| p.ty == *want).collect();
        if v.is_empty() { return None; }
        // Recent locals are more likely.
        let i = v.len() - 1 - self.rng.zipf(v.len());
        Some(v.swap_remove(i))
    }

    // ---- expressions

    fn style(&mut self, me: &Ty, recv: bool) -> Style {
        // `x.m()` with `x: &'static u32` would find the method of `u32`.
        if (self.driver && !me.is_adt()) || matches!(me, Ty::Ref(..)) {
            return if recv && self.rng.pct(50) { Style::Trait } else { Style::Qual };
        }
        match (recv, self.rng.below(100)) {
            (true, 0..=84) => Style::Dot,
            (true, 85..=89) => Style::Path,
            (true, 90..=95) => Style::Trait,
            (false, 0..=84) => Style::Path,
            _ => Style::Qual,
        }
    }

    fn val(&mut self, t: &Ty, d: usize) -> Option<R> {
        match t {
            Ty::Prim("u64") => Some(self.u64e(d)),
            Ty::Prim("bool") => Some(self.boole(d)),
            Ty::Prim(p) => {
                let n = self.rng.below(4);
                if n < 2 {
                    if let Some(p) = self.place(t, false) { return Some(p.value()); }
                }
                if n == 2 && d > 0 {
                    if let Some(r) = self.call_for(t, d) { return Some(r); }
                }
                let c = self.rng.range(2, 60);
                let e = |g: &mut Gen| typed(g.u64e(d.saturating_sub(1)), &U64);
                Some(match *p {
                    "char" => { let e = e(self); rp!["(b'a' + (", e, " % 26) as u8) as char"] }
                    "usize" if d > 0 => { let e = e(self); rp!["(", e, format!(" % {}) as usize", c % 8 + 1)] }
                    "usize" => rp![(c % 8).to_string()],
                    _ if d > 0 => { let e = e(self); rp!["(", e, format!(" % {c}) as {p}")] }
                    _ => rp![c.to_string()],
                })
            }
            Ty::Ref(x, false) => {
                if d > 0 && self.rng.pct(8) {
                    if let Some(r) = self.call_for(t, d) { return Some(r); }
                }
                match self.place(x, false) {
                    Some(p) => {
                        self.frozen.push(p.root);
                        Some(match p.pk {
                            Pk::Value => rp!["&", p.r],
                            Pk::Ref => p.r,
                            Pk::Mut => rp!["&*", p.r],
                        })
                    }
                    None => self.owned(x, d).map(|e| rp!["&", closed(typed(e, x))]),
                }
            }
            Ty::Mut(x) => match self.place(x, true) {
                Some(p) => {
                    self.locked.push(p.root);
                    Some(if p.pk == Pk::Mut { p.r } else { rp!["&mut ", p.r] })
                }
                None => {
                    let e = typed(self.owned(x, d)?, x);
                    // What was not declared `mut` has to be moved out first; and a copy must not end up as the
                    // original in the hand-written form.
                    Some(if needs_block(&e) { rp!["&mut { ", e, " }"] } else { rp!["&mut ", closed(e)] })
                }
            },
            Ty::Unit => Some(rp!["()"]),
            _ => self.owned(t, d),
        }
    }

    fn make(&mut self, t: &Ty, seed: R) -> R {
        let style = if self.driver && !t.is_adt() { Style::Qual } else { self.style(t, false) };
        self.cost += 8 * self.mult;
        self.trait_call(self.v.make, vec![], t, 0, None, style, None, vec![seed])
    }
    #[allow(clippy::too_many_arguments)]
    fn trait_call(&mut self, tr: usize, args: Vec<Ty>, me: &Ty, m: usize, v: Option<Ty>, style: Style, recv: Option<(R, Pk)>, a: Vec<R>) -> R {
        let infer = self.rng.pct(75);
        vec![P::Call(Box::new(Call { f: Callee::Method { tr, args, me: me.clone(), m, v }, style, infer, recv, args: a }))]
    }
    /// `x.clone()` or `x.dup()`
    fn copy_of(&mut self, p: &Place) -> R {
        self.cost += 8 * self.mult;
        let style = self.style(&p.ty, true);
        let recv = Some((p.r.clone(), p.pk));
        if self.two() {
            let style = if style == Style::Dot { style } else { Style::Trait };
            return vec![P::Call(Box::new(Call { f: Callee::Clone(p.ty.clone()), style, infer: true, recv, args: vec![] }))];
        }
        self.trait_call(self.v.dup, vec![], &p.ty, 0, None, style, recv, vec![])
    }

    /// A value of any type but the primitive ones that `val` handles.
    fn owned(&mut self, t: &Ty, d: usize) -> Option<R> {
        if t.is_prim() || matches!(t, Ty::Unit | Ty::Ref(_, false) | Ty::Mut(_)) { return self.val(t, d); }
        let copy = self.is_copy(t);
        let dup = self.proves(t, self.v.dup);
        let make = self.makeable(t);
        for _ in 0..if make { 4 } else { 12 } {
            match self.rng.below(10) {
                0..=2 => {
                    let i = (0..self.locals.len()).rev().find(|i| {
                        let l = &self.locals[*i];
                        l.ty == *t && l.depth == self.depth && !l.moved && !self.frozen.contains(i) && !self.locked.contains(i)
                    });
                    if let Some(i) = i {
                        self.locals[i].moved = !copy;
                        return Some(self.locals[i].r.clone());
                    }
                }
                3..=4 if copy || dup => {
                    if let Some(p) = self.place(t, false) {
                        return Some(if copy && self.rng.pct(75) { p.value() } else { self.copy_of(&p) });
                    }
                }
                5..=7 if d > 0 || !make => if let Some(s) = self.call_for(t, d.max(1)) { return Some(s); },
                8 if d > 0 => if let Ty::Adt(a, args) = t {
                    if self.w.adts[*a].kind != Kind::Opaque {
                        let (a, args) = (*a, args.clone());
                        if let Some(r) = self.attempt(|g| g.literal(a, &args, d)) { return Some(r); }
                    }
                },
                _ => if let (Ty::Tup(v), true) = (t, d > 0) {
                    let v = v.clone();
                    let r = self.attempt(|g| v.iter().map(|t| g.val(t, d - 1).map(|e| typed(e, t))).collect::<Option<Vec<R>>>());
                    if let Some(r) = r { return Some(rp!["(", join(r, ", "), ")"]); }
                },
            }
        }
        if !make { return None; }
        let e = self.u64e(d.saturating_sub(1));
        Some(self.make(t, e))
    }

    fn literal(&mut self, a: usize, args: &[Ty], d: usize) -> Option<R> {
        let n = self.rng.below(self.w.adts[a].variants.len());
        let v = &self.w.adts[a].variants[n];
        let shape = v.shape;
        let name = (self.w.adts[a].kind == Kind::Enum).then(|| v.name.clone());
        let mut s = NONE;
        for (i, t) in args.iter().enumerate() { s[i] = Some(t.clone()); }
        let fs: Vec<(String, Ty, bool)> = v.fields.iter().map(|(n, t)| (n.clone(), t.subst(&s), !t.is_prim())).collect();
        let fixed = (0..args.len()).all(|p| v.fields.iter().any(|(_, t)| t.fixes(p as u8)));
        let mut vals = vec![];
        for (_, t, generic) in &fs {
            let e = match t {
                Ty::Arr(x, n) => rp!["[", join((0..*n).map(|_| self.val(x, 0).map(|e| typed(e, x))).collect::<Option<Vec<R>>>()?, ", "), "]"],
                t => self.val(t, d - 1)?,
            };
            vals.push(if *generic { typed(e, t) } else { e });
        }
        let infer = name.is_none() || (fixed && self.rng.pct(75));
        let mut r = vec![P::Ctor(Ty::Adt(a, args.to_vec()), name, infer)];
        match shape {
            Shape::Unit => {}
            Shape::Tuple => rp!["(", join(vals, ", "), ")"].into_iter().for_each(|p| p.add(&mut r)),
            Shape::Named => {
                let f = fs.iter().zip(vals).map(|((n, ..), v)| if plain(&v) == Some(n) { v } else { rp![n, ": ", v] }).collect();
                rp![" { ", join(f, ", "), " }"].into_iter().for_each(|p| p.add(&mut r));
            }
        }
        Some(r)
    }

    fn u64e(&mut self, d: usize) -> R {
        loop {
            match self.rng.below(if d == 0 { 8 } else { 24 }) {
                0 => return if self.rng.pct(50) { rp![self.small().to_string()] } else { rp![format!("{:#x}", self.rng.below(1 << 32))] },
                1..=5 => if let Some(p) = self.place(&U64, false) { return p.value(); },
                6 => {
                    let t = self.rng.pick(&["u32", "usize", "bool"]);
                    if let Some(p) = self.place(&Ty::Prim(t), false) { return rp!["(", p.value(), " as u64)"]; }
                }
                7 if d == 0 => return rp![self.small().to_string()],
                7..=8 => return rp!["(", self.binary(d - 1), ")"],
                9 => {
                    let (a, b) = (self.u64e(d - 1), self.u64e(d - 1));
                    return rp!["mix(", a, ", ", b, ")"];
                }
                10 => {
                    let a = typed(self.u64e(d - 1), &U64);
                    let a = if starred(&a) { rp!["(", a, ")"] } else { a };
                    let m = self.rng.pick(&["wrapping_add", "wrapping_mul", "wrapping_sub"]);
                    return rp![a, ".", m, "(", self.u64e(d - 1), ")"];
                }
                _ => if let Some(s) = self.call_for(&U64, d) { return s; },
            }
        }
    }
    /// A binary operation without parentheses.
    fn binary(&mut self, d: usize) -> R {
        let a = typed(self.u64e(d), &U64);
        match self.rng.below(6) {
            0 => rp![a, format!(" >> {}", self.rng.range(1, 40))],
            1 => rp![a, format!(" % {}", self.rng.range(2, 1000))],
            2 => rp![a, format!(" & {:#x}", self.rng.range(1, 0xffff))],
            3 => rp![a, " | ", self.u64e(d)],
            _ => rp![a, " ^ ", self.u64e(d)],
        }
    }
    fn boole(&mut self, d: usize) -> R {
        match self.rng.below(8) {
            0..=1 => if let Some(p) = self.place(&BOOL, false) { return if self.rng.pct(30) { rp!["!", p.value()] } else { p.value() }; },
            2..=4 if d > 0 => if let Some(s) = self.call_for(&BOOL, d) { return s; },
            5 if d > 0 => {
                let a = self.boole(d - 1);
                // The right operand may not be evaluated, so it must not move anything.
                let b = self.nested(1, |m| m.boole(d - 1));
                return rp!["(", a, " ", self.rng.pick(&["&&", "||"]), " ", b, ")"];
            }
            _ => {}
        }
        let a = typed(self.u64e(d.saturating_sub(1)), &U64);
        let a = if constant(&a) { rp!["hide(", a, ")"] } else { a };
        match self.rng.below(3) {
            0 => rp![a, format!(" % {} == {}", self.rng.range(2, 6), self.rng.range(0, 1))],
            _ => rp![a, " ", self.rng.pick(&["<", ">", "!=", "<=", ">="]), " ", self.u64e(0)],
        }
    }

    // ---- calls

    fn fits(&self, level: u32, cost: u64) -> bool {
        level < self.cap && self.cost + cost * self.mult <= self.max_cost
    }

    /// Calls something with this result: a method of a trait on a value at hand, a static method, or a fn or inherent
    /// method, preferably one that nothing calls yet.
    fn call_for(&mut self, ret: &Ty, d: usize) -> Option<R> {
        for _ in 0..3 {
            let r = match self.rng.below(100) {
                0..=54 => self.by_trait(ret, d),
                55..=64 => self.by_static(ret, d),
                _ => self.by_fn(ret, d),
            };
            if r.is_some() { return r; }
        }
        None
    }
    fn by_trait(&mut self, ret: &Ty, d: usize) -> Option<R> {
        let places = self.places(false);
        let writable = self.places(true);
        if places.is_empty() { return None; }
        let mut found: Vec<(Place, usize, Vec<Ty>, usize)> = vec![];
        // Where there are bounds, they are there to be used.
        let bounded: Vec<usize> = (0..places.len()).filter(|&i| matches!(places[i].ty, Ty::Param(_) | Ty::Proj(..))).collect();
        for _ in 0..5 {
            let p = if !bounded.is_empty() && self.rng.pct(60) { places[self.rng.pick(&bounded)].clone() } else { places[places.len() - 1 - self.rng.zipf(places.len())].clone() };
            if p.ty.is_prim() && !(self.two() && self.rng.pct(7)) { continue; }
            for (tr, args) in self.traits_of(&p.ty) {
                if tr == self.v.conv && self.rng.pct(60) { continue; }
                for m in 0..self.w.traits[tr].methods.len() {
                    let s = &self.w.traits[tr].methods[m].sig;
                    if s.recv == Recv::None || !self.fits(s.level, s.cost) { continue; }
                    // Most calls of the vocabulary are of its main methods.
                    if self.method_types(tr, &args, &p.ty, m).1 != *ret { continue; }
                    match self.w.traits[tr].methods[m].sig.recv {
                        Recv::Mut => if let Some(q) = writable.iter().find(|q| q.r.len() == p.r.len() && format!("{:?}", q.r) == format!("{:?}", p.r)) { found.push((q.clone(), tr, args.clone(), m)) },
                        Recv::Val if !self.owns(&p.ty) => {}
                        _ => found.push((p.clone(), tr, args.clone(), m)),
                    }
                }
            }
        }
        if found.is_empty() { return None; }
        // Local traits before the vocabulary, or the latter would take nearly all calls.
        let local: Vec<usize> = (0..found.len()).filter(|&i| self.w.traits[found[i].1].module != 1).collect();
        let i = if !local.is_empty() && self.rng.pct(70) { self.rng.pick(&local) } else { self.rng.below(found.len()) };
        let (p, tr, args, m) = found.swap_remove(i);
        self.attempt(|g| g.method_call(Some(p.clone()), &p.ty, tr, args, m, d - 1))
    }
    fn owns(&self, t: &Ty) -> bool {
        self.makeable(t) || self.is_copy(t)
    }
    fn by_static(&mut self, ret: &Ty, d: usize) -> Option<R> {
        let mut ts: Vec<Ty> = self.env.iter().map(|p| p.ty.clone()).filter(|t| matches!(t, Ty::Param(_))).collect();
        ts.extend(self.types.iter().cloned());
        if ts.is_empty() { return None; }
        for _ in 0..3 {
            let t = ts[self.rng.below(ts.len())].clone();
            let mut found = vec![];
            for (tr, args) in self.traits_of(&t) {
                for (m, _) in self.w.traits[tr].methods.iter().enumerate().filter(|(_, m)| m.sig.recv == Recv::None && self.fits(m.sig.level, m.sig.cost)) {
                    // Values of an unsized `Self` cannot be passed around.
                    if tr != self.v.make && self.method_types(tr, &args, &t, m).1 == *ret && !ret.mentions(SELF) { found.push((tr, args.clone(), m)); }
                }
                for (c, k) in self.w.traits[tr].consts.iter().enumerate() {
                    if k.1 == *ret && self.rng.pct(40) { return Some(vec![P::Const(t.clone(), tr, c)]); }
                }
            }
            if !found.is_empty() {
                let (tr, args, m) = found.swap_remove(self.rng.below(found.len()));
                return self.attempt(|g| g.method_call(None, &t, tr, args, m, d - 1));
            }
        }
        None
    }
    fn by_fn(&mut self, ret: &Ty, d: usize) -> Option<R> {
        let mut all = vec![];
        for &i in &self.vis_fns {
            let f = &self.w.funcs[i].sig;
            let mut s = NONE;
            let whole = matches!(ret, Ty::Ref(_, true)) && matches!(f.ret, Ty::Ref(..));
            if self.fits(f.level, f.cost) && !whole && matches(&f.ret, ret, &mut s) { all.push((i, s)); }
        }
        let new: Vec<(usize, Subst)> = all.iter().filter(|(i, _)| !self.w.funcs[*i].called).cloned().collect();
        let from = if !new.is_empty() && self.rng.pct(75) { new } else { all };
        if from.is_empty() { return None; }
        let (f, s) = from[self.rng.below(from.len())].clone();
        // `Self` of a trait may be unsized, so it is no type argument.
        if s.iter().flatten().any(|t| t.any(&mut |t| matches!(t, Ty::Param(SELF) | Ty::Ref(_, false) | Ty::Mut(_)))) { return None; }
        self.attempt(|g| {
            let s = g.instantiate(f, s)?;
            g.fn_call(f, s, d - 1)
        })
    }

    fn scope_param(&self, p: u8) -> bool {
        self.env.iter().any(|q| q.ty == Ty::Param(p))
    }
    /// Types a parameter with these bounds could stand for here.
    fn choices(&mut self, p: u8, preds: &[Pred]) -> Vec<Ty> {
        let mut v: Vec<Ty> = [T, U, S, V].into_iter().filter(|&q| self.scope_param(q)).map(Ty::Param).collect();
        v.extend(self.types.iter().cloned());
        let pool = [self.rng.pick(&[0, 1, 2, 3]), self.rng.below(self.pool[0].len().max(1))];
        v.extend(self.pool[0].get(pool[1]).cloned());
        for tr in preds.iter().filter(|q| q.ty == Ty::Param(p)).map(|q| q.tr) {
            if tr == self.v.sink { v.push(Ty::Adt(if self.rng.pct(92) { self.v.fold } else { self.v.tally }, vec![])); }
            if self.w.traits[tr].module == 1 && tr != self.v.stream { continue; }
            for i in 0..self.w.impls.len() {
                if self.w.impls[i].tr != tr { continue; }
                // Parameters of the impl become those in scope, or some type of the pool.
                let mut s = NONE;
                for &q in &self.w.impls[i].gens.params {
                    let bounds: Vec<Pred> = self.w.impls[i].gens.preds.iter().filter(|b| b.ty == Ty::Param(q)).cloned().collect();
                    let mut cands = if self.scope_param(q) { vec![Ty::Param(q)] } else { vec![] };
                    cands.extend(self.types.iter().filter(|t| t.depth() <= 1).cloned());
                    cands.extend(pool.iter().map(|&i| self.pool[0][i].clone()));
                    if self.v.level == 2 { cands.push(Ty::Adt(self.v.count, vec![])); }
                    s[q as usize] = cands.into_iter().find(|c| bounds.iter().all(|b| self.w.holds(&self.env, b, &sub(&[(q, c.clone())]))));
                }
                if self.w.impls[i].gens.params.iter().all(|q| s[*q as usize].is_some()) { v.push(self.w.impls[i].me.subst(&s)); }
            }
        }
        v.retain(|t| t.depth() <= 3 && !t.mentions(SELF));
        v
    }
    fn instantiate(&mut self, f: usize, s: Subst) -> Option<Subst> {
        let g = self.w.funcs[f].sig.gens.clone();
        let inh = self.w.funcs[f].adt.map_or(Gens::default(), |a| self.w.adts[a].inh.clone());
        let mut params = [inh.params, g.params].concat();
        let preds = [inh.preds, g.preds].concat();
        params.sort_by_key(|p| *p == S);
        'again: for _ in 0..6 {
            let mut s = s.clone();
            for i in 0..params.len() {
                let p = params[i];
                let done = |b: &Pred, s: &Subst| params.iter().all(|q| s[*q as usize].is_some() || !(b.ty.mentions(*q) || b.args.iter().any(|a| a.mentions(*q))));
                if s[p as usize].is_none() {
                    let mut c = self.choices(p, &preds);
                    c.retain(|t| {
                        let mut s = s.clone();
                        s[p as usize] = Some(t.clone());
                        preds.iter().filter(|b| b.ty.mentions(p) && done(b, &s)).all(|b| self.w.holds(&self.env, b, &s))
                    });
                    if self.driver && self.rng.pct(85) && c.iter().any(|t| t.mentions(T)) { c.retain(|t| t.mentions(T)); }
                    if c.is_empty() { continue 'again; }
                    // Mostly the parameter of the caller, or the module's usual type: code uses few instances of its own.
                    let usual = [Some(Ty::Param(p)), Some(Ty::Param(T)), self.usual.clone()].into_iter().flatten().find(|t| c.contains(t));
                    if let (Some(t), true) = (usual, p != S && self.rng.pct(85)) { c = vec![t]; }
                    s[p as usize] = Some(c[self.rng.below(c.len())].clone());
                }
            }
            if preds.iter().all(|b| self.w.holds(&self.env, b, &s)) { return Some(s); }
        }
        None
    }

    /// Text of a receiver; the frozen and locked lists then have its root.
    fn receiver(&mut self, k: Recv, place: Option<Place>, t: &Ty, d: usize) -> Option<(R, Pk)> {
        if k == Recv::Val {
            let e = closed(typed(self.owned(t, d)?, t));
            let e = match e.first() {
                Some(P::Str(s)) if s.starts_with('*') || s.starts_with('(') => rp!["(", e, ")"],
                Some(P::Call(c)) if matches!(c.f, Callee::Clone(_)) => rp!["(", e, ")"],
                _ => e,
            };
            return Some((e, Pk::Value));
        }
        match place.or_else(|| self.place(t, k == Recv::Mut)) {
            Some(p) => {
                if k == Recv::Mut { self.locked.push(p.root) } else { self.frozen.push(p.root) }
                Some((p.r, p.pk))
            }
            None => {
                let e = if t.is_prim() { return None } else { self.owned(t, d)? };
                Some((if needs_block(&e) { rp!["({ ", e, " })"] } else { e }, Pk::Value))
            }
        }
    }
    fn release(&mut self, fr: usize, lk: usize, ret: &Ty) {
        // A reference in the result may borrow from any argument.
        if !matches!(ret, Ty::Ref(_, false)) { self.frozen.truncate(fr); }
        self.locked.truncate(lk);
    }
    fn fn_call(&mut self, f: usize, s: Subst, d: usize) -> Option<R> {
        let sig = self.w.funcs[f].sig.clone();
        self.cost += sig.cost * self.mult;
        self.level = self.level.max(sig.level);
        let (fr, lk) = (self.frozen.len(), self.locked.len());
        let recv = match (self.w.funcs[f].adt, sig.recv) {
            (None, _) | (_, Recv::None) => None,
            (Some(a), k) => {
                let me = Ty::Adt(a, (0..self.w.adts[a].arity).map(|p| s[p].clone().unwrap()).collect());
                Some(self.receiver(k, None, &me, d)?)
            }
        };
        let mut args = vec![];
        for (_, t) in &sig.params {
            let c = self.w.norm(&self.env, &t.subst(&s));
            let e = self.val(&c, d)?;
            args.push(if t.is_prim() { e } else { typed(e, &c) });
        }
        self.release(fr, lk, &sig.ret);
        if !self.w.funcs[f].called {
            self.w.funcs[f].called = true;
            self.marks.push(f);
        }
        let infer = self.rng.pct(75);
        Some(vec![P::Call(Box::new(Call { f: Callee::Func(f, s), style: Style::Path, infer, recv, args }))])
    }
    fn method_call(&mut self, place: Option<Place>, me: &Ty, tr: usize, args: Vec<Ty>, m: usize, d: usize) -> Option<R> {
        let sig = self.w.traits[tr].methods[m].sig.clone();
        self.cost += sig.cost * self.mult;
        self.level = self.level.max(sig.level);
        let ret = self.method_types(tr, &args, me, m).1;
        let (fr, lk) = (self.frozen.len(), self.locked.len());
        let recv = if sig.recv == Recv::None { None } else { Some(self.receiver(sig.recv, place, me, d)?) };
        let mut v = None;
        if !sig.gens.params.is_empty() {
            let mut c = self.choices(V, &sig.gens.preds);
            c.retain(|t| sig.gens.preds.iter().all(|b| self.w.holds(&self.env, b, &sub(&[(V, t.clone())]))));
            if c.is_empty() { return None; }
            v = Some(c[self.rng.below(c.len())].clone());
        }
        let mut a = vec![];
        // All at once: the types may mention a `V` of the scope.
        let mut all = sub(&[(SELF, me.clone())]);
        all[X as usize] = args.first().cloned();
        all[V as usize] = v.clone();
        for (_, raw) in &sig.params {
            let c = self.w.norm(&self.env, &raw.subst(&all));
            let e = self.val(&c, d)?;
            a.push(if raw.is_prim() { e } else { typed(e, &c) });
        }
        self.release(fr, lk, &ret);
        let mut style = self.style(me, recv.is_some());
        // An argument of the trait that no parameter shows is written out.
        if !args.is_empty() && !sig.params.iter().any(|(_, t)| t.fixes(X)) { style = Style::Qual; }
        Some(self.trait_call(tr, args, me, m, v, style, recv, a))
    }

    // ---- statements

    fn stmt(&mut self, budget: usize) {
        self.cost += self.mult;
        let d = 1 + self.rng.below(2);
        match self.rng.below(100) {
            0..=19 => {
                let e = if self.rng.pct(30) { self.binary(d) } else { self.u64e(d) };
                let m = self.rng.pct(50);
                self.let_(U64, e, m);
            }
            20..=26 => {
                let t = Ty::Prim(self.rng.pick(&["bool", "u32", "u32", "usize"]));
                let e = self.val(&t, d).unwrap();
                self.let_(t, e, false);
            }
            27..=42 => {
                let Some(t) = self.some_type() else { return self.stmt(budget) };
                let m = self.rng.pct(50);
                if let Some(e) = self.owned(&t, d) { self.let_(t, e, m); }
            }
            43..=45 => {
                let ps: Vec<Place> = self.places(false).into_iter().filter(|p| !p.ty.is_prim() && p.pk == Pk::Value).collect();
                if ps.is_empty() { return self.stmt(budget); }
                let p = ps[self.rng.below(ps.len())].clone();
                self.frozen.push(p.root);
                self.held = self.frozen.len();
                self.let_(rf(&p.ty), rp!["&", p.r], false);
            }
            46..=54 => {
                let ps: Vec<Place> = self.places(true).into_iter().filter(|p| p.ty.is_prim() || self.owns(&p.ty)).collect();
                if ps.is_empty() { return self.stmt(budget); }
                let t = ps[self.rng.below(ps.len())].ty.clone();
                // The value comes first, since it may move or borrow.
                let Some(e) = self.val(&t, d) else { return };
                match self.place(&t, true) {
                    Some(p) if t == U64 && self.rng.pct(50) => self.line(rp![p.value(), " ^= ", e, ";"]),
                    Some(p) => {
                        // What was moved away is whole again.
                        self.line(rp![p.value(), " = ", e, ";"])
                    }
                    None => self.line(rp!["let _ = ", typed(e, &t), ";"]),
                }
            }
            55..=66 => if let Some(e) = self.call_for(&Ty::Unit, d + 1) { self.line(rp![e, ";"]); },
            67..=76 if budget >= 3 => {
                let c = self.boole(1);
                self.line(rp!["if ", c, " {"]);
                let two = budget >= 5 && self.rng.pct(40);
                let b = if two { (budget - 3) / 2 } else { budget - 2 };
                self.block(b, 1, true);
                if two {
                    self.line(rp!["} else {"]);
                    self.block(b, 1, false);
                }
                self.line(rp!["}"]);
            }
            77..=81 if budget >= 3 && self.mult == 1 => {
                let n = self.rng.range(2, 4);
                let i = self.local_name();
                self.line(rp![format!("for {i} in 0..{n}usize {{")]);
                self.nested(n as u64, |m| {
                    m.declare(&i, USIZE, false);
                    m.depth -= 1; // `block` goes one deeper
                    m.block(budget - 2, 1, false);
                    m.depth += 1;
                });
                self.line(rp!["}"]);
            }
            82..=89 if budget >= 4 => self.matching(budget),
            90..=94 if budget >= 4 => self.sequence(),
            95..=99 if budget >= 3 && self.two() => self.late(),
            _ => self.stmt(budget),
        }
    }
    fn let_(&mut self, t: Ty, e: R, mutable: bool) {
        let n = self.local_name();
        let e = typed(e, &t);
        let note = if self.rng.pct(4) && !matches!(t, Ty::Ref(..)) { rp![": ", &t] } else { vec![] };
        self.line(rp![if mutable { "let mut " } else { "let " }, &n, note, " = ", e, ";"]);
        self.declare(&n, t, mutable);
    }
    fn some_type(&mut self) -> Option<Ty> {
        if self.types.is_empty() { None } else { Some(self.types[self.rng.zipf(self.types.len())].clone()) }
    }
    fn block(&mut self, budget: usize, mult: u64, may_return: bool) {
        self.nested(mult, |m| {
            let from = newlines(&m.out);
            m.stmts(budget.max(1));
            if may_return && m.mult == 1 && !m.driver && m.rng.pct(30) {
                if m.ret == Ty::Unit {
                    m.line(rp!["return;"]);
                } else if let Some(e) = m.result() {
                    m.line(rp!["return ", e, ";"]);
                }
            }
            if newlines(&m.out) == from { m.line(rp!["hide(1);"]); }
        });
    }
    fn stmts(&mut self, budget: usize) {
        let from = newlines(&self.out);
        for _ in 0..budget * 3 {
            let n = newlines(&self.out) - from;
            if n >= budget { break; }
            self.stmt(budget - n);
            self.frozen.truncate(self.held);
            self.locked.truncate(0);
        }
    }
    /// `match` or `if let` on a borrowed enum.
    fn matching(&mut self, budget: usize) {
        let mutable = self.rng.pct(25);
        let ps: Vec<Place> = self.places(mutable).into_iter().filter(|p| matches!(&p.ty, Ty::Adt(a, _) if self.w.adts[*a].kind == Kind::Enum)).collect();
        if ps.is_empty() { return self.stmt(budget); }
        let p = ps[self.rng.below(ps.len())].clone();
        let Ty::Adt(a, args) = p.ty.clone() else { unreachable!() };
        self.frozen.push(p.root);
        let was = std::mem::replace(&mut self.locals[p.root].moved, mutable);
        let held = std::mem::replace(&mut self.held, self.frozen.len());
        let head = match (p.pk, mutable) {
            (Pk::Value, true) => rp!["&mut ", p.r],
            (Pk::Value, false) => rp!["&", p.r],
            (Pk::Mut, false) => rp!["&*", p.r],
            _ => p.r,
        };
        let nv = self.w.adts[a].variants.len();
        if !mutable && self.rng.pct(45) {
            let n = self.local_name();
            self.line(rp![format!("let {n} = match "), head, " {"]);
            let shown = if nv > 6 { 4 } else { nv };
            for v in 0..shown {
                self.nested(1, |m| {
                    let pat = m.pattern(a, &args, v, false);
                    let e = typed(m.u64e(1), &U64);
                    m.line(rp![pat, " => ", e, ","]);
                });
            }
            if shown < nv { let c = self.small(); self.line(rp![format!("    _ => {c},")]); }
            self.line(rp!["};"]);
            self.locals[p.root].moved = was;
            self.held = held;
            return self.declare(&n, U64, false);
        }
        if self.rng.pct(50) {
            let v = self.rng.below(nv);
            self.nested(1, |m| {
                m.depth -= 1;
                let pat = m.pattern(a, &args, v, mutable);
                m.line(rp!["if let ", pat, " = ", head, " {"]);
                m.block(budget - 2, 1, true);
                m.line(rp!["}"]);
                m.depth += 1;
            });
        } else {
            self.line(rp!["match ", head, " {"]);
            let shown = nv.min(((budget - 2) / 3).max(1));
            for v in 0..shown {
                self.nested(1, |m| {
                    let pat = m.pattern(a, &args, v, mutable);
                    m.line(rp![pat, " => {"]);
                    m.block(((budget - 2) / shown).saturating_sub(1), 1, true);
                    m.line(rp!["}"]);
                });
            }
            if shown < nv { self.line(rp!["    _ => {}"]); }
            self.line(rp!["}"]);
        }
        self.locals[p.root].moved = was;
        self.held = held;
    }
    fn pattern(&mut self, a: usize, args: &[Ty], v: usize, mutable: bool) -> R {
        let var = &self.w.adts[a].variants[v];
        let path = vec![P::Ctor(Ty::Adt(a, args.to_vec()), Some(var.name.clone()), true)];
        let mut s = NONE;
        for (i, t) in args.iter().enumerate() { s[i] = Some(t.clone()); }
        let (shape, fs): (Shape, Vec<(String, Ty)>) = (var.shape, var.fields.iter().map(|f| (f.0.clone(), f.1.subst(&s))).collect());
        let mut b = vec![];
        for (n, t) in fs {
            if self.rng.pct(20) {
                b.push(if shape == Shape::Named { rp![n, ": _"] } else { rp!["_"] });
                continue;
            }
            let l = self.local_name();
            b.push(if shape == Shape::Named { rp![n, ": ", &l] } else { rp![&l] });
            self.declare(&l, if mutable { mt(&t) } else { rf(&t) }, false);
        }
        match shape {
            Shape::Unit => path,
            Shape::Tuple => rp![path, "(", join(b, ", "), ")"],
            Shape::Named => rp![path, " { ", join(b, ", "), " }"],
        }
    }
    fn seq_call(&mut self, f: usize, t: &Ty, recv: Option<R>, args: Vec<R>, late: bool) -> R {
        self.cost += 10 * self.mult;
        let style = if late { Style::Trait } else { Style::Path };
        vec![P::Call(Box::new(Call { f: Callee::Func(f, sub(&[(T, t.clone())])), style, infer: true, recv: recv.map(|r| (r, Pk::Value)), args }))]
    }
    /// Fills a `Seq`, or runs a `Stream`.
    fn sequence(&mut self) {
        if self.two() && self.mult == 1 && self.fits(16, 250) && self.rng.pct(55) {
            let c = self.choices(S, &[pred(S, self.v.stream)]);
            let c: Vec<Ty> = c.into_iter().filter(|t| self.proves(t, self.v.stream) && self.makeable(t)).collect();
            if c.is_empty() { return; }
            let t = c[self.rng.below(c.len())].clone();
            let e = self.u64e(1);
            let e = self.make(&t, e);
            self.level = self.level.max(16);
            let it = self.local_name();
            self.line(rp![format!("let mut {it} = "), e, ";"]);
            if self.rng.pct(30) {
                let place = Place { r: rp![&it], ty: t.clone(), pk: Pk::Value, root: usize::MAX };
                let e = self.method_call(Some(place), &t, self.v.stream, vec![], 1, 0).unwrap();
                let n = self.local_name();
                self.line(rp![format!("let {n} = "), e, ";"]);
                self.locked.clear();
                return self.declare(&n, U64, false);
            }
            let acc = self.local_name();
            let c = self.small();
            self.line(rp![format!("let mut {acc} = {c}u64;")]);
            self.declare(&acc, U64, true);
            let item = self.w.norm(&self.env, &Ty::Proj(Box::new(t.clone()), self.v.stream, 0));
            let style = if self.driver { Style::Qual } else { Style::Dot };
            let next = self.trait_call(self.v.stream, vec![], &t, 0, None, style, Some((rp![&it], Pk::Value)), vec![]);
            let x = self.local_name();
            self.line(rp!["while let ", P::Ctor(Ty::Adt(self.v.step, vec![item.clone()]), Some("Yield".into()), true), format!("({x}) = "), next, " {"]);
            self.nested(5, |m| {
                m.cost += 12 * m.mult;
                m.declare(&x, item.clone(), false);
                let e = m.hash(&rp![&x], Pk::Value, &item).unwrap();
                m.line(rp![format!("{acc} = mix({acc}, "), e, ");"]);
                if m.rng.pct(40) { m.stmt(1); }
            });
            self.line(rp!["}"]);
            return;
        }
        let Some(t) = self.some_type().filter(|t| self.makeable(t)) else { return };
        let late = self.two() && self.rng.pct(50);
        let e = self.seq_call(self.v.seq_new, &t, None, vec![], late);
        let n = self.local_name();
        self.line(rp![format!("let mut {n} = "), e, ";"]);
        for _ in 0..self.rng.range(1, 3) {
            let v = self.owned(&t, 1).unwrap();
            let e = self.seq_call(self.v.seq_push, &t, Some(rp![&n]), vec![typed(v, &t)], false);
            self.line(rp![e, ";"]);
        }
        self.declare(&n, Ty::Adt(self.v.seq, vec![t]), true);
    }
    /// Statements whose types only a later one fixes (level 2).
    fn late(&mut self) {
        let Some(t) = self.some_type().filter(|t| self.makeable(t)) else { return };
        if self.rng.pct(50) {
            // `let x = y.conv();` where `y` has several such impls.
            let ps: Vec<Place> = self.places(false).into_iter().filter(|p| !p.ty.is_prim() && self.w.prove(&self.env, &p.ty, self.v.conv, &[U64]).is_some()).collect();
            if ps.is_empty() || !self.fits(13, 20) { return; }
            let p = ps[self.rng.below(ps.len())].clone();
            let (style, x) = (match self.style(&p.ty, true) { Style::Dot => Style::Dot, _ => Style::Trait }, U64);
            let e = self.trait_call(self.v.conv, vec![x], &p.ty, 0, None, style, Some((p.r, p.pk)), vec![]);
            self.level = self.level.max(13);
            self.cost += 20 * self.mult;
            let (n, m) = (self.local_name(), self.local_name());
            self.line(rp![format!("let {n} = "), e, ";"]);
            let e = self.u64e(1);
            self.line(rp![format!("let {m} = mix({n}, "), e, ");"]);
            self.declare(&n, U64, false);
            return self.declare(&m, U64, false);
        }
        // `let x = Make::make(..);`
        let e = self.u64e(1);
        let e = self.trait_call(self.v.make, vec![], &t, 0, None, Style::Trait, None, vec![e]);
        self.cost += 10 * self.mult;
        let n = self.local_name();
        self.line(rp![format!("let {n} = "), e, ";"]);
        if self.rng.pct(50) {
            let m = self.local_name();
            self.line(rp![format!("let {m}: "), &t, format!(" = {n};")]);
            self.declare(&m, t, false);
        } else {
            let s = self.local_name();
            let new = self.seq_call(self.v.seq_new, &t, None, vec![], false);
            self.line(rp![format!("let mut {s} = "), new, ";"]);
            let push = self.seq_call(self.v.seq_push, &t, Some(rp![&s]), vec![rp![&n]], false);
            self.line(rp![push, ";"]);
            self.declare(&s, Ty::Adt(self.v.seq, vec![t]), true);
        }
    }

    /// A number from any value.
    fn hash(&mut self, r: &R, pk: Pk, t: &Ty) -> Option<R> {
        let v = if pk == Pk::Value { r.clone() } else { rp!["*", r] };
        match t {
            Ty::Prim("u64") => Some(v),
            Ty::Prim(_) => Some(rp![v, " as u64"]),
            _ if self.proves(t, self.v.digest) => {
                let style = self.style(t, true);
                self.cost += 16 * self.mult;
                self.level = self.level.max(6);
                Some(self.trait_call(self.v.digest, vec![], t, 1, None, style, Some((r.clone(), pk)), vec![]))
            }
            _ => None,
        }
    }

    /// The value returned from the current fn.
    fn result(&mut self) -> Option<R> {
        let t = self.ret.clone();
        self.val(&t, 2)
    }

    // ---- bodies

    /// Starts a fn. `me` is the type of the receiver.
    fn begin(&mut self, env: &[Pred], cap: u32, max_cost: u64, me: Option<(Recv, &Ty)>, params: &[(String, Ty)], ret: &Ty) {
        self.env = self.w.elaborate(env);
        (self.cap, self.max_cost, self.level, self.ret) = (cap, max_cost, 0, ret.clone());
        self.known.clear();
        self.locals.clear();
        self.taken.clear();
        self.frozen.clear();
        self.locked.clear();
        self.marks.clear();
        (self.held, self.depth, self.mult, self.cost, self.out) = (0, 0, 1, 2, vec![]);
        self.types = self.type_list();
        if let Some((k, t)) = me {
            let ty = match k { Recv::Ref => rf(t), Recv::Mut => mt(t), _ => t.clone() };
            if k != Recv::None { self.locals.push(Local { r: vec![P::This], ty, depth: 0, mutable: false, moved: false }); }
        }
        for (n, t) in params {
            self.taken.insert(n.clone());
            self.declare(n, t.clone(), false);
        }
    }
    /// Types whose values can be made here, the likeliest first.
    fn type_list(&mut self) -> Vec<Ty> {
        let mut params: Vec<Ty> = [T, U, S].into_iter().filter(|&p| self.scope_param(p)).map(Ty::Param).filter(|t| self.makeable(t)).collect();
        let mut v = params.clone();
        let mut adts = self.vis_adts.clone();
        adts.reverse();
        adts.push(self.v.seq);
        if params.is_empty() {
            // A generic type in code that is not: of some other type at hand.
            let own: Vec<usize> = adts.iter().copied().filter(|&a| self.w.adts[a].arity == 0).collect();
            params.extend(self.usual.clone());
            if !own.is_empty() && self.rng.pct(10) { params.push(Ty::Adt(self.rng.pick(&own), vec![])); }
            if self.two() && self.rng.pct(10) { params.push(Ty::Prim(self.rng.pick(&["u32", "u64", "bool", "char"]))); }
            let k = self.rng.below(self.pool[0].len().max(1));
            if let (Some(t), true) = (self.pool[0].get(k), params.is_empty() || self.rng.pct(5)) { params.push(t.clone()); }
        }
        if self.two() && self.rng.pct(25) && !params.is_empty() {
            let (a, b) = (self.rng.below(params.len()), self.rng.pick(&["u32", "u64"]));
            v.push(Ty::Tup(vec![params[a].clone(), Ty::Prim(b)]));
        }
        for a in adts {
            let args: Vec<Ty> = (0..self.w.adts[a].arity).map(|_| if params.is_empty() { Ty::Unit } else { params[self.rng.zipf(params.len())].clone() }).collect();
            v.push(Ty::Adt(a, args));
        }
        v.retain(|t| self.makeable(t));
        // Not always in the same order.
        for i in 1..v.len() { if self.rng.pct(30) { v.swap(i - 1, i); } }
        v
    }
    /// A body of about so many lines. None if the result cannot be made.
    fn body(&mut self, lines: usize) -> Option<R> {
        self.stmts(lines);
        let e = if self.ret == Ty::Unit { vec![] } else { self.result()? };
        if !e.is_empty() { self.line(e); }
        if self.out.is_empty() { self.line(rp!["hide(1);"]); }
        Some(std::mem::take(&mut self.out))
    }
    fn fn_lines(&mut self) -> usize {
        let n = self.rng.quantile(&[(0.0, 3.0), (0.25, 3.0), (0.5, 6.0), (0.75, 11.0), (0.9, 24.0), (0.95, 38.0), (0.99, 88.0), (1.0, 150.0)]);
        (n.round() as usize).saturating_sub(3)
    }
    fn method_lines(&mut self) -> usize {
        self.rng.quantile(&[(0.0, 1.0), (0.5, 1.4), (0.75, 3.5), (0.95, 9.0), (1.0, 20.0)]).round() as usize - 1
    }

    // ---- types

    fn adt(&mut self, arity: usize, kind: Kind, copy: bool) -> usize {
        let id = self.w.adts.len();
        let name = loop { let n = self.fresh(names::type_name); if camel_free(&n) { break n; } };
        let nv = if kind == Kind::Enum { self.rng.quantile(&[(0.0, 2.0), (0.4, 3.0), (0.75, 4.5), (1.0, 10.0)]) as usize } else { 1 };
        let two = self.two();
        let bounds = |tr: usize| [pred(T, tr), pred(U, tr)];
        let copy = copy || (two && self.rng.pct(35));
        let clone = copy || (two && self.rng.pct(80));
        let mut variants = vec![];
        let mut vnames = HashSet::new();
        // Variants that must mention T and U.
        let (vt, vu) = (self.rng.below(nv), self.rng.below(nv));
        for v in 0..nv {
            let must = (arity > 0 && v == vt) || (arity == 2 && v == vu);
            let shape = match kind {
                Kind::Enum => match self.rng.below(100) { 0..=50 if !must => Shape::Unit, 0..=85 => Shape::Tuple, _ => Shape::Named },
                _ => Shape::Named,
            };
            let mut tys = vec![];
            if arity > 0 && v == vt { tys.push(Ty::Param(T)); }
            if arity == 2 && v == vu { tys.push(Ty::Param(U)); }
            let extra = match (shape, kind) { (Shape::Unit, _) => 0, (_, Kind::Enum) => self.rng.below(2), _ => 1 + self.rng.zipf(6) };
            for _ in 0..extra.max((shape != Shape::Unit && tys.is_empty()) as usize) {
                let t = match self.rng.below(100) {
                    0..=29 => U64,
                    30..=41 => U32,
                    42..=49 => BOOL,
                    50..=55 => USIZE,
                    56..=67 if arity > 0 => Ty::Param(T),
                    68..=71 if arity == 2 => Ty::Param(U),
                    72..=77 if arity > 0 && kind == Kind::Struct => Ty::Arr(Box::new(Ty::Param(T)), 2),
                    78..=81 if two => Ty::Tup(vec![U32, if arity > 0 { Ty::Param(T) } else { BOOL }]),
                    _ => {
                        let v: Vec<usize> = self.vis_adts.iter().copied().filter(|&a| self.w.adts[a].arity <= arity && self.w.adts[a].kind != Kind::Opaque).collect();
                        if v.is_empty() { U64 } else {
                            let a = self.rng.pick(&v);
                            Ty::Adt(a, (0..self.w.adts[a].arity).map(|p| Ty::Param(p as u8)).collect())
                        }
                    }
                };
                let small = !matches!(t, Ty::Adt(..)) || t.depth() <= 1 && self.w.adts[if let Ty::Adt(a, _) = &t { *a } else { 0 }].variants.iter().flat_map(|v| &v.fields).all(|f| !matches!(f.1, Ty::Adt(..)));
                let ok = small && (!clone || self.w.prove(&bounds(CLONE), &t, CLONE, &[]).is_some()) && (!copy || self.w.prove(&bounds(COPY), &t, COPY, &[]).is_some());
                tys.push(if ok { t } else { U64 });
            }
            for i in (1..tys.len()).rev() {
                let j = self.rng.below(i + 1);
                tys.swap(i, j);
            }
            let mut seen = HashSet::new();
            let fields = tys.into_iter().map(|ty| {
                let name = loop {
                    let n = self.rng.pick(names::NOUNS).to_string();
                    if seen.insert(n.clone()) { break n; }
                };
                (name, ty)
            }).collect();
            let name = loop {
                let n = names::camel(self.rng.pick(names::NOUNS));
                if vnames.insert(n.clone()) { break n; }
            };
            variants.push(Variant { name, shape, fields });
        }
        let params = [T, U][..arity].to_vec();
        let mut preds = vec![];
        for &p in &params { preds.extend(self.bounds(p, true)); }
        let wher = self.rng.pct(25);
        let doc = self.doc();
        self.w.adts.push(Adt { name, module: self.module, arity, kind, variants, clone, copy, inh: Gens { params, preds, wher }, doc });
        self.w.mods[self.module].items.push(Item::Adt(id));
        self.vis_adts.push(id);
        self.adts.push(id);
        self.lines += 2 + self.w.adts[id].variants.iter().map(|v| if kind == Kind::Enum { 1 } else { v.fields.len() }).sum::<usize>();
        self.add_vocab(id, self.v.make);
        self.add_vocab(id, self.v.digest);
        id
    }
    fn me(&self, a: usize) -> Ty {
        Ty::Adt(a, (0..self.w.adts[a].arity).map(|p| Ty::Param(p as u8)).collect())
    }
    /// Common bounds of a pool type, with those that `Make` and `Digest` give if `full`.
    fn bounds(&mut self, p: u8, full: bool) -> Vec<Pred> {
        let v = &self.v;
        let (make, digest, rank, dup, tagged, conv) = (v.make, v.digest, v.rank, v.dup, v.tagged, v.conv);
        let mut r = vec![];
        if self.rng.pct(35) { r.push(pred(p, rank)); } else { r.push(pred(p, digest)); }
        if full || self.rng.pct(60) { r.push(pred(p, make)); }
        if self.rng.pct(50) { r.push(pred(p, if self.two() && p == U && self.rng.pct(60) { COPY } else { dup })); }
        if self.two() {
            if self.rng.pct(12) { r.push(pred(p, tagged)); }
            if self.rng.pct(15) { r.push(Pred { ty: Ty::Param(p), tr: conv, args: vec![U64] }); }
        }
        r
    }
    fn push_impl(&mut self, tr: usize, args: Vec<Ty>, me: Ty, g: Gens, consts: Vec<Option<R>>, bodies: Vec<(&str, R)>) -> usize {
        self.lines += 2 + bodies.iter().map(|b| newlines(&b.1) + 2).sum::<usize>();
        self.w.plain_impl(self.module, tr, args, me, g, vec![], consts, bodies)
    }
    /// Implements a trait of the vocabulary field by field.
    fn add_vocab(&mut self, a: usize, tr: usize) {
        let me = self.me(a);
        if self.w.candidates(tr, &me).any(|i| self.w.impls[i].me == me) { return; }
        if tr == self.v.dup {
            // Its fields first.
            let inner: Vec<usize> = self.w.adts[a].variants.iter().flat_map(|v| &v.fields).filter_map(|f| if let Ty::Adt(b, _) = &f.1 { Some(*b) } else { None }).collect();
            for b in inner { self.add_vocab(b, tr); }
        }
        let arity = self.w.adts[a].arity;
        let params: Vec<u8> = [T, U][..arity].to_vec();
        let is_enum = self.w.adts[a].kind == Kind::Enum;
        let vs: Vec<(String, Shape, Vec<(String, Ty)>)> = self.w.adts[a].variants.iter().map(|v| (v.name.clone(), v.shape, v.fields.clone())).collect();
        let nv = vs.len();
        let ctor = |v: &str| vec![P::Ctor(me.clone(), is_enum.then(|| v.to_string()), true)];
        let mut g = gens(&params, params.iter().map(|p| pred(*p, tr)).collect());
        g.wher = self.rng.pct(20);
        // Fields as they are written after a constructor or in a pattern.
        let fields = |shape: Shape, fs: &[(String, Ty)], v: Vec<R>| match shape {
            Shape::Unit => vec![],
            Shape::Tuple => rp!["(", join(v, ", "), ")"],
            Shape::Named => rp![" { ", join(fs.iter().zip(v).map(|(f, v)| rp![&f.0, ": ", v]).collect(), ", "), " }"],
        };
        let build = |shape: Shape, fs: &[(String, Ty)], v: Vec<R>| if is_enum { fields(shape, fs, v) } else {
            rp![" {\n", fs.iter().zip(v).fold(vec![], |r, (f, v)| rp![r, "    ", &f.0, ": ", v, ",\n"]), "}"]
        };
        let (make, digest, rank, dup) = (self.v.make, self.v.digest, self.v.rank, self.v.dup);
        if tr == make {
            let mut b = if is_enum { rp![format!("match seed % {nv} {{\n")] } else { vec![] };
            for (i, (n, shape, fs)) in vs.iter().enumerate() {
                let vals = fs.iter().map(|(_, t)| self.made(t)).collect();
                let e = rp![ctor(n), build(*shape, fs, vals)];
                b = if !is_enum { rp![b, e, "\n"] } else if i + 1 < nv { rp![b, format!("    {i} => "), e, ",\n"] } else { rp![b, "    _ => ", e, ",\n"] };
            }
            if is_enum { b = rp![b, "}\n"]; }
            self.push_impl(tr, vec![], me, g, vec![], vec![("make", b)]);
        } else if tr == digest {
            let mut b = if is_enum { rp!["match ", P::This, " {\n"] } else { vec![] };
            for (i, (n, shape, fs)) in vs.iter().enumerate() {
                let mut l = vec![];
                if is_enum || fs.is_empty() { l.push(self.absorb(rp![(i + 1).to_string()])); }
                let mut binds = vec![];
                for (j, (f, t)) in fs.iter().enumerate() {
                    if t.is_prim() && self.rng.pct(15) && !l.is_empty() { binds.push(rp!["_"]); continue; }
                    let (r, pk) = if is_enum { (rp![format!("v{j}")], Pk::Ref) } else { (rp![P::This, ".", f], Pk::Value) };
                    binds.push(rp![format!("v{j}")]);
                    self.feed(t, r, pk, &mut l);
                }
                if is_enum {
                    b = rp![b, "    ", ctor(n), fields(*shape, fs, binds)];
                    b = if l.len() == 1 { rp![b, " => ", l.pop().unwrap(), ",\n"] } else { rp![b, " => {\n", l.into_iter().fold(vec![], |r, l| rp![r, "        ", l, ";\n"]), "    }\n"] };
                } else {
                    b = l.into_iter().fold(b, |r, l| rp![r, l, ";\n"]);
                }
            }
            if is_enum { b = rp![b, "}\n"]; }
            self.push_impl(tr, vec![], me, g, vec![], vec![("feed", b)]);
        } else if tr == rank {
            let c = self.small();
            let pick = |g: &Gen, f: &dyn Fn(&str) -> (R, Pk), fs: &[(String, Ty)]| -> Option<(R, usize)> {
                fs.iter().enumerate().find_map(|(j, (n, t))| {
                    let (r, pk) = f(&if is_enum { format!("v{j}") } else { n.clone() });
                    let v = if pk == Pk::Value { r.clone() } else { rp!["*", &r] };
                    match t {
                        Ty::Prim("u32") => Some((v, j)),
                        Ty::Prim(_) => Some((rp![v, " as u32"], j)),
                        Ty::Param(_) => Some((g.w.mc(rank, "rank", t, vec![], None, Some((r, pk)), vec![]), j)),
                        _ => None,
                    }
                })
            };
            let b = if !is_enum {
                rp![pick(self, &|n| (rp![P::This, ".", n], Pk::Value), &vs[0].2).map_or(rp![c.to_string()], |e| e.0), "\n"]
            } else {
                let mut b = rp!["match ", P::This, " {\n"];
                let mut rest = false;
                for (i, (n, shape, fs)) in vs.iter().enumerate() {
                    match pick(self, &|n| (rp![n], Pk::Ref), fs) {
                        Some((e, j)) => {
                            let binds = (0..fs.len()).map(|k| if k == j { rp![format!("v{k}")] } else { rp!["_"] }).collect();
                            b = rp![b, "    ", ctor(n), fields(*shape, fs, binds), " => ", e, ",\n"];
                        }
                        None if i + 1 < nv && self.rng.pct(60) && fs.is_empty() => b = rp![b, "    ", ctor(n), format!(" => {},\n", i + 1)],
                        None => rest = true,
                    }
                }
                rp![b, if rest { format!("    _ => {c},\n") } else { String::new() }, "}\n"]
            };
            self.push_impl(tr, vec![], me, g, vec![], vec![("rank", b)]);
        } else if tr == dup {
            assert!(!self.two());
            let mut b = if is_enum { rp!["match ", P::This, " {\n"] } else { vec![] };
            for (n, shape, fs) in &vs {
                let binds: Vec<R> = (0..fs.len()).map(|j| rp![format!("v{j}")]).collect();
                let vals = fs.iter().enumerate().map(|(j, (f, t))| self.dupped(t, if is_enum { rp![format!("v{j}")] } else { rp![P::This, ".", f] }, if is_enum { Pk::Ref } else { Pk::Value })).collect();
                let e = rp![ctor(n), build(*shape, fs, vals)];
                b = if is_enum { rp![b, "    ", ctor(n), fields(*shape, fs, binds), " => ", e, ",\n"] } else { rp![b, e, "\n"] };
            }
            if is_enum { b = rp![b, "}\n"]; }
            self.push_impl(tr, vec![], me, g, vec![], vec![("dup", b)]);
        } else if tr == self.v.tagged {
            let c = self.rng.range(20, 60000);
            let e = match params.first() { Some(p) if self.rng.pct(60) => rp!["(", P::Const(Ty::Param(*p), tr, 0), format!(" << 1) ^ {c}")], _ => rp![c.to_string()] };
            let w = self.rng.pct(30).then(|| rp![self.small().to_string()]);
            self.lines += 1 + w.is_some() as usize;
            self.push_impl(tr, vec![], me, g, vec![Some(e), w], vec![]);
        } else {
            assert!(tr == self.v.conv);
            // From the first field that can be converted.
            let g = gens(&params, params.iter().map(|p| pred(*p, digest)).collect());
            for x in [U64, U32] {
                let first = vs[0].2.iter().find(|f| !is_enum && f.1.is_prim());
                let Ty::Prim(xn) = x else { unreachable!() };
                let b = match first {
                    Some((f, t)) if *t == x => rp![P::This, ".", f, "\n"],
                    Some((f, _)) => rp![P::This, ".", f, format!(" as {xn}\n")],
                    None => rp![self.w.mc(digest, "digest", &me, vec![], None, Some((vec![P::This], Pk::Ref)), vec![]), if x == U64 { "\n" } else { " as u32\n" }],
                };
                self.push_impl(tr, vec![x], me.clone(), g.clone(), vec![], vec![("conv", b)]);
            }
        }
    }
    fn made(&mut self, t: &Ty) -> R {
        let c = self.small();
        match t {
            Ty::Prim("u64") => rp![format!("seed ^ {c}")],
            Ty::Prim("bool") => rp![format!("seed % {} == 0", c % 5 + 2)],
            Ty::Prim(p) => rp![format!("(seed % {}) as {p}", c + 1)],
            Ty::Arr(t, n) => rp!["[", join((0..*n).map(|_| self.made(t)).collect(), ", "), "]"],
            t => self.w.mc(self.v.make, "make", t, vec![], None, None, vec![rp![format!("seed {} {}", self.rng.pick(&["^", ">>"]), c % 9 + 1)]]),
        }
    }
    fn absorb(&self, e: R) -> R {
        self.w.mc(self.v.sink, "absorb", &Ty::Param(V), vec![], None, Some((rp!["out"], Pk::Mut)), vec![e])
    }
    fn feed(&self, t: &Ty, r: R, pk: Pk, l: &mut Vec<R>) {
        let v = if pk == Pk::Value { r.clone() } else { rp!["*", &r] };
        match t {
            Ty::Prim("u64") => l.push(self.absorb(v)),
            Ty::Prim(_) => l.push(self.absorb(rp![v, " as u64"])),
            Ty::Arr(t, n) => for i in 0..*n { self.feed(t, rp![&r, format!("[{i}]")], Pk::Value, l); },
            t => l.push(self.w.mc(self.v.digest, "feed", t, vec![], Some(Ty::Param(V)), Some((r, pk)), vec![rp!["out"]])),
        }
    }
    fn dupped(&self, t: &Ty, r: R, pk: Pk) -> R {
        match t {
            Ty::Prim(_) => if pk == Pk::Value { r } else { rp!["*", r] },
            Ty::Arr(t, n) => rp!["[", join((0..*n).map(|i| self.dupped(t, rp![&r, format!("[{i}]")], Pk::Value)).collect(), ", "), "]"],
            t => self.w.mc(self.v.dup, "dup", t, vec![], None, Some((r, pk)), vec![]),
        }
    }
    /// A finite stream as a local type.
    fn cursor(&mut self) {
        let id = self.w.adts.len();
        let name = self.fresh(names::type_name) + "Iter";
        self.names.insert(name.clone());
        let arity = self.rng.below(2);
        let step = self.small();
        let v = Variant { name: String::new(), shape: Shape::Named, fields: vec![("at".into(), U64), ("end".into(), U64)] };
        let doc = self.doc();
        let mut fields = v.fields.clone();
        if arity == 1 { fields.push(("item".into(), Ty::Param(T))); }
        let params: Vec<u8> = [T][..arity].to_vec();
        self.w.adts.push(Adt { name, module: self.module, arity, kind: Kind::Opaque, variants: vec![Variant { fields, ..v }], clone: false, copy: false, inh: gens(&params, vec![]), doc });
        self.w.mods[self.module].items.push(Item::Adt(id));
        self.lines += 5;
        let me = self.me(id);
        let mk = self.v.make;
        let extra = if arity == 1 { rp![", item: ", self.w.mc(mk, "make", &Ty::Param(T), vec![], None, None, vec![rp!["seed"]])] } else { vec![] };
        let b = rp![P::Ctor(me.clone(), None, true), format!(" {{ at: seed % 7, end: seed % 7 + seed % 4"), extra, " }\n"];
        self.push_impl(mk, vec![], me.clone(), gens(&params, params.iter().map(|p| pred(*p, mk)).collect()), vec![], vec![("make", b)]);
        // The item: a number, a local type, or a copy of `T`.
        let own: Vec<usize> = self.adts.iter().copied().filter(|&a| self.w.adts[a].arity == 0 && self.w.adts[a].kind != Kind::Opaque).collect();
        let (item, e) = if arity == 1 {
            let t = Ty::Param(T);
            (Ty::Tup(vec![U64, t.clone()]), rp!["(", P::This, ".at, ", vec![P::Call(Box::new(Call { f: Callee::Clone(t), style: Style::Dot, infer: true, recv: Some((rp![P::This, ".item"], Pk::Value)), args: vec![] }))], ")"])
        } else if own.is_empty() || self.rng.pct(50) {
            (U64, rp!["mix(", P::This, format!(".at, {step})")])
        } else {
            let t = Ty::Adt(self.rng.pick(&own), vec![]);
            let e = self.w.mc(mk, "make", &t, vec![], None, None, vec![rp![P::This, ".at"]]);
            (t, e)
        };
        let step_ty = |v: &str| vec![P::Ctor(Ty::Adt(self.v.step, vec![item.clone()]), Some(v.into()), true)];
        let b = fill("if $s.at >= $s.end {\n    return $0;\n}\n$s.at += 1;\n$1($2)\n", &[step_ty("Done"), step_ty("Yield"), e]);
        let g = gens(&params, params.iter().flat_map(|p| [pred(*p, self.v.digest), pred(*p, CLONE)]).collect());
        self.lines += 10;
        self.w.plain_impl(self.module, self.v.stream, vec![], me, g, vec![item], vec![], vec![("next", b)]);
        self.adts.push(id);
        self.vis_adts.push(id);
    }

    // ---- traits

    fn trait_method_name(&mut self, recv: Recv, local: &HashSet<String>) -> String {
        loop {
            if self.rng.pct(10) {
                // One that exists: of another trait, or an inherent method that takes the same receiver. None of the
                // vocabulary, since all calls of a shared name are written `<T as Tr>::m`: a tenth of the lines would
                // then look different from one seed to the next.
                let mut v: Vec<String> = self.trait_methods.keys().cloned().collect();
                v.extend(self.inherent.iter().filter(|(_, r)| **r == Some(recv) && recv != Recv::None).map(|(n, _)| n.clone()));
                v.retain(|n| !self.vocab_names.contains(n));
                if v.is_empty() { continue; }
                v.sort();
                let n = v[self.rng.below(v.len())].clone();
                if !local.contains(&n) && self.inherent.get(&n).is_none_or(|r| *r == Some(recv)) {
                    self.w.clash.insert(n.clone());
                    self.trait_methods.entry(n.clone()).or_insert(recv);
                    return n;
                }
            }
            let v = self.rng.pick(names::VERBS);
            let mut n = if self.rng.pct(40) { v.to_string() } else { format!("{v}_{}", self.rng.pick(names::NOUNS)) };
            if self.rng.pct(30) { n = format!("{v}_{}_{}", self.rng.pick(names::ADJS), self.rng.pick(names::NOUNS)); }
            // `move` is a keyword; the others are inherent in all integers or pointers.
            if ["move", "add", "read", "write", "get", "take"].contains(&n.as_str()) || names::NOUNS.contains(&n.as_str()) { continue; }
            if !self.trait_methods.contains_key(&n) && !self.inherent.contains_key(&n) {
                self.trait_methods.insert(n.clone(), recv);
                return n;
            }
        }
    }
    fn method_params(&mut self, x: bool, owner: &Ty) -> (Vec<(String, Ty)>, Gens) {
        let mut tys = vec![];
        let mut g = Gens::default();
        for _ in 0..self.rng.zipf(4) {
            tys.push(match self.rng.below(100) {
                0..=44 => U64,
                45..=54 => U32,
                55..=61 => BOOL,
                62..=76 => rf(owner),
                77..=84 if g.params.is_empty() => {
                    g = gens(&[V], vec![pred(V, self.v.sink)]);
                    mt(&Ty::Param(V))
                }
                85..=89 if g.params.is_empty() => {
                    g = gens(&[V], vec![pred(V, if self.rng.pct(50) { self.v.digest } else { self.v.rank })]);
                    rf(&Ty::Param(V))
                }
                _ => {
                    let own: Vec<usize> = self.vis_adts.iter().copied().filter(|&a| self.w.adts[a].arity == 0 && self.w.adts[a].kind != Kind::Opaque).collect();
                    if own.is_empty() { U64 } else { rf(&Ty::Adt(self.rng.pick(&own), vec![])) }
                }
            });
        }
        if x { tys.insert(self.rng.below(tys.len() + 1), rf(&Ty::Param(X))); }
        g.wher = self.rng.pct(25);
        self.taken.clear();
        (tys.into_iter().map(|t| (self.local_name(), t)).collect(), g)
    }

    fn local_trait(&mut self) {
        let id = self.w.traits.len();
        let name = self.fresh(|r| { let n = names::type_name(r); if r.pct(50) { n + ["able", "Like", "Ops", "Source"][r.below(4)] } else { n } });
        let level = self.next_level;
        self.next_level += 2;
        let two = self.two();
        let blanket = two && self.rng.pct(15);
        let x = two && !blanket && self.rng.pct(20);
        let mut supers = vec![];
        if blanket {
            supers.push(if self.rng.pct(50) { self.v.digest } else { self.v.rank });
        } else if self.rng.pct(35) {
            let own: Vec<usize> = self.traits.iter().copied().filter(|&t| self.w.traits[t].gens.params.is_empty() && !self.w.traits[t].blanket).collect();
            if !own.is_empty() && self.rng.pct(35) { supers.push(self.rng.pick(&own)); } else { supers.push(self.rng.pick(&[self.v.digest, self.v.rank, self.v.digest])); }
        }
        if two && !blanket && self.rng.pct(10) { supers.push(self.v.tagged); }
        let mut g = if x { gens(&[X], vec![pred(X, self.v.digest)]) } else { Gens::default() };
        g.wher = self.rng.pct(25);
        let mut assoc = vec![];
        if two && !blanket && !x && self.rng.pct(35) {
            let used: Vec<String> = supers.iter().flat_map(|s| self.w.closure(*s)).flat_map(|t| self.w.traits[t].assoc.iter().map(|a| a.0.clone()).collect::<Vec<_>>()).collect();
            let n = *["Out", "Key", "Unit", "Part", "Elem"].iter().skip(self.rng.below(3)).find(|n| !used.contains(&n.to_string())).unwrap();
            assoc.push((n.to_string(), vec![self.v.digest]));
        }
        let me = Ty::Param(SELF);
        let mut consts: Vec<(String, Ty, Option<R>)> = vec![];
        if two && !blanket && !x && self.rng.pct(30) {
            for i in 0..self.rng.range(1, 2) {
                let t = if self.rng.pct(60) { U64 } else { U32 };
                let mut n = names::const_name(&mut self.rng);
                while consts.iter().any(|c| c.0 == n) { n = names::const_name(&mut self.rng); }
                let d = (i == 1).then(|| if consts[0].1 == t && self.rng.pct(50) { rp![P::Const(me.clone(), id, 0), " ^ 5"] } else { rp![self.small().to_string()] });
                consts.push((n, t, d));
            }
        }
        let doc = self.doc();
        self.w.traits.push(Trait { name, module: self.module, gens: g, supers, assoc: assoc.clone(), consts, methods: vec![], level, blanket, doc });
        self.w.mods[self.module].items.push(Item::Trait(id));
        self.lines += 2 + assoc.len() + self.w.traits[id].consts.len();

        // Signatures first; provided methods can call the required ones.
        let n = self.rng.quantile(&[(0.0, 1.0), (0.4, 2.0), (0.75, 4.0), (0.95, 7.0), (1.0, 10.0)]).round() as usize;
        let mut local = HashSet::new();
        let mut methods = vec![];
        for i in 0..n {
            let out = !assoc.is_empty() && i == 0;
            let recv = match self.rng.below(100) { _ if out || blanket => Recv::Ref, 0..=62 => Recv::Ref, 63..=82 => Recv::Mut, 83..=86 => Recv::Val, _ => Recv::None };
            let provided = blanket || (i > 0 && recv != Recv::Val && self.rng.pct(38));
            let with_x = x && (i == 0 || self.rng.pct(40)) && recv != Recv::None;
            let (params, gm) = self.method_params(with_x, &me);
            let own: Vec<usize> = self.vis_adts.iter().copied().filter(|&a| self.w.adts[a].arity == 0 && self.w.adts[a].kind != Kind::Opaque).collect();
            let ret = match (recv, self.rng.below(100)) {
                _ if out => Ty::Proj(Box::new(me.clone()), id, 0),
                (Recv::None, 0..=49) if !provided => me.clone(),
                (Recv::Mut, 0..=54) => Ty::Unit,
                (_, 0..=54) => U64,
                (_, 55..=66) => U32,
                (_, 67..=84) => BOOL,
                (_, 85..=91) if !provided => me.clone(),
                _ => if own.is_empty() { U64 } else { Ty::Adt(self.rng.pick(&own), vec![]) },
            };
            let name = self.trait_method_name(recv, &local);
            local.insert(name.clone());
            let sig = Sig { name, recv, gens: gm, params, ret, life: false, cost: if provided { 180 } else { 60 }, level: level + provided as u32 };
            let doc = self.doc();
            // The empty body is replaced below.
            methods.push(Method { sig, body: provided.then(Vec::new), doc });
        }
        self.lines += methods.iter().filter(|m| m.body.is_none()).count();
        self.w.traits[id].methods = methods;
        self.vis_traits.push(id);
        self.traits.push(id);
        for m in 0..n {
            if self.w.traits[id].methods[m].body.is_none() { continue; }
            let sig = self.w.traits[id].methods[m].sig.clone();
            let args: Vec<Ty> = if x { vec![Ty::Param(X)] } else { vec![] };
            let env = [vec![Pred { ty: me.clone(), tr: id, args }], self.w.traits[id].gens.preds.clone(), sig.gens.preds.clone()].concat();
            let mut body = None;
            while body.is_none() {
                self.begin(&env, level + 1, 170, Some((sig.recv, &me)), &sig.params, &sig.ret);
                let l = self.method_lines() + self.rng.below(3);
                body = self.body(l);
            }
            self.lines += 2 + newlines(body.as_ref().unwrap());
            self.w.traits[id].methods[m].body = body;
        }

        if blanket {
            let preds = self.w.traits[id].supers.iter().map(|s| pred(T, *s)).collect();
            let i = self.push_impl(id, vec![], Ty::Param(T), gens(&[T], preds), vec![], vec![]);
            self.my_impls.push(i);
            return;
        }
        let want = self.rng.zipf(4) + 1;
        let mut done = 0;
        for _ in 0..want * 4 {
            if done == want { break; }
            if let Some(t) = self.impl_target() { done += self.implement(id, t) as usize; }
        }
        if done == 0 {
            // There always is a type for which it works.
            let a = self.adt(0, Kind::Struct, false);
            assert!(self.implement(id, Ty::Adt(a, vec![])));
        }
    }
    fn impl_target(&mut self) -> Option<Ty> {
        if self.two() {
            match self.rng.below(100) {
                0..=9 => return Some(Ty::Prim(self.rng.pick(&["u32", "u64", "bool", "i64", "char"]))),
                10..=12 => return Some(Ty::Ref(Box::new(U32), true)),
                13..=16 => return Some(Ty::Tup(vec![Ty::Param(T), U64])),
                _ => {}
            }
        }
        // 20% for types of other modules.
        let v: Vec<usize> = if self.rng.pct(80) { self.adts.clone() } else { self.vis_adts.clone() };
        let v: Vec<usize> = v.into_iter().filter(|&a| self.w.adts[a].kind != Kind::Opaque).collect();
        if v.is_empty() { return None; }
        let a = self.rng.pick(&v);
        Some(self.me(a))
    }
    /// Implements a local trait, and what it needs. False if that is not possible.
    fn implement(&mut self, tr: usize, me: Ty) -> bool {
        // At most one impl per head, so nothing overlaps; others follow only for other arguments of the trait.
        let taken = |g: &Gen| g.w.impls.iter().any(|i| i.tr == tr && match (&i.me, &me) {
            (Ty::Adt(a, _), Ty::Adt(b, _)) => a == b,
            (Ty::Tup(_), Ty::Tup(_)) => true,
            (a, b) => a == b,
        });
        if taken(self) { return false; }
        let params: Vec<u8> = [T, U].into_iter().filter(|p| me.mentions(*p)).collect();
        for s in self.w.traits[tr].supers.clone() {
            // The bounds given below, so that a missing impl can be told from a missing bound.
            let full: Vec<Pred> = params.iter().flat_map(|p| self.all_bounds(*p)).collect();
            let full = self.w.elaborate(&full);
            if self.w.prove(&full, &me, s, &[]).is_none() {
                let ok = match &me {
                    _ if self.w.traits[s].module > 2 => self.implement(s, me.clone()),
                    Ty::Adt(a, _) => { self.add_vocab(*a, s); true }
                    _ => false,
                };
                if !ok { return false; }
            }
        }
        let mut preds = vec![];
        for &p in &params { preds.extend(self.bounds(p, true)); }
        let env = self.w.elaborate(&preds);
        if self.w.traits[tr].supers.iter().any(|s| self.w.prove(&env, &me, *s, &[]).is_none()) {
            preds = params.iter().flat_map(|p| self.all_bounds(*p)).collect();
            // The one bound beyond those that `bounds` gives, and only to `U`.
            let env = self.w.elaborate(&preds);
            if self.w.traits[tr].supers.iter().any(|s| self.w.prove(&env, &me, *s, &[]).is_none()) { preds.push(pred(U, COPY)); }
            let env = self.w.elaborate(&preds);
            assert!(self.w.traits[tr].supers.iter().all(|s| self.w.prove(&env, &me, *s, &[]).is_some()));
        }
        let wher = self.rng.pct(25);
        let g = Gens { params: params.clone(), preds, wher };
        let mut args: Vec<Vec<Ty>> = vec![vec![]];
        if !self.w.traits[tr].gens.params.is_empty() {
            let own: Vec<usize> = self.adts.iter().copied().filter(|&a| self.w.adts[a].arity == 0 && self.w.adts[a].kind != Kind::Opaque).collect();
            args = match self.rng.below(4) {
                0 if params.contains(&T) => vec![vec![Ty::Param(T)]],
                1 if !own.is_empty() => vec![vec![Ty::Adt(self.rng.pick(&own), vec![])]],
                2 => vec![vec![U64], vec![U32]],
                _ => vec![vec![U64]],
            };
        }
        // The first impl of a trait leaves all provided methods as they are.
        let first = !self.w.impls.iter().any(|i| i.tr == tr);
        for args in args {
            let env = self.w.elaborate(&g.preds);
            let assoc: Vec<Ty> = self.w.traits[tr].assoc.clone().iter().map(|_| {
                let c = [vec![U64, U64, U32], self.adts.iter().filter(|a| self.w.adts[**a].arity == 0).map(|a| Ty::Adt(*a, vec![])).collect(), params.iter().map(|p| Ty::Param(*p)).collect()].concat();
                let c: Vec<Ty> = c.into_iter().filter(|t| self.w.prove(&env, t, self.v.digest, &[]).is_some()).collect();
                c[self.rng.below(c.len())].clone()
            }).collect();
            let consts: Vec<Option<R>> = (0..self.w.traits[tr].consts.len()).map(|i| {
                let d = self.w.traits[tr].consts[i].2.is_some();
                (!d || self.rng.pct(40)).then(|| rp![self.small().to_string()])
            }).collect();
            let n = self.w.traits[tr].methods.len();
            self.lines += 2 + assoc.len() + consts.iter().flatten().count();
            // `Self::Out` is ambiguous in an enum with a variant `Out`.
            let variant = |g: &Gen| matches!(&me, Ty::Adt(a, _) if g.w.adts[*a].variants.iter().any(|v| g.w.traits[tr].assoc.iter().any(|b| b.0 == v.name)));
            let projs = self.rng.pct(50) && !variant(self);
            let i = self.w.add_impl(Impl { tr, args: args.clone(), me: me.clone(), gens: g.clone(), assoc, consts, bodies: vec![None; n], module: self.module, projs });
            self.w.mods[self.module].items.push(Item::Impl(i));
            self.my_impls.push(i);
            for m in 0..n {
                let provided = self.w.traits[tr].methods[m].body.is_some();
                if provided && (first || !self.rng.pct(33)) { continue; }
                let sig = self.w.traits[tr].methods[m].sig.clone();
                let env = [g.preds.clone(), sig.gens.preds.clone()].concat();
                let mut s = NONE;
                s[SELF as usize] = Some(me.clone());
                s[X as usize] = args.first().cloned();
                let ps: Vec<(String, Ty)> = sig.params.iter().map(|(n, t)| (n.clone(), self.w.norm(&env, &t.subst(&s)))).collect();
                let ret = self.w.norm(&env, &sig.ret.subst(&s));
                let mut body = None;
                while body.is_none() {
                    // An impl of an older trait must not call what is newer.
                    self.begin(&env, sig.level, sig.cost - 5, Some((sig.recv, &me)), &ps, &ret);
                    let l = self.method_lines();
                    body = self.body(l);
                }
                self.lines += 2 + newlines(body.as_ref().unwrap());
                self.w.impls[i].bodies[m] = body;
            }
        }
        true
    }
    fn all_bounds(&self, p: u8) -> Vec<Pred> {
        let mut r = vec![pred(p, self.v.make), pred(p, self.v.rank), pred(p, self.v.dup)];
        if self.two() {
            r.push(pred(p, self.v.tagged));
            r.extend([U64, U32].map(|x| Pred { ty: Ty::Param(p), tr: self.v.conv, args: vec![x] }));
        }
        r
    }

    // ---- extras

    /// Types that only the extra impls are for.
    fn make_pads(&mut self, n: usize) {
        self.module = self.w.mods.len();
        self.w.mods.push(Mod { name: "pads".into(), items: vec![] });
        let vis = std::mem::take(&mut self.vis_adts);
        for i in 0..n {
            let id = self.w.adts.len();
            self.w.adts.push(Adt {
                name: format!("Pad{i}"), module: self.module, arity: 0, kind: Kind::Struct, clone: self.two(), copy: self.two(), inh: Gens::default(), doc: String::new(),
                variants: vec![Variant { name: String::new(), shape: Shape::Named, fields: vec![("word".into(), U64)] }],
            });
            self.w.mods[self.module].items.push(Item::Adt(id));
            self.pads.push(id);
            for tr in [self.v.make, self.v.digest, self.v.rank].into_iter().chain(if self.two() { vec![self.v.tagged] } else { vec![self.v.dup] }) { self.add_vocab(id, tr); }
        }
        self.vis_adts = vis;
        self.lines = 0;
    }
    /// Adds the extra impls to a trait, or to a copy of it that nothing calls.
    fn pad(&mut self, tr: usize) {
        let t = &self.w.traits[tr];
        let twin = self.w.traits.len();
        let again = |t: &Ty| t.map(&mut |t| match t { Ty::Proj(me, r, a) if *r == tr => Some(Ty::Proj(me.clone(), twin, *a)), _ => None });
        let methods = t.methods.iter().map(|m| {
            let mut sig = m.sig.clone();
            for p in &mut sig.params { p.1 = again(&p.1); }
            sig.ret = again(&sig.ret);
            Method { sig, body: None, doc: String::new() }
        }).collect();
        let copy = Trait {
            name: format!("{}Twin", t.name), module: self.module, gens: t.gens.clone(), supers: t.supers.iter().copied().filter(|s| self.w.traits[*s].module == 1).collect(),
            assoc: t.assoc.clone(), consts: t.consts.iter().map(|c| (c.0.clone(), c.1.clone(), None)).collect(), methods, level: t.level, blanket: false, doc: String::new(),
        };
        self.w.traits.push(copy);
        self.w.mods[self.module].items.push(Item::Trait(twin));
        for i in 0..self.extra_impls {
            let me = Ty::Adt(self.pads[i], vec![]);
            let to = if self.decoys { twin } else { tr };
            // The same methods in both cases, so all of them.
            let t = &self.w.traits[to];
            let bodies = t.methods.iter().enumerate().map(|(m, d)| {
                let k = (i * 7 + m + 1).to_string();
                Some(match &d.sig.ret {
                    Ty::Unit => rp![format!("hide({k});\n")],
                    Ty::Prim("bool") => rp![format!("hide({k}) == 1\n")],
                    Ty::Prim("u64") | Ty::Proj(..) => rp![format!("hide({k})\n")],
                    Ty::Prim(p) => rp![format!("hide({k}) as {p}\n")],
                    Ty::Param(_) => rp![P::Ctor(me.clone(), None, true), format!(" {{ word: {k} }}\n")],
                    t => rp![self.w.mc(self.v.make, "make", t, vec![], None, None, vec![rp![k]]), "\n"],
                })
            }).collect();
            let (assoc, consts) = (vec![U64; t.assoc.len()], (0..t.consts.len()).map(|c| Some(rp![(c + 1).to_string()])).collect());
            let args = if t.gens.params.is_empty() { vec![] } else { vec![U64] };
            let id = self.w.add_impl(Impl { tr: to, args, me, gens: Gens::default(), assoc, consts, bodies, module: self.module, projs: false });
            self.w.mods[self.module].items.push(Item::Impl(id));
        }
    }
    /// Module `more`: traits for the scope of every module, one in four with a method name that is in use.
    fn more_traits(&mut self, n: usize) {
        self.module = self.w.mods.len();
        self.w.mods.push(Mod { name: "more".into(), items: vec![] });
        let mut used: Vec<String> = self.w.traits.iter().flat_map(|t| t.methods.iter().filter(|m| m.sig.recv == Recv::Ref).map(|m| m.sig.name.clone())).filter(|n| !self.w.clash.contains(n)).collect();
        used.sort();
        used.dedup();
        for i in 0..n {
            let id = self.w.traits.len();
            let name = self.fresh(names::type_name) + "Ext";
            let a = self.w.adts.len();
            self.w.adts.push(Adt {
                name: format!("{name}Pad"), module: self.module, arity: 0, kind: Kind::Struct, clone: false, copy: false, inh: Gens::default(), doc: String::new(),
                variants: vec![Variant { name: String::new(), shape: Shape::Named, fields: vec![("word".into(), U64)] }],
            });
            let m1 = if i % 4 == 3 { self.rng.pick(&(0..used.len()).collect::<Vec<_>>()) } else { usize::MAX };
            let m1 = used.get(m1).cloned().unwrap_or_else(|| format!("ext_{i}_get"));
            let ms = [m1, format!("ext_{i}_check")];
            let methods = ms.iter().map(|m| Method { sig: vocab::sig(m, Recv::Ref, &[], U64, 1, 1), body: None, doc: String::new() }).collect();
            self.w.traits.push(Trait { name, module: self.module, gens: Gens::default(), supers: vec![], assoc: vec![], consts: vec![], methods, level: 1, blanket: false, doc: String::new() });
            let bodies = vec![Some(rp![P::This, ".word\n"]), Some(rp![format!("{i} ^ "), P::This, ".word\n"])];
            let im = self.w.add_impl(Impl { tr: id, args: vec![], me: Ty::Adt(a, vec![]), gens: Gens::default(), assoc: vec![], consts: vec![], bodies, module: self.module, projs: false });
            self.w.mods[self.module].items.extend([Item::Adt(a), Item::Trait(id), Item::Impl(im)]);
        }
    }

    // ---- fns

    fn function(&mut self) {
        let own: Vec<usize> = self.adts.iter().copied().filter(|&a| self.w.adts[a].kind != Kind::Opaque).collect();
        let adt = self.rng.pct(60).then(|| self.rng.pick(&own));
        let mut g = Gens::default();
        let mut outer = vec![];
        let mut me = None;
        if let Some(a) = adt {
            outer = self.w.adts[a].inh.preds.clone();
            me = Some(self.me(a));
            if self.rng.pct(15) {
                let tr = self.rng.pick(&[self.v.sink, self.v.digest, self.v.rank]);
                g = gens(&[V], vec![pred(V, tr)]);
            }
        } else {
            // Local traits can bound `S` if something implements them.
            let local: Vec<usize> = self.vis_traits.iter().copied().filter(|&t| self.w.traits[t].module > 2 && !self.w.traits[t].blanket).collect();
            match self.rng.below(100) {
                0..=17 if !local.is_empty() => g = self.local_bound(&local),
                18..=39 => g = gens(&[T], self.bounds(T, false)),
                40..=45 => g = gens(&[T, U], [self.bounds(T, false), self.bounds(U, false)].concat()),
                _ => {}
            }
        }
        g.wher = self.rng.pct(25);
        let recv = match (adt, self.rng.below(100)) { (None, _) => Recv::None, (_, 0..=52) => Recv::Ref, (_, 53..=79) => Recv::Mut, (_, 80..=88) => Recv::Val, _ => Recv::None };
        let env = [outer, g.preds.clone()].concat();
        // Types for the signature.
        self.begin(&env, u32::MAX - 1, MAX_COST, None, &[], &Ty::Unit);
        let mut tys = vec![];
        for &p in &g.params {
            let t = Ty::Param(p);
            let sink = env.iter().any(|q| q.ty == t && q.tr == self.v.sink);
            let mt_ = p == S && self.w.traits[env.iter().find(|q| q.ty == t).unwrap().tr].methods.iter().any(|m| m.sig.recv == Recv::Mut) && self.rng.pct(60);
            tys.push(if sink || mt_ { mt(&t) } else if self.makeable(&t) && self.rng.pct(35) { t } else { rf(&t) });
        }
        for _ in 0..self.rng.zipf(4) {
            let t = self.some_type().unwrap_or(U64);
            tys.push(match self.rng.below(100) {
                0..=39 => U64,
                40..=49 => U32,
                50..=59 => BOOL,
                60..=84 => rf(&t),
                85..=92 => mt(&t),
                _ => t,
            });
        }
        let k = self.rng.below(tys.len().max(1));
        tys.rotate_left(k);
        let writes = recv == Recv::Mut || tys.iter().any(|t| matches!(t, Ty::Mut(_)));
        let ret = match self.rng.below(100) {
            0..=44 => U64,
            45..=54 => BOOL,
            55..=59 => U32,
            60..=72 if writes => Ty::Unit,
            60..=76 if self.assoc_result(&g).is_some() => self.assoc_result(&g).unwrap(),
            _ => self.some_type().unwrap_or(U64),
        };
        self.taken.clear();
        let params: Vec<(String, Ty)> = tys.into_iter().map(|t| (self.local_name(), t)).collect();
        let lines = self.fn_lines().max((ret == Ty::Unit) as usize);
        let mut body = None;
        for _ in 0..20 {
            self.begin(&env, u32::MAX - 1, MAX_COST, me.as_ref().map(|t| (recv, t)), &params, &ret);
            // What an abandoned body called has to be called by another.
            let s = self.snap();
            body = self.body(lines);
            if body.is_some() { break; }
            self.undo(s);
        }
        let Some(body) = body else { return };
        let name = if adt.is_some() { self.inherent_name(adt.unwrap(), recv) } else { self.fresh(names::fn_name) };
        self.lines += 2 + newlines(&body) + if g.wher && !g.preds.is_empty() { 1 + g.params.len() } else { 0 };
        let id = self.w.funcs.len();
        let doc = self.doc();
        self.w.funcs.push(Func { sig: Sig { name, recv, gens: g, params, ret, life: false, cost: self.cost, level: self.level }, adt, module: self.module, body, doc, called: false });
        if adt.is_none() { self.w.mods[self.module].items.push(Item::Fn(id)); }
        self.vis_fns.push(id);
        self.fns.push(id);
    }
    /// `S::Out`, if the bound of `S` has it.
    fn assoc_result(&self, g: &Gens) -> Option<Ty> {
        let p = g.preds.iter().find(|p| p.ty == Ty::Param(S))?;
        (!self.w.traits[p.tr].assoc.is_empty() && self.w.traits[p.tr].gens.params.is_empty()).then(|| Ty::Proj(Box::new(Ty::Param(S)), p.tr, 0))
    }
    fn local_bound(&mut self, local: &[usize]) -> Gens {
        let tr = self.rng.pick(local);
        let ims: Vec<usize> = (0..self.w.impls.len()).filter(|&i| self.w.impls[i].tr == tr && self.w.adts.get(if let Ty::Adt(a, _) = &self.w.impls[i].me { *a } else { 0 }).is_some()).collect();
        let i = self.rng.pick(&ims);
        let args = self.w.impls[i].args.clone();
        let s = Ty::Param(S);
        let mut preds = vec![Pred { ty: s.clone(), tr, args: args.clone() }];
        if self.rng.pct(35) { preds.push(pred(S, if self.rng.pct(50) { self.v.make } else { self.v.digest })); }
        if args.iter().any(|a| a.mentions(T)) {
            preds.extend(self.w.impls[i].gens.preds.iter().filter(|p| p.ty == Ty::Param(T)).cloned());
            return gens(&[S, T], preds);
        }
        // A bound on the associated type, if this impl meets it.
        if let (Some(a), true, true) = (self.w.impls[i].assoc.first(), self.w.traits[tr].gens.params.is_empty(), self.rng.pct(40)) {
            let env = self.w.elaborate(&self.w.impls[i].gens.preds);
            if self.w.prove(&env, a, self.v.rank, &[]).is_some() { preds.push(Pred { ty: Ty::Proj(Box::new(s), tr, 0), tr: self.v.rank, args: vec![] }); }
        }
        gens(&[S], preds)
    }
    fn inherent_name(&mut self, a: usize, recv: Recv) -> String {
        let used: HashSet<String> = self.w.funcs.iter().filter(|f| f.adt == Some(a)).map(|f| f.sig.name.clone()).collect();
        loop {
            let v = self.rng.pick(names::VERBS);
            let n = match self.rng.below(10) {
                0..=2 => v.to_string(),
                3..=7 => format!("{v}_{}", self.rng.pick(names::NOUNS)),
                _ => format!("{v}_{}_{}", self.rng.pick(names::ADJS), self.rng.pick(names::NOUNS)),
            };
            if n == "move" || n == "get" || used.contains(&n) || self.trait_methods.contains_key(&n) { continue; }
            match self.inherent.get_mut(&n) {
                Some(r) => if *r != Some(recv) { *r = None },
                None => { self.inherent.insert(n.clone(), Some(recv)); }
            }
            return n;
        }
    }

    // ---- drivers

    /// Calls everything in the module that nothing else calls. With `generic`, code that involves `T` or `U`.
    fn driver(&mut self, generic: bool) -> R {
        let env: Vec<Pred> = if generic { [self.all_bounds(T), self.all_bounds(U), if self.two() { vec![pred(U, COPY)] } else { vec![] }].concat() } else { vec![] };
        let s = ("s".to_string(), U64);
        self.driver = true;
        self.begin(&env, u32::MAX - 1, u64::MAX / 4, None, &[s], &Ty::Unit);
        self.taken.insert("acc".into());
        // Only values made for the call are used, so nothing depends on what came before.
        let mut n = 0;
        let mut out = vec![];
        for f in self.fns.clone() {
            let d = &self.w.funcs[f];
            let is_generic = d.sig.gens.params.iter().any(|p| *p != V) || d.adt.is_some_and(|a| self.w.adts[a].arity > 0);
            if d.called || is_generic != generic { continue; }
            let mut start = NONE;
            if let Some(a) = d.adt { for p in 0..self.w.adts[a].arity { start[p] = Some(Ty::Param(p as u8)); } }
            let ret = d.sig.ret.clone();
            let (recv, me) = (d.sig.recv, d.adt.map(|a| self.me(a)));
            let s = self.instantiate(f, start).unwrap_or_else(|| panic!("no types for {}", self.w.funcs[f].sig.name));
            let ret = self.w.norm(&self.env, &ret.subst(&s));
            self.drive(&mut n, recv, me.as_ref(), &ret, |g, _| g.fn_call(f, s, 0));
        }
        for i in self.my_impls.clone() {
            let d = &self.w.impls[i];
            let (tr, args, me) = (d.tr, d.args.clone(), d.me.clone());
            if (!d.gens.params.is_empty()) != generic { continue; }
            for m in 0..self.w.traits[tr].methods.len() {
                let recv = self.w.traits[tr].methods[m].sig.recv;
                let (_, ret) = self.method_types(tr, &args, &me, m);
                let args = args.clone();
                self.drive(&mut n, recv, Some(&me), &ret, |g, p| g.method_call(p, &me, tr, args, m, 0));
            }
        }
        self.driver = false;
        out.append(&mut self.out);
        out
    }
    fn drive(&mut self, n: &mut usize, recv: Recv, me: Option<&Ty>, ret: &Ty, call: impl FnOnce(&mut Gen, Option<Place>) -> Option<R>) {
        self.locals.truncate(1);
        self.frozen.clear();
        self.locked.clear();
        let mut place = None;
        if let (Some(t), true) = (me, matches!(recv, Recv::Ref | Recv::Mut | Recv::Val)) {
            let c = self.small();
            let e = self.make(t, rp![format!("s ^ {c}")]);
            *n += 1;
            let v = format!("v{n}");
            self.line(rp![if recv == Recv::Mut { "let mut " } else { "let " }, &v, " = ", e, ";"]);
            self.declare(&v, t.clone(), recv == Recv::Mut);
            place = Some(Place { r: rp![&v], ty: t.clone(), pk: Pk::Value, root: self.locals.len() - 1 });
        }
        let e = call(self, place.clone()).expect("a call from the driver");
        let mut results = vec![];
        if *ret == Ty::Unit {
            self.line(rp![e, ";"]);
        } else {
            *n += 1;
            let v = format!("v{n}");
            self.line(rp![format!("let {v} = "), e, ";"]);
            results.push((rp![&v], if matches!(ret, Ty::Ref(_, false)) { Pk::Ref } else { Pk::Value }, ret.clone()));
        }
        if let (Some(p), Recv::Mut) = (place, recv) { results.push((p.r, p.pk, p.ty)); }
        for (r, pk, t) in results {
            if let Some(e) = self.hash(&r, pk, &t) { self.line(rp!["acc = mix(acc, ", e, ");"]); }
        }
    }

    // ---- modules

    fn start(&mut self, name: String) {
        self.module = self.w.mods.len();
        self.w.mods.push(Mod { name, items: vec![] });
        self.lines = 0;
        self.fns.clear();
        self.adts.clear();
        self.traits.clear();
        self.my_impls.clear();
        self.usual = None;
        self.vis_fns = self.w.funcs.iter().enumerate().filter(|(_, f)| f.module == 1 && f.sig.level != u32::MAX).map(|f| f.0).collect();
        self.vis_adts.clear();
        self.vis_traits = self.vocab_traits();
    }
    fn generate(&mut self, budget: usize, earlier: &[usize]) {
        // Things from a few other modules.
        for _ in 0..self.rng.below(4) {
            if earlier.is_empty() { break; }
            let m = earlier[earlier.len() - 1 - self.rng.zipf(earlier.len())];
            for it in 0..self.w.mods[m].items.len() {
                match self.w.mods[m].items[it] {
                    Item::Adt(a) if self.rng.pct(25) && !self.vis_adts.contains(&a) => self.vis_adts.push(a),
                    Item::Trait(t) if self.rng.pct(40) && !self.vis_traits.contains(&t) && !self.w.traits[t].name.ends_with("Twin") => self.vis_traits.push(t),
                    Item::Fn(f) if self.rng.pct(15) && !self.vis_fns.contains(&f) => self.vis_fns.push(f),
                    _ => {}
                }
            }
        }
        let a = self.adt(0, Kind::Struct, false);
        self.usual = Some(Ty::Adt(a, vec![]));
        self.adt(0, Kind::Enum, false);
        self.adt(1, Kind::Struct, false);
        for _ in 0..(budget / 200).min(4) {
            let arity = self.rng.pick(&[0, 0, 0, 1, 1, 2]);
            let kind = if self.rng.pct(70) { Kind::Struct } else { Kind::Enum };
            self.adt(arity, kind, false);
        }
        for a in self.adts.clone() {
            if self.rng.pct(40) { self.add_vocab(a, self.v.rank); }
            if !self.two() && self.rng.pct(50) { self.add_vocab(a, self.v.dup); }
            if self.two() && self.rng.pct(20) { self.add_vocab(a, self.v.tagged); }
            if self.two() && self.rng.pct(25) { self.add_vocab(a, self.v.conv); }
        }
        if self.two() && self.rng.pct(60) { self.cursor(); }
        // Traits are spread over the module.
        let every = 330;
        let mut next = self.lines;
        while self.lines < budget {
            if self.lines >= next {
                next = self.lines + self.rng.range(every / 3, every * 5 / 3) as usize;
                self.local_trait();
            }
            self.function();
        }
        // Implement a trait of another module.
        let foreign: Vec<usize> = self.vis_traits.iter().copied().filter(|&t| self.w.traits[t].module > 2 && self.w.traits[t].module != self.module && !self.w.traits[t].blanket).collect();
        if !foreign.is_empty() && self.rng.pct(60) {
            let tr = self.rng.pick(&foreign);
            if let Some(t) = self.impl_target() { self.implement(tr, t); }
        }
        for &a in &self.adts {
            if self.fns.iter().any(|f| self.w.funcs[*f].adt == Some(a)) {
                let at = self.w.mods[self.module].items.iter().position(|i| matches!(i, Item::Adt(b) if *b == a)).unwrap();
                self.w.mods[self.module].items.insert(at + 1, Item::Inherent(a));
            }
        }
    }
    /// The types used as type arguments, with all impls of the vocabulary.
    fn kinds(&mut self) {
        self.module = 2;
        self.vis_traits = self.vocab_traits();
        let n = MAX_INSTANCES;
        let two = self.two();
        for i in 0..n {
            let kind = if i % 3 == 2 { Kind::Enum } else { Kind::Struct };
            let a = self.adt(0, kind, two && i < n / 2);
            // `Clone` has no exceptions among them.
            self.w.adts[a].clone = two;
            for tr in [self.v.rank, self.v.dup, self.v.tagged, self.v.conv] {
                if tr != usize::MAX && tr != CLONE { self.add_vocab(a, tr); }
            }
        }
        let adts: Vec<Ty> = self.adts.iter().map(|a| Ty::Adt(*a, vec![])).collect();
        let (mut ts, mut us) = (adts.clone(), adts.clone());
        if two {
            let p = |s| Ty::Prim(s);
            let mut other = vec![p("u8"), p("i16"), p("u32"), p("i64"), p("bool"), p("char"), Ty::Ref(Box::new(U32), true), Ty::Tup(vec![p("u8"), p("i64")])];
            us = [other.clone(), adts[..n / 2].to_vec()].concat();
            other[7] = Ty::Tup(vec![p("u16"), adts[n - 1].clone()]);
            ts = [other, adts[n / 2..].to_vec()].concat();
        }
        for v in [&mut ts, &mut us] {
            for i in (1..n).rev() { v.swap(i, self.rng.below(i + 1)); }
        }
        self.pool = [ts, us];
    }
}

pub fn program(cfg: &Cfg) -> String {
    let k = cfg.instances;
    assert!((1..=MAX_INSTANCES).contains(&k) && cfg.uses >= k && (1..=2).contains(&cfg.level));
    let mut g = Gen::new(cfg);
    g.kinds();
    let (mut lines, mut i) = (0, 0);
    let mut earlier = vec![];
    let mut drivers = vec![];
    while lines < cfg.lines {
        g.rng = Rng::stream(cfg.seed, 9001 + i);
        i += 1;
        let size = g.rng.range(400, 900) as usize;
        let rest = cfg.lines - lines;
        let name = g.fresh(names::mod_name);
        g.start(name);
        // A short remainder is added to the last module.
        g.generate(if rest < size + 250 { rest } else { size }, &earlier);
        lines += g.lines;
        let m = g.module;
        earlier.push(m);
        let fixed = g.driver(false);
        let generic = g.driver(true);
        drivers.push((m, "drive_plain".to_string(), fixed, NONE));
        for j in 0..cfg.uses {
            let s = sub(&[(T, g.pool[0][j % k].clone()), (U, g.pool[1][j % k].clone())]);
            drivers.push((m, format!("drive_{j}"), generic.clone(), s));
        }
    }
    // After everything else, which is therefore the same with and without extras.
    g.rng = Rng::stream(cfg.seed, 9002 + i);
    if cfg.extra_impls > 0 {
        let local: Vec<(usize, usize)> = (0..g.w.traits.len()).map(|t| (g.w.traits[t].module, t)).filter(|&(m, t)| earlier.contains(&m) && !g.w.traits[t].blanket).collect();
        g.make_pads(cfg.extra_impls);
        for (m, t) in local {
            g.module = m;
            g.pad(t);
        }
    }
    let counts = (g.w.traits.len() - 2, g.w.impls.len());
    if cfg.extra_traits > 0 { g.more_traits(cfg.extra_traits); }
    let p = Printer::new(&g.w, cfg.handwritten);
    let (texts, instances) = p.modules(&drivers, cfg.seed);

    let extras = if cfg.extra_impls + cfg.extra_traits == 0 { String::new() } else {
        format!(" {} extra impls per trait and {} extra traits{}.", cfg.extra_impls, cfg.extra_traits, if cfg.decoys { ", as decoys" } else { "" })
    };
    let made = if cfg.handwritten { format!("written out by hand: {instances} instances") } else { format!("{} traits, {} impls", counts.0, counts.1) };
    let mut out = format!(
        "// Generated by minigen: seed {}, {} code lines, profile traits, level {}, {made}.\n// {k} type arguments, {} uses.{extras}\n{}{}",
        cfg.seed, cfg.lines, cfg.level, cfg.uses, crate::emit::SUPPORT, vocab::SUPPORT,
    );
    let mut calls = String::new();
    for (m, text) in texts.iter().enumerate().skip(1) {
        let name = &g.w.mods[m].name;
        let scope = if cfg.extra_traits > 0 && !cfg.handwritten && earlier.contains(&m) { if cfg.decoys { "use crate::none::*;\n" } else { "use crate::more::*;\n" } } else { "" };
        out += &format!("\nmod {name} {{\nuse super::*;\n{scope}{text}");
        if earlier.contains(&m) {
            out += "\npub fn run_all(seed: u64) {\n    let mut acc = drive_plain(seed);\n";
            for j in 0..cfg.uses { out += &format!("    acc = mix(acc, drive_{j}(acc));\n"); }
            out += "    print_hex(acc);\n}\n";
            calls += &format!("    {name}::run_all(seed);\n");
        }
        out += "}\n";
    }
    if cfg.extra_traits > 0 && !cfg.handwritten { out += "\nmod none {}\n"; }
    out + &format!("\nfn main() {{\n    let seed = hide(1);\n{calls}}}\n")
}
