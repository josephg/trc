//! Generation of types, fns and closures.
use super::model::{Ty::*, *};
use super::render::Printer;
use super::vocab::{self, Vocab, M};
use super::{Cfg, MAX_INSTANCES};
use crate::names;
use crate::rng::Rng;
use std::collections::HashSet;
use std::rc::Rc;

/// An expression: text, binding strength, and a bound of its absolute value if it is a number.
#[derive(Clone)]
struct E {
    r: R,
    p: u8,
    b: f64,
}
const ATOM: u8 = 10;
const UNARY: u8 = 9;
const CAST: u8 = 8;
const MUL: u8 = 7;
const ADD: u8 = 6;
const BIT: u8 = 4;
const LOW: u8 = 0;
/// Bound of every i64 in a field, parameter or result.
const STORED: f64 = 4e9;
/// Dynamic cost allowed per fn; bounds the run time of the program.
const MAX_COST: u64 = 3000;
/// Elements of arrays and slices, at most.
const LEN: u64 = 8;

impl E {
    fn new(r: R, p: u8, b: f64) -> E {
        E { r, p, b }
    }
    /// As an operand that has to bind at least as strongly as `p`.
    fn at(&self, p: u8) -> R {
        if self.p < p { rope!["(", &self.r, ")"] } else { self.r.clone() }
    }
    /// Made small enough to be stored.
    fn fit(self) -> R {
        if self.b > STORED { rope![self.at(MUL), format!(" % {M}")] } else { self.r }
    }
}

#[derive(Clone)]
struct Local {
    name: String,
    ty: Ty,
    mutable: bool,
    /// Bound of a number.
    b: f64,
    /// Not to be changed or borrowed mutably.
    frozen: bool,
    /// Not to be used at all.
    hidden: bool,
}
impl Local {
    fn var(&self, u: Use) -> P {
        P::V(self.name.clone(), self.ty.clone(), u)
    }
}
#[derive(Clone)]
struct Slc {
    /// As an argument.
    arg: R,
    /// To be indexed.
    base: R,
    elem: Ty,
    root: usize,
}
/// A way to get a number from a value that a reference refers to.
#[derive(Clone)]
enum Proj {
    Itself,
    Field(String),
    Method(usize),
    Call(P, Ty),
}
#[derive(Default)]
struct Mix {
    /// By where they go: argument, variable, field, fn pointer.
    place: [usize; 4],
    captures: [usize; 5],
    modes: [usize; 3],
    params: [usize; 4],
    kinds: [usize; 3],
    annotated: usize,
    blocks: usize,
    by_move: usize,
    inner: usize,
    items: usize,
}

struct Gen {
    w: World,
    v: Vocab,
    rng: Rng,
    clos: usize,
    names: HashSet<String>,
    mix: Mix,
    module: usize,
    /// Fns that can be called from bodies, and their results' uses so far.
    vis: Vec<usize>,
    generic: Vec<usize>,
    adts: Vec<usize>,
    // The fn.
    /// Whether it has the type parameters `T` and `F`.
    open: bool,
    scope: Vec<Local>,
    taken: HashSet<String>,
    ret: Ty,
    mult: u64,
    cost: u64,
    nest: usize,
    /// Calls and struct literals around the expression.
    deep: usize,
    /// Where the locals of the innermost block start.
    base: usize,
    out: R,
}

fn lines(r: &R) -> usize {
    r.iter().map(|p| match p {
        P::S(s) => s.bytes().filter(|b| *b == b'\n').count(),
        P::Clo(c) => lines(&c.body),
        P::Call(_, _, a) => a.iter().map(lines).sum(),
        P::Value(_, _, a) => a.iter().map(lines).sum(),
        _ => 0,
    }).sum()
}

impl Gen {
    fn new(cfg: &Cfg) -> Gen {
        let mut w = World { mods: vec![String::new(), "combi".into(), "kinds".into()], ..Default::default() };
        let mut clos = 0;
        let v = vocab::build(&mut w, &mut clos, MAX_INSTANCES);
        let mut names: HashSet<String> = w.funcs.iter().map(|f| f.name.clone()).chain(w.adts.iter().map(|a| a.name.clone())).chain(w.mods.iter().cloned()).collect();
        names.extend(["Opt", "Drop", "Fn", "FnMut", "FnOnce", "Copy", "Clone", "hide", "show"].map(String::from));
        Gen {
            w, v, rng: Rng::stream(cfg.seed, 12000), clos, names, mix: Mix::default(), module: 0, vis: vec![], generic: vec![], adts: vec![],
            open: false, scope: vec![], taken: HashSet::new(), ret: Unit, mult: 1, cost: 0, nest: 0, deep: 0, base: 0, out: vec![],
        }
    }

    // ---- names

    fn fresh(&mut self, f: impl Fn(&mut Rng) -> String) -> String {
        for n in 0.. {
            let mut s = f(&mut self.rng);
            if n > 20 { s = format!("{s}{}", self.rng.below(10000)); }
            if self.names.insert(s.clone()) { return s; }
        }
        unreachable!()
    }
    fn local_name(&mut self) -> String {
        let base = if self.rng.pct(75) { self.rng.pick(names::NOUNS).to_string() } else { format!("{}_{}", self.rng.pick(names::ADJS), self.rng.pick(names::NOUNS)) };
        self.unused(&base)
    }
    fn unused(&mut self, base: &str) -> String {
        let mut s = base.to_string();
        let mut n = 2;
        while !self.taken.insert(s.clone()) {
            s = format!("{base}{n}");
            n += 1;
        }
        s
    }
    fn doc(&mut self) -> String {
        if !self.rng.pct(50) { return String::new(); }
        (0..self.rng.range(1, 3)).map(|_| {
            let k = self.rng.range(4, 10) as usize;
            format!("/// {}.\n", names::sentence(&mut self.rng, k))
        }).collect()
    }

    // ---- the scope

    fn put(&mut self, r: R) {
        r.add(&mut self.out);
    }
    fn line(&mut self, r: R) {
        self.put(rope![r, "\n"]);
    }
    fn declare(&mut self, name: &str, ty: Ty, mutable: bool, b: f64) {
        self.scope.push(Local { name: name.into(), ty, mutable, b, frozen: false, hidden: false });
    }
    /// `let name = e;`, and the name is in scope from here.
    fn bind(&mut self, r: R, ty: Ty, mutable: bool, b: f64) -> usize {
        let n = self.local_name();
        self.line(rope!["let ", if mutable { "mut " } else { "" }, P::Bind(n.clone()), " = ", r, ";"]);
        self.declare(&n, ty, mutable, b);
        self.scope.len() - 1
    }
    fn block(&mut self, mult: u64, f: impl FnOnce(&mut Gen)) {
        let n = self.scope.len();
        self.mult *= mult;
        self.nest += 1;
        let base = std::mem::replace(&mut self.base, n);
        f(self);
        self.base = base;
        self.nest -= 1;
        self.mult /= mult;
        self.scope.truncate(n);
    }
    fn afford(&mut self, cost: u64) -> bool {
        let c = self.cost + self.mult * cost;
        if c > MAX_COST { return false; }
        self.cost = c;
        true
    }
    /// Recent locals are more likely.
    fn recent<T: Clone>(&mut self, v: &[T]) -> Option<T> {
        if v.is_empty() { return None; }
        Some(v[v.len() - 1 - self.rng.zipf(v.len())].clone())
    }

    // ---- numbers

    fn projs(&self, t: &Ty) -> Vec<Proj> {
        match t {
            I64 => vec![Proj::Itself],
            Adt(a) => {
                let mut v: Vec<Proj> = self.w.adts[*a].fields.iter().filter(|f| matches!(f.1, I64 | U32 | U8 | Usize)).map(|f| Proj::Field(f.0.clone())).collect();
                v.extend(self.getters(*a).map(Proj::Method));
                v
            }
            Param(0) => self.scope.iter().filter(|l| l.ty == Param(1)).map(|l| Proj::Call(l.var(Use::Read), l.ty.clone())).collect(),
            _ => vec![],
        }
    }
    /// Cheap methods `(&self) -> i64`.
    fn getters(&self, a: usize) -> impl Iterator<Item = usize> + '_ {
        self.vis.iter().copied().filter(move |f| {
            let f = &self.w.funcs[*f];
            f.owner == Owner::Adt(a) && f.ret == I64 && f.params.len() == 1 && f.params[0].1 == rf(Adt(a)) && f.cost < 40
        })
    }
    /// `x` is a place for a value of type `t`, or a variable that is a reference to one.
    fn project(&self, x: &R, is_ref: bool, t: &Ty, p: &Proj) -> E {
        match p {
            Proj::Itself if is_ref => E::new(rope!["*", x], UNARY, STORED),
            Proj::Itself => E::new(x.clone(), ATOM, STORED),
            Proj::Field(f) => {
                let Adt(a) = t else { unreachable!() };
                let ft = self.w.adts[*a].fields.iter().find(|g| g.0 == *f).unwrap().1.clone();
                self.number(rope![x, ".", f.as_str()], &ft, STORED)
            }
            Proj::Method(f) => {
                // An associated fn whose only parameter happens to be `&Self` does not borrow its argument by itself.
                let method = self.w.funcs[*f].params[0].0 == "self";
                E::new(rope![P::Call(*f, vec![], vec![if method || is_ref { x.clone() } else { rope!["&", x] }])], ATOM, STORED)
            }
            Proj::Call(f, t) => E::new(rope![P::Value(vec![f.clone()], t.clone(), vec![if is_ref { x.clone() } else { rope!["&", x] }])], ATOM, STORED),
        }
    }
    fn number(&self, r: R, t: &Ty, b: f64) -> E {
        match t {
            I64 => E::new(r, ATOM, b),
            U8 => E::new(rope![r, " as i64"], CAST, 255.0),
            U32 => E::new(rope![r, " as i64"], CAST, 65535.0),
            _ => E::new(rope![r, " as i64"], CAST, 1e6),
        }
    }
    fn atoms(&self) -> Vec<E> {
        let mut v = vec![];
        for l in self.scope.iter().filter(|l| !l.hidden) {
            let x = vec![l.var(Use::Read)];
            match &l.ty {
                I64 | U8 | U32 | Usize => v.push(self.number(x, &l.ty, l.b)),
                Ref(t, _) => v.extend(self.projs(t).iter().map(|p| self.project(&x, true, t, p))),
                t @ (Adt(_) | Param(0)) => v.extend(self.projs(t).iter().map(|p| self.project(&x, false, t, p))),
                _ => {}
            }
        }
        v
    }
    fn lit(&mut self) -> E {
        let n = self.rng.range(1, 60);
        E::new(rope![n.to_string()], ATOM, n as f64)
    }
    fn atom(&mut self) -> E {
        let v = self.atoms();
        match self.recent(&v) {
            Some(e) => e,
            None => { let n = self.rng.range(1, 90); E::new(rope![format!("{n}i64")], ATOM, n as f64) }
        }
    }
    fn i64(&mut self, d: usize) -> E {
        let d = d.min(2usize.saturating_sub(self.deep));
        if d == 0 { return self.atom(); }
        match self.rng.weighted(&[24.0, 34.0, 13.0, 9.0, 7.0, 5.0, 2.0, 3.0]) {
            0 => self.atom(),
            1 => {
                let (a, b) = (self.i64(d - 1), if self.rng.pct(45) { self.lit() } else { self.i64(d - 1) });
                match self.rng.weighted(&[45.0, 25.0, 20.0, 10.0]) {
                    0 => E::new(rope![a.at(ADD), " + ", b.at(MUL)], ADD, a.b + b.b),
                    1 => E::new(rope![a.at(ADD), " - ", b.at(MUL)], ADD, a.b + b.b),
                    2 if a.b * 60.0 < 1e17 => { let l = self.lit(); E::new(rope![a.at(MUL), " * ", l.r], MUL, a.b * l.b) }
                    2 | 3 if a.b.max(b.b) < 1e17 => {
                        let m = self.rng.pick(&["15", "63", "255", "1023", "0xffff"]);
                        E::new(rope![a.at(ADD), " & ", m], BIT, 65535.0)
                    }
                    _ => { let l = self.rng.range(3, 997); E::new(rope![a.at(MUL), format!(" % {l}")], MUL, l as f64) }
                }
            }
            2 => self.call_of(&I64).map_or_else(|| self.atom(), |r| E::new(r, ATOM, STORED)),
            3 => self.element().unwrap_or_else(|| self.atom()),
            4 => self.local_call(d).unwrap_or_else(|| self.atom()),
            5 => {
                let v = self.slices(None, false);
                match self.recent(&v) { Some(s) => E::new(rope![s.base, ".len() as i64"], CAST, 1e6), None => self.atom() }
            }
            6 => self.reduce(d).unwrap_or_else(|| self.atom()),
            _ => {
                let (c, a, b) = (self.cond(1), self.i64(d - 1), self.i64(d - 1));
                E::new(rope!["if ", c, " { ", a.r, " } else { ", b.r, " }"], LOW, a.b.max(b.b))
            }
        }
    }
    fn stored(&mut self, d: usize) -> R {
        self.i64(d).fit()
    }
    fn cond(&mut self, d: usize) -> R {
        let bools: Vec<R> = self.scope.iter().filter(|l| !l.hidden).flat_map(|l| {
            let x = rope![l.var(Use::Read)];
            match &l.ty {
                Bool => vec![x],
                t => {
                    let t = if let Ref(t, _) = t { t } else { t };
                    let Adt(a) = t else { return vec![] };
                    self.w.adts[*a].fields.iter().filter(|f| f.1 == Bool).map(|f| rope![&x, ".", f.0.as_str()]).collect()
                }
            }
        }).collect();
        match self.rng.weighted(&[70.0, 12.0, 8.0, 10.0]) {
            1 if !bools.is_empty() => {
                let b = self.recent(&bools).unwrap();
                if self.rng.pct(30) { rope!["!", b] } else { b }
            }
            2 if d > 0 => {
                let (a, b) = (self.cond(0), self.cond(0));
                rope![a, self.rng.pick(&[" && ", " || "]), b]
            }
            3 if d > 0 => match self.call_of(&Bool) { Some(r) => r, None => self.cond(0) },
            _ => {
                let a = self.i64(d.min(1));
                let op = self.rng.pick(&[" < ", " > ", " <= ", " >= ", " == ", " != "]);
                // `x as i64 < y` would be read as generic arguments.
                let cast = matches!(a.r.last(), Some(P::S(s)) if s.ends_with(" as i64"));
                let a = if cast && a.p > LOW { rope!["(", a.r, ")"] } else { a.at(ADD) };
                let b = if self.rng.pct(60) { self.lit() } else { self.atom() };
                rope![a, op, b.at(ADD)]
            }
        }
    }
    fn index(&mut self, s: &Slc) -> R {
        let i: Vec<R> = self.scope.iter().filter(|l| !l.hidden && l.ty == Usize && l.name != "self").map(|l| vec![l.var(Use::Read)]).collect();
        match self.recent(&i) {
            Some(i) if self.rng.pct(70) => rope![&s.base, "[", i, " % ", &s.base, ".len()]"],
            _ => rope![&s.base, "[0]"],
        }
    }
    fn element(&mut self) -> Option<E> {
        let v = self.slices(None, false);
        let s = self.recent(&v)?;
        let ps = self.projs(&s.elem);
        if ps.is_empty() { return None; }
        let p = ps[self.rng.below(ps.len())].clone();
        let x = self.index(&s);
        Some(self.project(&x, false, &s.elem, &p))
    }

    // ---- slices

    fn slices(&self, elem: Option<&Ty>, mutable: bool) -> Vec<Slc> {
        let mut v = vec![];
        for (root, l) in self.scope.iter().enumerate() {
            if l.hidden || (mutable && l.frozen) { continue; }
            let u = if mutable { Use::Mut } else { Use::Read };
            let x = rope![l.var(u)];
            let amp = if mutable { "&mut " } else { "&" };
            let mut add = |arg: R, base: R, t: &Ty| if elem.is_none_or(|e| e == t) { v.push(Slc { arg, base, elem: t.clone(), root }) };
            let (of, is_mut) = match &l.ty {
                Slice(t, m) => {
                    if *m || !mutable { add(x.clone(), x, t); }
                    continue;
                }
                Arr(t, _) => {
                    if l.mutable || !mutable { add(rope![amp, &x], x, t); }
                    continue;
                }
                Ref(t, m) => (&**t, *m),
                t => (t, l.mutable),
            };
            let Adt(a) = of else { continue };
            if mutable && !is_mut { continue; }
            for (n, t) in &self.w.adts[*a].fields {
                if let Arr(t, _) = t { let p = rope![&x, ".", n.as_str()]; add(rope![amp, &p], p, t); }
            }
        }
        v
    }

    // ---- values and calls

    fn value(&mut self, t: &Ty) -> Option<R> {
        Some(match t {
            I64 => self.stored(1),
            Bool => self.cond(1),
            Usize => {
                let v: Vec<R> = self.scope.iter().filter(|l| !l.hidden && l.ty == Usize).map(|l| vec![l.var(Use::Read)]).collect();
                match self.recent(&v) { Some(r) if self.rng.pct(50) => r, _ => { let e = self.i64(1); rope!["(", e.at(ADD), " & 7) as usize"] } }
            }
            U32 => { let e = self.i64(1); rope!["(", e.at(ADD), " & 0xffff) as u32"] }
            U8 => { let e = self.i64(1); rope!["(", e.at(ADD), " & 127) as u8"] }
            Adt(a) => self.record(*a),
            Param(0) => { let v = self.slices(Some(t), false); let s = self.recent(&v)?; self.index(&s) }
            Arr(e, n) => {
                let v: Option<Vec<R>> = if self.rng.pct(50) { None } else { (0..*n).map(|_| self.value(e)).collect() };
                match v {
                    Some(v) => {
                        let mut r = rope!["["];
                        for (i, x) in v.into_iter().enumerate() { if i > 0 { ", ".add(&mut r); } x.add(&mut r); }
                        "]".add(&mut r);
                        r
                    }
                    None => rope!["[", self.value(e)?, format!("; {n}]")],
                }
            }
            Opt(t) => { let (c, v) = (self.cond(0), self.value(t)?); rope!["if ", c, " { ", P::Opt(true, (**t).clone()), "(", v, ") } else { ", P::Opt(false, (**t).clone()), " }"] }
            Ref(t, false) => {
                let mut v = vec![];
                for l in self.scope.iter().filter(|l| !l.hidden) {
                    if l.ty == Ref(t.clone(), false) { v.push(vec![l.var(Use::Read)]); }
                    if l.ty == Ref(t.clone(), true) { v.push(rope!["&*", l.var(Use::Read)]); }
                    if l.ty == **t { v.push(rope!["&", l.var(Use::Read)]); }
                }
                let s = self.slices(Some(t), false);
                if let Some(s) = self.recent(&s) { let i = self.index(&s); v.insert(0, rope!["&", i]); }
                match self.recent(&v) { Some(r) => r, None => rope!["&", self.value(t)?] }
            }
            Slice(t, false) => {
                let v = self.slices(Some(t), false);
                match self.recent(&v) {
                    Some(s) => s.arg,
                    None if **t == Param(0) => return None,
                    None => rope!["&", self.value(&Arr(t.clone(), 3))?],
                }
            }
            FnPtr(a, r) => {
                let fns: Vec<usize> = self.vis.iter().copied().filter(|f| {
                    let f = &self.w.funcs[*f];
                    f.ret == **r && f.params.len() == a.len() && f.params.iter().zip(a).all(|(p, a)| p.1 == *a) && f.cost < 40
                }).collect();
                let given: Vec<R> = self.scope.iter().filter(|l| !l.hidden && l.ty == *t).map(|l| vec![l.var(Use::Read)]).collect();
                if !given.is_empty() && self.rng.pct(40) { return self.recent(&given); }
                if !fns.is_empty() && self.rng.pct(35) { self.mix.items += 1; return Some(rope![P::Name(self.rng.pick(&fns))]); }
                let ps: Vec<(Ty, &str)> = a.iter().map(|t| (t.clone(), "")).collect();
                let c = self.closure(&ps, r, Want { place: 3, ..WANT })?;
                rope![P::Clo(c)]
            }
            _ => return None,
        })
    }
    fn record(&mut self, a: usize) -> R {
        let v: Vec<R> = self.scope.iter().filter(|l| !l.hidden).filter_map(|l| match &l.ty {
            Adt(b) if *b == a => Some(vec![l.var(Use::Read)]),
            Ref(t, _) if **t == Adt(a) => Some(rope!["*", l.var(Use::Read)]),
            _ => None,
        }).collect();
        let old = self.recent(&v);
        if let Some(r) = &old { if self.rng.pct(30) { return r.clone(); } }
        let fields = self.w.adts[a].fields.clone();
        if self.nest < 4 && self.deep == 0 && self.rng.pct(45) {
            self.deep += 1;
            let mut v = vec![];
            for (i, (n, t)) in fields.iter().enumerate() {
                if old.is_some() && i > 0 && self.rng.pct(65) { continue; }
                if let Some(x) = self.value(t) { v.push(rope![n.as_str(), ": ", x]); }
            }
            self.deep -= 1;
            if let Some(b) = old { v.push(rope!["..", b]); }
            let (open, sep, close) = if v.len() > 2 { (" {\n", ",\n", "\n}") } else { (" { ", ", ", " }") };
            let mut r = rope![P::Adt(a), open];
            for (i, x) in v.into_iter().enumerate() { rope![if i > 0 { sep } else { "" }, x].add(&mut r); }
            close.add(&mut r);
            return r;
        }
        let e = self.stored(1);
        let f = self.sample(a);
        rope![P::Call(f, vec![], vec![e])]
    }
    /// `sample` or `make` of a type.
    fn sample(&self, a: usize) -> usize {
        self.w.funcs.iter().position(|f| f.owner == Owner::Adt(a) && matches!(f.name.as_str(), "sample" | "make")).unwrap()
    }
    /// A call of a fn that changes nothing.
    fn call_of(&mut self, ret: &Ty) -> Option<R> {
        for _ in 0..4 {
            let v: Vec<usize> = self.vis.iter().copied().filter(|f| self.w.funcs[*f].ret == *ret).collect();
            let f = self.recent(&v)?;
            if self.w.funcs[f].params.iter().any(|p| matches!(p.1, Ref(_, true) | Slice(_, true))) { continue; }
            let cost = self.cost;
            if !self.afford(self.w.funcs[f].cost + 5) { continue; }
            if let Some(a) = self.args(f) { return Some(rope![P::Call(f, vec![], a)]); }
            self.cost = cost;
        }
        None
    }
    fn args(&mut self, f: usize) -> Option<Vec<R>> {
        self.deep += 1;
        let r = self.args_(f);
        self.deep -= 1;
        r
    }
    fn args_(&mut self, f: usize) -> Option<Vec<R>> {
        let ps: Vec<(String, Ty)> = self.w.funcs[f].params.iter().map(|p| (p.0.clone(), p.1.clone())).collect();
        let mut args: Vec<Option<R>> = vec![None; ps.len()];
        let mut hid = vec![];
        // What is borrowed mutably cannot be used by the other arguments.
        for (i, (n, t)) in ps.iter().enumerate() {
            let place = match t {
                Slice(t, true) => {
                    let v = self.slices(Some(t), true);
                    self.recent(&v).map(|s| (s.arg, s.root))
                }
                Ref(t, true) => {
                    let v: Vec<(R, usize)> = self.scope.iter().enumerate().filter(|(_, l)| !l.hidden && !l.frozen).filter_map(|(i, l)| {
                        let x = l.var(Use::Mut);
                        if l.ty == Ref(t.clone(), true) { return Some((vec![x], i)); }
                        (l.mutable && l.ty == **t).then(|| (if n == "self" { vec![x] } else { rope!["&mut ", x] }, i))
                    }).collect();
                    self.recent(&v)
                }
                _ => continue,
            };
            let Some((r, root)) = place else {
                for h in hid { self.scope[h as usize].hidden = false; }
                return None;
            };
            args[i] = Some(r);
            self.scope[root].hidden = true;
            hid.push(root);
        }
        let mut ok = true;
        for (i, (n, t)) in ps.iter().enumerate() {
            if args[i].is_some() { continue; }
            args[i] = if n == "self" { self.receiver(t) } else { self.value(t) };
            ok &= args[i].is_some();
            if !ok { break; }
        }
        for h in hid { self.scope[h].hidden = false; }
        if ok { args.into_iter().collect() } else { None }
    }
    fn receiver(&mut self, t: &Ty) -> Option<R> {
        let t = if let Ref(t, _) = t { t } else { t };
        let mut v: Vec<R> = vec![];
        let s = self.slices(Some(t), false);
        if let Some(s) = self.recent(&s) { v.push(self.index(&s)); }
        v.extend(self.scope.iter().filter(|l| !l.hidden && (l.ty == *t || matches!(&l.ty, Ref(u, _) if **u == *t))).map(|l| vec![l.var(Use::Read)]));
        self.recent(&v)
    }
    /// A call of a closure or fn pointer in a variable.
    fn local_call(&mut self, d: usize) -> Option<E> {
        let v: Vec<(P, Ty, Vec<Ty>)> = self.scope.iter().filter(|l| !l.hidden).filter_map(|l| match &l.ty {
            Clo(c, _) if c.ret == I64 => Some((l.var(Use::Read), l.ty.clone(), c.params.iter().map(|p| p.ty.clone()).collect())),
            FnPtr(a, r) if **r == I64 => Some((l.var(Use::Read), l.ty.clone(), a.clone())),
            _ => None,
        }).collect();
        let (f, t, ps) = self.recent(&v)?;
        if !self.afford(20) { return None; }
        let a: Option<Vec<R>> = ps.iter().map(|t| if *t == I64 { Some(self.stored(d - 1)) } else { self.value(t) }).collect();
        Some(E::new(rope![P::Value(vec![f], t, a?)], ATOM, STORED))
    }
}

/// How a closure is to be made.
#[derive(Clone, Copy)]
struct Want {
    /// Index into `Mix::place`.
    place: usize,
    /// Calls of it per call of what it is passed to.
    mult: u64,
    /// An i64 local that the body adds to, or a local whose fields it changes.
    target: Option<usize>,
    annotate: bool,
    /// Bound of an accumulator, which is the first parameter.
    acc: bool,
}
const WANT: Want = Want { place: 0, mult: 1, target: None, annotate: false, acc: false };

impl Gen {
    fn closure(&mut self, params: &[(Ty, &str)], ret: &Ty, w: Want) -> Option<Rc<Closure>> {
        if self.nest > 5 || self.mult * w.mult > 64 * 8 || !self.afford(w.mult * 6) { return None; }
        let saved: Vec<(bool, bool)> = self.scope.iter().map(|l| (l.frozen, l.hidden)).collect();
        for (i, l) in self.scope.iter_mut().enumerate() {
            l.frozen |= Some(i) != w.target;
            l.hidden |= w.place == 3 || Some(i) == w.target;
        }
        let n = self.scope.len();
        let mut ps = vec![];
        for (i, (t, hint)) in params.iter().enumerate() {
            let name = if hint.is_empty() { self.local_name() } else { self.unused(hint) };
            let mut pat = rope![P::Bind(name.clone())];
            let annotated = w.annotate || (w.place != 3 && !self.open && self.rng.pct(8));
            if *t == rf(I64) && self.rng.pct(55) {
                pat = rope!["&", pat];
                self.declare(&name, I64, false, STORED);
            } else {
                self.declare(&name, t.clone(), false, if w.acc && i == 0 { M as f64 } else { STORED });
            }
            ps.push(CloParam { pat, ty: t.clone(), annotated });
        }
        let out = std::mem::take(&mut self.out);
        let old = std::mem::replace(&mut self.ret, ret.clone());
        self.mult *= w.mult;
        self.nest += 1;
        let deep = std::mem::take(&mut self.deep);
        // Parameters should be used as well.
        let base = std::mem::replace(&mut self.base, n);
        let changing = params.iter().position(|p| matches!(p.0, Ref(_, true)));
        let changes = w.target.is_some() || changing.is_some();
        if self.rng.pct(if changes { 15 } else { 22 }) {
            for _ in 0..self.rng.range(1, 3) { self.plain(); }
        }
        if let Some(t) = w.target { self.change(t); }
        if let Some(i) = changing { self.change(n + i); }
        let body = if *ret == Unit {
            self.out.clone()
        } else if w.acc {
            // The new accumulator depends on the old one.
            let a = rope![self.scope[n].var(Use::Read)];
            self.scope[n].hidden = true;
            let k = self.rng.range(2, 50);
            let e = self.i64(2);
            let e = self.all_in(e, None);
            let e = if e.b < 1e15 { e } else { E::new(rope![e.at(MUL), " % 997"], MUL, 997.0) };
            rope![&self.out, if k < 20 { rope!["(", a, format!(" * {k} + "), e.at(MUL), format!(") % {M}")] } else { rope!["(", a, " + ", e.at(MUL), format!(") % {M}")] }]
        } else {
            let d = 1 + self.rng.below(2);
            let v = match ret {
                I64 => {
                    let mut e = self.i64(d);
                    // Rarely a constant, but then of a known type.
                    if e.r.len() == 1 && matches!(&e.r[0], P::S(_)) { e = self.atom(); }
                    Some(self.all_in(e, None).fit())
                }
                Bool => {
                    // Mostly a comparison of the parameter.
                    let e = self.all_in(E::new(vec![], ATOM, 0.0), None);
                    match e.r.first() {
                        Some(P::S(s)) => {
                            let mut a = rope![&s[3..]];
                            e.r[1..].to_vec().add(&mut a);
                            let b = if self.rng.pct(50) { self.lit() } else { self.atom() };
                            let op = self.rng.pick(&[" < ", " > ", " <= ", " >= ", " == ", " != "]);
                            let cast = matches!(a.last(), Some(P::S(s)) if s.ends_with(" as i64"));
                            Some(rope![if cast { rope!["(", a, ")"] } else { a }, op, b.at(ADD)])
                        }
                        _ => Some(self.cond(1)),
                    }
                }
                t => self.value(t),
            };
            self.base = n + params.len();
            if *ret != I64 { if let Some(v) = v.clone() { self.leave(ret, &v); } }
            let r = std::mem::take(&mut self.out);
            v.map(|v| rope![r, v]).unwrap_or_default()
        };
        (self.deep, self.base) = (deep, base);
        self.nest -= 1;
        self.mult /= w.mult;
        self.out = out;
        self.ret = old;
        self.scope.truncate(n);
        for (l, s) in self.scope.iter_mut().zip(saved) { (l.frozen, l.hidden) = s; }
        if body.is_empty() { return None; }
        let text = lines(&body);
        let body = if text > 0 || *ret == Unit { rope!["{\n", trim(body), "\n}"] } else { body };
        self.clos += 1;
        let mut c = Closure { id: self.clos, params: ps, ret: ret.clone(), show_ret: false, body, by_move: false, pointer: w.place == 3 };
        c.show_ret = text > 0 && *ret != Unit && self.rng.pct(if w.annotate { 60 } else { 10 });
        let caps = c.captures();
        c.by_move = w.place != 3 && w.target.is_none() && !caps.is_empty() && self.rng.pct(8)
            && caps.values().all(|(t, _)| !matches!(t, Ref(_, true) | Slice(_, true)));
        self.note(&c, w.place);
        Some(Rc::new(c))
    }
    fn note(&mut self, c: &Closure, place: usize) {
        let caps = c.captures();
        let m = &mut self.mix;
        m.place[place] += 1;
        m.captures[caps.len().min(4)] += 1;
        for (_, u) in caps.values() { m.modes[if c.by_move { 2 } else { *u as usize }] += 1; }
        m.params[c.params.len().min(3)] += 1;
        m.kinds[c.kind() as usize] += 1;
        m.annotated += c.params.iter().any(|p| p.annotated) as usize;
        m.blocks += (lines(&c.body) > 0) as usize;
        m.by_move += c.by_move as usize;
        m.inner += (self.nest > 0 && self.out.is_empty()) as usize;
    }
    /// Adds to `e` the locals of the innermost block that nothing has read so far, so that no result is lost.
    fn all_in(&mut self, e: E, but: Option<usize>) -> E {
        let mut seen = std::collections::BTreeMap::new();
        uses(&self.out, &mut seen);
        uses(&e.r, &mut seen);
        let mut e = e;
        for i in self.base..self.scope.len() {
            let l = self.scope[i].clone();
            if Some(i) == but || l.hidden || seen.get(&l.name).is_some_and(|u| u.1 == Use::Read) || l.name.starts_with("arg") { continue; }
            let x = rope![l.var(Use::Read)];
            let more = match &l.ty {
                I64 | Usize => self.number(x, &l.ty, l.b),
                Bool => self.number(x, &Bool, 1.0),
                Ref(t, false) => {
                    let ps = self.projs(t);
                    if ps.is_empty() { continue; }
                    let p = ps[self.rng.below(ps.len())].clone();
                    self.project(&x, true, t, &p)
                }
                t @ (Adt(_) | Arr(..)) => {
                    let (x, t) = match t { Arr(t, n) => (rope![x, format!("[{}]", n - 1)], (**t).clone()), t => (x, t.clone()) };
                    let ps = self.projs(&t);
                    if ps.is_empty() { continue; }
                    self.project(&x, false, &t, &ps[0])
                }
                _ => continue,
            };
            let more = if more.b > STORED { E::new(rope![more.fit()], MUL, M as f64) } else { more };
            e = E::new(rope![e.at(ADD), " + ", more.at(MUL)], ADD, e.b + more.b);
        }
        e
    }
    /// A statement that changes the local `i`, which may be hidden.
    fn change(&mut self, i: usize) {
        let was = std::mem::replace(&mut self.scope[i].hidden, true);
        let l = self.scope[i].clone();
        let x = rope![l.var(Use::Mut)];
        let e = self.i64(2);
        let n = e.r.clone();
        let e = self.all_in(e, Some(i));
        let more = e.r != n;
        let put = |x: R, e: E| {
            let e = if e.b < 1e15 { e } else { E::new(rope![e.at(MUL), " % 9973"], MUL, 9973.0) };
            rope![&x, " = (", &x, " + ", e.at(MUL), format!(") % {M};")]
        };
        let r = match &l.ty {
            Ref(t, true) if **t == I64 => put(rope!["*", x], e),
            I64 if self.rng.pct(60) && l.b > 1e17 => {
                let e = if e.b < 1e13 { e.r } else { e.fit() };
                rope![x, " += ", e, ";"]
            }
            I64 => put(x, e),
            t => {
                let a = match t { Adt(a) => *a, Ref(t, _) => match **t { Adt(a) => a, _ => unreachable!() }, _ => unreachable!("{t:?}") };
                let f = self.w.adts[a].fields.clone();
                let f: Vec<_> = f.into_iter().filter(|f| matches!(f.1, I64 | U8 | U32 | Bool)).collect();
                let (n, t) = f[if more { 0 } else { self.rng.below(f.len()) }].clone();
                let p = rope![x, ".", n.as_str()];
                if t == I64 { put(p, e) } else { let v = self.value(&t).unwrap(); rope![p, " = ", v, ";"] }
            }
        };
        self.line(r);
        self.scope[i].hidden = was;
    }

    /// Before the result `v`, which is no number: a use of what nothing has read.
    fn leave(&mut self, ret: &Ty, v: &R) {
        let k = self.rng.range(2, 900);
        let e = self.all_in(E::new(vec![], ATOM, 0.0), None);
        if e.r.is_empty() { return; }
        // Without the first ` + `.
        let P::S(s) = &e.r[0] else { unreachable!() };
        let mut r = rope![&s[3..]];
        e.r[1..].to_vec().add(&mut r);
        let mut seen = std::collections::BTreeMap::new();
        uses(v, &mut seen);
        if self.scope[self.base..].iter().all(|l| seen.contains_key(&l.name)) { return; }
        if let Some(other) = self.value(ret) { self.line(rope!["if (", r, format!(") % {k} == 1 {{\nreturn "), other, ";\n}"]); }
    }

    // ---- helpers with closures

    fn helper(&self, f: usize, targs: Vec<Ty>, args: Vec<R>) -> R {
        vec![P::Call(f, targs, args)]
    }
    /// Type arguments of the fn that is being generated.
    fn me(&self) -> Vec<Ty> {
        if self.open { vec![Param(0), Param(1)] } else { vec![] }
    }
    fn typ(&self, c: &Rc<Closure>) -> Ty {
        Clo(c.clone(), self.me())
    }
    /// A callable `(&elem) -> ret` as an argument: a new closure, one in a variable, or a fn item.
    fn callee(&mut self, elem: &Ty, ret: &Ty) -> Option<(Ty, R)> {
        let want = [rf(elem.clone())];
        if self.rng.pct(25) {
            let v: Vec<(Ty, R)> = self.scope.iter().filter(|l| !l.hidden).filter(|l| match &l.ty {
                Clo(c, _) => c.ret == *ret && c.params.len() == 1 && c.params[0].ty == want[0],
                Param(1) => *elem == Param(0) && *ret == I64,
                _ => false,
            }).map(|l| (l.ty.clone(), vec![l.var(Use::Read)])).collect();
            if let Some(v) = self.recent(&v) { return Some(v); }
            if let (Adt(a), I64) = (elem, ret) {
                let v: Vec<usize> = self.getters(*a).collect();
                if !v.is_empty() && self.rng.pct(60) {
                    self.mix.items += 1;
                    let f = self.rng.pick(&v);
                    return Some((Item(f), rope![P::Name(f)]));
                }
            }
        }
        let c = self.closure(&[(want[0].clone(), "")], ret, Want { mult: LEN, ..WANT })?;
        Some((self.typ(&c), rope![P::Clo(c)]))
    }
    /// A number made by a helper from a slice.
    fn reduce(&mut self, _d: usize) -> Option<E> {
        let v = self.slices(None, false);
        let s = self.recent(&v)?;
        if self.projs(&s.elem).is_empty() || self.mult > 8 { return None; }
        let t = s.elem.clone();
        let (r, b) = match self.rng.below(10) {
            0..=3 => {
                let (ft, f) = self.callee(&t, &I64)?;
                (self.helper(self.v.sum, vec![t, ft], vec![s.arg, f]), STORED * 10.0)
            }
            4..=5 => {
                let (ft, f) = self.callee(&t, &Bool)?;
                (self.helper(self.v.count, vec![t, ft], vec![s.arg, f]), 100.0)
            }
            6..=7 => {
                let c = self.closure(&[(I64, "acc"), (rf(t.clone()), "")], &I64, Want { mult: LEN, acc: true, ..WANT })?;
                let l = self.lit();
                (self.helper(self.v.fold, vec![t, I64, self.typ(&c)], vec![s.arg, rope![l.r, "i64"], rope![P::Clo(c)]]), M as f64)
            }
            _ => return self.chain(&s).map(|r| E::new(r, ATOM, STORED)),
        };
        Some(E::new(r, ATOM, b))
    }
    /// `find_index` or `max_by_key`, then methods of `Opt` down to a number.
    fn chain(&mut self, s: &Slc) -> Option<R> {
        let t = s.elem.clone();
        let top = self.rng.pct(50);
        let (mut r, mut has) = if top {
            let (ft, f) = self.callee(&t, &I64)?;
            (self.helper(self.v.top, vec![t.clone(), ft], vec![s.arg.clone(), f]), t)
        } else {
            let (ft, f) = self.callee(&t, &Bool)?;
            (self.helper(self.v.find, vec![t, ft], vec![s.arg.clone(), f]), Usize)
        };
        if self.rng.pct(25) {
            if let Some(c) = self.closure(&[(rf(has.clone()), "")], &Bool, WANT) {
                if has != Usize || top { r = self.helper(self.v.opt_filter, vec![has.clone(), self.typ(&c)], vec![r, rope![P::Clo(c)]]); }
            }
        }
        if has != I64 || self.rng.pct(50) {
            let then = self.rng.pct(20);
            let to = if then { opt(I64) } else { I64 };
            let c = self.closure(&[(has.clone(), "")], &to, WANT)?;
            if !then && self.rng.pct(30) {
                let l = self.lit();
                return Some(self.helper(self.v.opt_map_or, vec![has, I64, self.typ(&c)], vec![r, l.r, rope![P::Clo(c)]]));
            }
            r = self.helper(if then { self.v.opt_then } else { self.v.opt_map }, vec![has, I64, self.typ(&c)], vec![r, rope![P::Clo(c)]]);
            has = I64;
        }
        let c = self.closure(&[], &has, WANT)?;
        Some(self.helper(self.v.opt_or, vec![has, self.typ(&c)], vec![r, rope![P::Clo(c)]]))
    }
    fn targets(&self) -> Vec<usize> {
        self.scope.iter().enumerate().filter(|(_, l)| !l.hidden && !l.frozen && match &l.ty {
            I64 | Adt(_) => l.mutable,
            Ref(t, true) => matches!(**t, I64 | Adt(_)),
            _ => false,
        }).map(|x| x.0).collect()
    }
    /// A mutable local to change in a loop or closure.
    fn target(&mut self) -> usize {
        let v = self.targets();
        if !v.is_empty() && self.rng.pct(55) { return self.recent(&v).unwrap(); }
        let l = self.rng.range(0, 9);
        self.bind(rope![format!("{l}i64")], I64, true, 1e18)
    }

    // ---- statements

    fn plain(&mut self) {
        match self.rng.weighted(&[42.0, 12.0, 14.0, 9.0, 8.0, 9.0, 6.0]) {
            0 => {
                if self.rng.pct(80) {
                    let mut e = self.i64(2);
                    if e.r.len() == 1 && matches!(&e.r[0], P::S(_)) { e = self.atom(); }
                    if e.b > STORED * 100.0 { e = E::new(e.fit(), MUL, M as f64); }
                    let b = e.b.max(M as f64);
                    self.bind(e.r, I64, false, b);
                } else {
                    let adts: Vec<Ty> = self.adts.iter().map(|a| Adt(*a)).chain([Usize, Bool]).collect();
                    let t = self.recent(&adts).unwrap();
                    let m = matches!(t, Adt(_)) && self.rng.pct(60);
                    if let Some(v) = self.value(&t) { self.bind(v, t, m, 1e6); }
                }
            }
            1 if !matches!(self.ret, Unit) => {
                let c = self.cond(1);
                let ret = self.ret.clone();
                if let Some(v) = self.value(&ret) { self.line(rope!["if ", c, " {\nreturn ", v, ";\n}"]); }
            }
            2 => {
                let t = self.target();
                if self.scope[t].ty == I64 && self.scope[t].hidden { return; }
                let c = self.cond(1);
                self.line(rope!["if ", c, " {"]);
                self.block(1, |g| { if g.rng.pct(35) { g.plain(); } g.change(t); });
                if self.rng.pct(40) {
                    self.line(rope!["} else {"]);
                    self.block(1, |g| g.change(t));
                }
                self.line(rope!["}"]);
            }
            3 if self.nest < 3 && self.mult < 9 => {
                let v = self.slices(None, false);
                let Some(s) = self.recent(&v) else { return };
                let ps = self.projs(&s.elem);
                if ps.is_empty() { return; }
                // The slice must not be what the loop changes.
                let t = self.target();
                if t == s.root || !self.afford(LEN * 5) { return; }
                let i = self.unused("i");
                self.line(rope!["for ", P::Bind(i.clone()), " in 0..", &s.base, ".len() {"]);
                self.block(LEN, |g| {
                    g.declare(&i, Usize, false, 8.0);
                    let p = ps[g.rng.below(ps.len())].clone();
                    let x = rope![&s.base, "[", P::V(i.clone(), Usize, Use::Read), "]"];
                    let e = g.project(&x, false, &s.elem, &p);
                    g.bind(e.r, I64, false, STORED);
                    if g.rng.pct(30) { g.plain(); }
                    g.change(t);
                });
                self.line(rope!["}"]);
            }
            4 => {
                let e = self.i64(1);
                let n = self.rng.range(2, 5);
                let mut r = rope!["match ", e.at(ADD), " & 7 {\n"];
                for i in 0..n {
                    let v = self.stored(1);
                    rope![format!("{i} => "), v, ",\n"].add(&mut r);
                }
                let v = self.i64(1);
                let v = if v.r.len() == 1 && matches!(&v.r[0], P::S(_)) { self.atom().fit() } else { v.fit() };
                self.bind(rope![r, "_ => ", v, ",\n}"], I64, false, STORED);
            }
            5 => {
                let t = self.targets();
                if let Some(t) = self.recent(&t) { self.change(t); }
            }
            _ => self.mutating_call(),
        }
    }
    fn mutating_call(&mut self) {
        let v: Vec<usize> = self.vis.iter().copied().filter(|f| self.w.funcs[*f].params.iter().any(|p| matches!(p.1, Ref(_, true) | Slice(_, true)))).collect();
        let Some(f) = self.recent(&v) else { return };
        if !self.afford(self.w.funcs[f].cost + 5) { return; }
        if let Some(a) = self.args(f) {
            let r = rope![P::Call(f, vec![], a)];
            match self.w.funcs[f].ret.clone() {
                I64 => { self.bind(r, I64, false, STORED); }
                _ => self.line(rope![r, ";"]),
            }
        }
    }
    /// A statement built around closures.
    fn closing(&mut self) {
        let shared = self.slices(None, false);
        let shared: Vec<Slc> = shared.into_iter().filter(|s| !self.projs(&s.elem).is_empty()).collect();
        let s = self.recent(&shared);
        match (self.rng.weighted(&[24.0, 11.0, 12.0, 9.0, 6.0, 6.0, 7.0, 5.0, 5.0, 4.0, 4.0, 3.0, 4.0]), s) {
            (0, _) => { if let Some(e) = self.reduce(2) { let b = e.b; self.bind(e.r, I64, false, b); } }
            // Callbacks that change a variable outside.
            (1, Some(s)) => {
                let t = self.target();
                if t == s.root { return; }
                let at = self.rng.pct(35);
                let mut ps = vec![(rf(s.elem.clone()), "")];
                if at { ps.insert(0, (Usize, "i")); }
                let Some(c) = self.closure(&ps, &Unit, Want { mult: LEN, target: Some(t), ..WANT }) else { return };
                let r = self.helper(if at { self.v.each_at } else { self.v.each }, vec![s.elem, self.typ(&c)], vec![s.arg, rope![P::Clo(c)]]);
                self.line(rope![r, ";"]);
            }
            // A closure in a variable. What it borrows stays as it is.
            (2, s) => {
                let mut ps = vec![];
                if let Some(s) = s { if self.rng.pct(60) { ps.push((rf(s.elem), "")); } }
                if ps.is_empty() || self.rng.pct(30) { ps.push((I64, "")); }
                let ret = if self.rng.pct(75) { I64 } else { Bool };
                let Some(c) = self.closure(&ps, &ret, Want { place: 1, mult: 2, annotate: true, ..WANT }) else { return };
                for n in c.captures().keys() {
                    if let Some(l) = self.scope.iter_mut().find(|l| l.name == *n) { l.frozen = true; }
                }
                let t = self.typ(&c);
                self.bind(rope![P::Clo(c)], t, false, 0.0);
                let l = self.scope.last().unwrap().clone();
                for _ in 0..self.rng.range(1, 2) {
                    self.deep += 1;
                    let a: Option<Vec<R>> = ps.iter().map(|p| self.value(&p.0)).collect();
                    self.deep -= 1;
                    let call = rope![P::Value(vec![l.var(Use::Read)], l.ty.clone(), a.unwrap())];
                    let r = if ret == Bool {
                        let (v, o) = (self.stored(1), self.atom().fit());
                        rope!["if ", call, " { ", v, " } else { ", o, " }"]
                    } else {
                        call
                    };
                    self.bind(r, I64, false, STORED);
                }
            }
            (3, Some(s)) => { if let Some(r) = self.chain(&s) { self.bind(r, I64, false, STORED); } }
            // A sorted copy.
            (4, Some(s)) => {
                let t = s.elem.clone();
                let n = self.rng.range(3, 6) as usize;
                let first = self.index(&s);
                let Some((ft, f)) = self.callee(&t, &Bool) else { return };
                let o = self.bind(rope!["[", first, format!("; {n}]")], Arr(Box::new(t.clone()), n), true, 0.0);
                let out = rope!["&mut ", self.scope[o].var(Use::Mut)];
                let r = self.helper(self.v.keep_into, vec![t.clone(), ft], vec![s.arg, out.clone(), f]);
                self.line(rope![r, ";"]);
                let ps = self.projs(&t);
                let p = ps[self.rng.below(ps.len())].clone();
                let (a, b) = (self.unused("a"), self.unused("b"));
                let rt = rf(t.clone());
                let [x, y] = [&a, &b].map(|n| self.project(&vec![P::V(n.clone(), rt.clone(), Use::Read)], true, &t, &p));
                let op = self.rng.pick(&[" < ", " > "]);
                let m = self.rng.range(5, 100);
                let body = if self.rng.pct(70) { rope![x.at(UNARY), op, y.at(UNARY)] } else { rope![x.at(MUL), format!(" % {m}{op}"), y.at(MUL), format!(" % {m}")] };
                self.clos += 1;
                let params = [a, b].map(|n| CloParam { pat: vec![P::Bind(n)], ty: rt.clone(), annotated: false }).into();
                let c = Rc::new(Closure { id: self.clos, params, ret: Bool, show_ret: false, body, by_move: false, pointer: false });
                self.note(&c, 0);
                let r = self.helper(self.v.sort, vec![t, self.typ(&c)], vec![out, rope![P::Clo(c)]]);
                self.line(rope![r, ";"]);
            }
            // In place.
            (5, _) => {
                let v = self.slices(None, true);
                let v: Vec<Slc> = v.into_iter().filter(|s| matches!(s.elem, I64 | Adt(_))).collect();
                let Some(s) = self.recent(&v) else { return };
                self.scope[s.root].hidden = true;
                let c = self.closure(&[(Ref(Box::new(s.elem.clone()), true), "")], &Unit, Want { mult: LEN, ..WANT });
                self.scope[s.root].hidden = false;
                let Some(c) = c else { return };
                let r = self.helper(self.v.update, vec![s.elem, self.typ(&c)], vec![s.arg, rope![P::Clo(c)]]);
                self.line(rope![r, ";"]);
            }
            (6, Some(s)) => {
                let n = self.rng.range(3, 8) as usize;
                let (ft, f) = match self.callee(&s.elem, &I64) { Some(x) => x, None => return };
                let o = self.bind(rope![format!("[0i64; {n}]")], Arr(Box::new(I64), n), true, 0.0);
                let out = rope!["&mut ", self.scope[o].var(Use::Mut)];
                let r = self.helper(self.v.map_into, vec![s.elem, I64, ft], vec![s.arg, out, f]);
                if self.rng.pct(40) { self.bind(r, Usize, false, 8.0); } else { self.line(rope![r, ";"]); }
            }
            (7, _) => {
                let v = self.stored(1);
                let Some(c) = self.closure(&[(I64, "")], &I64, WANT) else { return };
                let v = if v.len() == 1 && matches!(&v[0], P::S(_)) { self.atom().fit() } else { v };
                let r = self.helper(self.v.with, vec![I64, I64, self.typ(&c)], vec![v, rope![P::Clo(c)]]);
                self.bind(r, I64, false, STORED);
            }
            // A struct with a callable field, as a builder.
            (8, _) => {
                let v: Vec<usize> = (0..self.w.holders.len()).filter(|h| self.w.holders[*h].module == self.module).collect();
                let Some(h) = self.recent(&v) else { return };
                let f = |g: &Gen, n: &str| g.w.funcs.iter().position(|f| f.owner == Owner::Holder(h) && f.name == n).unwrap();
                let (new, limit, run) = (f(self, "new"), f(self, "with_limit"), f(self, "run"));
                let Bound::Call(_, a, _, _) = &self.w.funcs[new].tparams[0].bound else { unreachable!() };
                let ps: Vec<(Ty, &str)> = a.iter().map(|t| (t.clone(), "")).collect();
                let Slice(e, _) = self.w.funcs[run].params[1].1.clone() else { unreachable!() };
                let Some(over) = self.value(&slice((*e).clone())) else { return };
                let Some(c) = self.closure(&ps, &I64, Want { place: 2, mult: LEN, ..WANT }) else { return };
                let t = vec![self.typ(&c)];
                let l = self.stored(1);
                let mut r = self.helper(new, t.clone(), vec![rope![P::Clo(c)], l]);
                if self.rng.pct(60) { let n = self.rng.range(2, 9); r = self.helper(limit, t.clone(), vec![r, rope![n.to_string()]]); }
                let r = self.helper(run, t, vec![r, over]);
                self.bind(r, I64, false, STORED);
            }
            // A table of fn pointers.
            (9, _) => {
                let two = self.rng.pct(60);
                let sig = FnPtr(vec![I64; 1 + two as usize], Box::new(I64));
                let n = self.rng.range(2, 5) as usize;
                let v: Option<Vec<R>> = (0..n).map(|_| self.value(&sig)).collect();
                let Some(v) = v else { return };
                let name = self.local_name();
                let mut r = rope!["let ", P::Bind(name.clone()), format!(": [fn({}) -> i64; {n}] = [\n", if two { "i64, i64" } else { "i64" })];
                for x in v { rope![x, ",\n"].add(&mut r); }
                self.line(rope![r, "];"]);
                let at = self.value(&Usize).unwrap();
                let args = (0..1 + two as usize).map(|_| self.stored(1)).collect();
                let t = Arr(Box::new(sig.clone()), n);
                let x = rope![P::V(name.clone(), t.clone(), Use::Read), "[(", at, format!(") % {n}]")];
                self.bind(rope![P::Value(x, sig, args)], I64, false, STORED);
            }
            // Uses up what it captures.
            (10, _) => {
                let (a, b, x) = (self.stored(1), self.stored(1), self.stored(1));
                let t = self.v.buf;
                let l = self.bind(rope![P::Call(self.v.buf_new, vec![], vec![a])], Adt(t), true, 0.0);
                let l = self.scope.remove(l);
                self.line(rope![P::Call(self.v.buf_push, vec![], vec![vec![l.var(Use::Mut)], b]), ";"]);
                let x = if x.len() == 1 && matches!(&x[0], P::S(_)) { self.atom().fit() } else { x };
                let n = self.unused("value");
                let done = P::Call(self.v.buf_done, vec![], vec![vec![l.var(Use::Move)]]);
                let k = self.rng.range(2, 90);
                self.clos += 1;
                let params = vec![CloParam { pat: vec![P::Bind(n.clone())], ty: I64, annotated: false }];
                let body = rope![P::V(n, I64, Use::Read), " - ", done, format!(" % {k}")];
                let c = Rc::new(Closure { id: self.clos, params, ret: I64, show_ret: false, body, by_move: self.rng.pct(50), pointer: false });
                self.note(&c, 0);
                let r = self.helper(self.v.with, vec![I64, I64, self.typ(&c)], vec![x, rope![P::Clo(c)]]);
                self.bind(r, I64, false, STORED * 2.0);
            }
            // A closure with a state of its own.
            (11, _) => {
                let n = self.rng.range(3, 6) as usize;
                let seed = self.atom().fit();
                let s = self.bind(seed, I64, true, STORED);
                let l = self.scope[s].clone();
                let o = self.bind(rope![format!("[0i64; {n}]")], Arr(Box::new(I64), n), true, 0.0);
                let (k, d) = (self.rng.range(3, 99), self.rng.range(1, 99));
                self.clos += 1;
                let (x, y) = (l.var(Use::Mut), l.var(Use::Read));
                let body = rope!["{\n", x, " = (", y.clone(), format!(" * {k} + {d}) % {M};\n"), y, "\n}"];
                let c = Rc::new(Closure { id: self.clos, params: vec![], ret: I64, show_ret: false, body, by_move: true, pointer: false });
                self.note(&c, 0);
                let out = rope!["&mut ", self.scope[o].var(Use::Mut)];
                let r = self.helper(self.v.fill, vec![I64, self.typ(&c)], vec![out, rope![P::Clo(c)]]);
                self.line(rope![r, ";"]);
            }
            (12, Some(s)) => {
                let others: Vec<Slc> = self.slices(None, false).into_iter().filter(|o| !self.projs(&o.elem).is_empty()).collect();
                let Some(o) = self.recent(&others) else { return };
                let t = self.target();
                if t == s.root || t == o.root { return; }
                let ps = [(rf(s.elem.clone()), ""), (rf(o.elem.clone()), "")];
                let Some(c) = self.closure(&ps, &Unit, Want { mult: LEN, target: Some(t), ..WANT }) else { return };
                let r = self.helper(self.v.zip, vec![s.elem, o.elem, self.typ(&c)], vec![s.arg, o.arg, rope![P::Clo(c)]]);
                self.line(rope![r, ";"]);
            }
            _ => {
                let t = self.target();
                let n = self.rng.range(2, 8);
                let Some(c) = self.closure(&[(Usize, "i")], &Unit, Want { mult: LEN, target: Some(t), ..WANT }) else { return };
                let r = self.helper(self.v.times, vec![self.typ(&c)], vec![rope![n.to_string()], rope![P::Clo(c)]]);
                self.line(rope![r, ";"]);
            }
        }
    }

    // ---- fns

    fn body(&mut self, params: &[(String, Ty, bool)], ret: &Ty, share: usize) -> (R, u64) {
        self.scope.clear();
        self.taken = params.iter().map(|p| p.0.clone()).chain(["value", "self"].map(String::from)).collect();
        (self.mult, self.cost, self.nest, self.deep, self.ret) = (1, 5, 0, 0, ret.clone());
        self.base = params.len();
        self.out.clear();
        for (n, t, _) in params { self.declare(n, t.clone(), false, STORED); }
        const LINES: &[(f64, f64)] = &[(0.0, 1.0), (0.1, 1.0), (0.25, 1.2), (0.5, 4.0), (0.75, 9.0), (0.9, 22.0), (0.95, 36.0), (1.0, 60.0)];
        let want = self.rng.quantile(LINES) as usize;
        let mut tries = 0;
        while lines(&self.out) + 1 < want && tries < 2 * want + 5 {
            tries += 1;
            if self.rng.pct(share) { self.closing() } else { self.plain() }
        }
        if let Some(i) = params.iter().position(|p| matches!(&p.1, Ref(_, true))) {
            if !self.scope[i].frozen { self.change(i); }
        }
        if let Some(Slc { arg, elem, .. }) = self.slices(None, true).into_iter().find(|s| s.root < params.len() && matches!(self.scope[s.root].ty, Slice(..))) {
            if let Some(c) = self.closure(&[(Ref(Box::new(elem.clone()), true), "")], &Unit, Want { mult: LEN, ..WANT }) {
                // The closure must not read the slice.
                let P::V(n, ..) = &arg[0] else { unreachable!() };
                if !c.captures().contains_key(n) {
                    let r = self.helper(self.v.update, vec![elem, self.typ(&c)], vec![arg, rope![P::Clo(c)]]);
                    self.line(rope![r, ";"]);
                }
            }
        }
        let r = match ret {
            Unit => rope![],
            I64 => {
                let e = if want > 3 || !self.rng.pct(share) { None } else { self.reduce(2) };
                let e = match e { Some(e) => e, None => self.i64(2) };
                self.all_in(e, None).fit()
            }
            Bool if self.rng.pct(share) => self.predicate().unwrap_or_default(),
            t => self.value(t).unwrap_or_default(),
        };
        let r = if r.is_empty() && *ret != Unit { self.value(ret).unwrap() } else { r };
        if !matches!(ret, Unit | I64) { self.leave(ret, &r); }
        self.put(r);
        let b = std::mem::take(&mut self.out);
        let b = if b.is_empty() { rope!["let _ = 0;"] } else { b };
        (trim(b), self.cost)
    }
    fn predicate(&mut self) -> Option<R> {
        let v: Vec<Slc> = self.slices(None, false).into_iter().filter(|s| !self.projs(&s.elem).is_empty()).collect();
        let s = self.recent(&v)?;
        let (ft, f) = self.callee(&s.elem, &Bool)?;
        let h = if self.rng.pct(50) { self.v.any } else { self.v.all };
        Some(self.helper(h, vec![s.elem, ft], vec![s.arg, f]))
    }
    fn param_type(&mut self) -> Ty {
        let adts = self.adts.clone();
        let a = Adt(self.recent(&adts).unwrap());
        match self.rng.weighted(&[33.0, 16.0, 22.0, 9.0, 6.0, 3.0, 5.0, 4.0, 2.0]) {
            0 => I64,
            1 => rf(a),
            2 => slice(a),
            3 => slice(I64),
            4 => Usize,
            5 => Bool,
            6 => Ref(Box::new(a), true),
            7 => Slice(Box::new(I64), true),
            _ => FnPtr(vec![I64], Box::new(I64)),
        }
    }
    fn func(&mut self, local: &[usize]) -> usize {
        let owner = if self.rng.pct(70) { Owner::Adt(self.rng.pick(local)) } else { Owner::None };
        let mut params = vec![];
        if let Owner::Adt(a) = owner {
            match self.rng.weighted(&[62.0, 24.0, 7.0, 7.0]) {
                0 => params.push(("self".to_string(), rf(Adt(a)), false)),
                1 => params.push(("self".into(), Ref(Box::new(Adt(a)), true), false)),
                2 => params.push(("self".into(), Adt(a), false)),
                _ => {}
            }
        }
        let n = self.rng.weighted(&[if params.is_empty() { 0.0 } else { 30.0 }, 40.0, 22.0, 6.0, 2.0]);
        self.taken = HashSet::from(["value".to_string()]);
        for _ in 0..n {
            let t = self.param_type();
            let name = self.local_name();
            params.push((name, t, false));
        }
        let changes = params.iter().any(|p| matches!(p.1, Ref(_, true) | Slice(_, true)));
        let adts = self.adts.clone();
        let ret = match self.rng.weighted(&[66.0, 12.0, 5.0, 10.0, if changes { 40.0 } else { 0.0 }]) {
            0 => I64,
            1 => Bool,
            2 => Usize,
            3 => Adt(self.recent(&adts).unwrap()),
            _ => Unit,
        };
        let (body, cost) = self.body(&params, &ret, 24);
        let name = self.fresh(names::fn_name);
        self.w.funcs.push(Func { name, module: self.module, owner, doc: String::new(), tparams: vec![], params, ret, body, wher: false, cost });
        self.w.funcs.len() - 1
    }
    fn generic_fn(&mut self) -> usize {
        self.open = true;
        let mut params = vec![("items".to_string(), slice(Param(0)), false), ("num".to_string(), Param(1), false)];
        self.taken = HashSet::from(["items", "num", "value"].map(String::from));
        for _ in 0..self.rng.below(3) { let n = self.local_name(); params.push((n, I64, false)); }
        let (body, cost) = self.body(&params, &I64, 50);
        self.open = false;
        let name = self.fresh(names::fn_name);
        let tparams = vec![TParam { name: "T", bound: Bound::Copy }, TParam { name: "F", bound: Bound::Call(Kind::Fn, vec![rf(Param(0))], I64, true) }];
        let wher = self.rng.pct(35);
        self.w.funcs.push(Func { name, module: self.module, owner: Owner::None, doc: String::new(), tparams, params, ret: I64, body, wher, cost });
        self.w.funcs.len() - 1
    }
    fn adt(&mut self) -> usize {
        let name = self.fresh(names::type_name);
        let mut seen = HashSet::from(["self".to_string()]);
        let mut fields: Vec<(String, Ty)> = vec![];
        for i in 0..self.rng.range(2, 7) {
            let n = self.rng.pick(names::NOUNS).to_string();
            if !seen.insert(n.clone()) { continue; }
            let t = if i == 0 { I64 } else { [I64, U32, U8, Usize, Bool, Arr(Box::new(I64), 4)][self.rng.weighted(&[40.0, 15.0, 10.0, 12.0, 11.0, 12.0])].clone() };
            fields.push((n, t));
        }
        self.w.adts.push(AdtDef { name, module: self.module, fields: fields.clone(), copy: true });
        let a = self.w.adts.len() - 1;
        let mut lit = rope![P::Adt(a), " {\n"];
        let mut sum = String::new();
        for (i, (n, t)) in fields.iter().enumerate() {
            let k = self.rng.range(3, 200);
            let v = match t {
                I64 => format!("seed * {k} % {M}"),
                U32 => format!("(seed + {k} & 0xffff) as u32"),
                U8 => format!("(seed * {k} & 127) as u8"),
                Usize => format!("(seed + {k} & 7) as usize"),
                Bool => format!("(seed & {}) == 0", k & 7),
                _ => format!("[seed % {k}, {k}, seed & {k}, 1]"),
            };
            format!("{n}: {v},\n").add(&mut lit);
            let x = match t { I64 => format!("self.{n}"), Arr(..) => format!("self.{n}[0] + self.{n}[3]"), _ => format!("self.{n} as i64") };
            sum += &if i == 0 { format!("let mut total = {x};\n") } else { format!("total = (total * 31 + {x}) % {M};\n") };
        }
        "}".add(&mut lit);
        let me = rf(Adt(a));
        for (name, params, ret, body) in [("sample", vec![("seed".to_string(), I64, false)], Adt(a), lit), ("digest", vec![("self".to_string(), me, false)], I64, rope![sum, "total"])] {
            self.w.funcs.push(Func { name: name.into(), module: self.module, owner: Owner::Adt(a), doc: String::new(), tparams: vec![], params, ret, body, wher: false, cost: 20 });
        }
        a
    }
    fn holder(&mut self) {
        let name = self.fresh(names::type_name);
        let (field, limit, bias) = (self.rng.pick(&["check", "score", "visit", "apply"]), self.rng.pick(&["limit", "depth", "count"]), self.rng.pick(&["bias", "start", "offset"]));
        self.w.holders.push(HolderDef { name: name.clone(), module: self.module, field: field.into(), limit: limit.into(), bias: bias.into() });
        let h = self.w.holders.len() - 1;
        let adts = self.adts.clone();
        let elem = Adt(self.recent(&adts).unwrap());
        let me = || Holder(h, Box::new(Param(0)));
        let k = self.rng.range(4, 30);
        let call = P::Value(rope!["self.", field], Param(0), vec![rope!["&items[i]"], rope!["total"]]);
        let run = rope![format!("let mut total = self.{bias};\nlet mut i = 0;\nwhile i < items.len() && i < self.{limit} {{\ntotal = (total + "), call, format!(") % {M};\ni += 1;\n}}\ntotal")];
        for (name, params, ret, body) in [
            ("new", vec![(field.to_string(), Param(0), false), (bias.to_string(), I64, false)], me(), rope![format!("Self {{ {field}, {limit}: {k}, {bias} }}")]),
            ("with_limit", vec![("self".into(), me(), false), (limit.to_string(), Usize, false)], me(), rope![format!("Self {{ {limit}, ..self }}")]),
            ("run", vec![("self".into(), rf(me()), false), ("items".into(), slice(elem.clone()), false)], I64, run),
        ] {
            let tparams = vec![TParam { name: "F", bound: Bound::Call(Kind::Fn, vec![rf(elem.clone()), I64], I64, false) }];
            self.w.funcs.push(Func { name: name.into(), module: self.module, owner: Owner::Holder(h), doc: String::new(), tparams, params, ret, body, wher: false, cost: 10 });
        }
    }

    // ---- modules

    fn module(&mut self, want: usize) -> (usize, Vec<usize>) {
        let name = self.fresh(names::mod_name);
        self.w.mods.push(name);
        self.module = self.w.mods.len() - 1;
        let first = self.w.funcs.len();
        let from = self.adts.len();
        // Fns of a few modules before this one can be called.
        let keep = self.vis.len().saturating_sub(60);
        self.vis.drain(..keep);
        for _ in 0..(want / 110).max(1) + 1 { let a = self.adt(); self.adts.push(a); }
        let local = self.adts[from..].to_vec();
        for _ in 0..(want / 250).max(1) { self.holder(); }
        let mut n = 0;
        let size = |f: &Func| lines(&f.body) + 3 + (f.wher as usize) * 4;
        for f in &self.w.funcs[first..] { n += size(f); }
        n += local.iter().map(|a| self.w.adts[*a].fields.len() + 3).sum::<usize>();
        let mut order = vec![];
        while n < want {
            let f = if self.rng.pct(8) { let f = self.generic_fn(); self.generic.push(f); f } else { let f = self.func(&local); self.vis.push(f); f };
            n += size(&self.w.funcs[f]);
            order.push(f);
        }
        for f in first..self.w.funcs.len() { self.w.funcs[f].doc = self.doc(); }
        (n, order)
    }
    /// Fns that call each fn of the module and return a number made of all results.
    fn drive(&mut self, fns: &[usize], cfg: &Cfg) -> usize {
        let mut names = vec![];
        for (k, part) in fns.chunks(12).enumerate() {
            let mut r = rope!["let mut acc = seed;\n"];
            for (i, &f) in part.iter().enumerate() {
                let generic = !self.w.funcs[f].tparams.is_empty();
                let ps: Vec<Ty> = self.w.funcs[f].params.iter().map(|p| p.1.clone()).collect();
                let ret = self.w.funcs[f].ret.clone();
                for u in 0..if generic { cfg.uses } else { 1 } {
                    let kind = self.v.kinds[u % cfg.instances];
                    let mut after = rope![];
                    let mut args = vec![];
                    for (j, t) in ps.iter().enumerate() {
                        let d = i * 7 + j * 3 + u + 1;
                        let record = |g: &Gen, a: usize, d: usize| rope![P::Call(g.sample(a), vec![], vec![rope![format!("acc & 255 + {d}")]])];
                        let place = format!("arg{i}_{j}");
                        args.push(match t {
                            I64 => rope![format!("acc % {}", 50 + d)],
                            Usize => rope![format!("{}", d % 8)],
                            Bool => rope![format!("(acc & {d}) == 0")],
                            Adt(a) => record(self, *a, d),
                            Ref(t, false) => {
                                let Adt(a) = **t else { unreachable!() };
                                rope![if j == 0 && self.w.funcs[f].params[0].0 == "self" { "" } else { "&" }, record(self, a, d)]
                            }
                            Ref(t, true) => {
                                let Adt(a) = **t else { unreachable!() };
                                rope![format!("let mut {place} = "), record(self, a, d), ";\n"].add(&mut r);
                                let dig = self.w.funcs.iter().position(|f| f.owner == Owner::Adt(a) && f.name == "digest").unwrap();
                                rope!["acc = (acc * 3 + ", P::Call(dig, vec![], vec![rope![place.clone()]]), format!(") % {M};\n")].add(&mut after);
                                if j == 0 && self.w.funcs[f].params[0].0 == "self" { rope![place] } else { rope!["&mut ", place] }
                            }
                            Slice(t, false) => {
                                let a = match **t { Adt(a) => a, Param(0) => kind.0, _ => { args.push(rope![format!("&[acc & 63, {d}, acc % 7, {}, 5]", d * 3)]); continue } };
                                rope!["&[", record(self, a, d), ", ", record(self, a, d + 1), ", ", record(self, a, d * 2), "]"]
                            }
                            Slice(_, true) => {
                                format!("let mut {place} = [acc & 63, {d}, 7, 1];\n").add(&mut r);
                                format!("acc = (acc * 5 + {place}[0] + {place}[3]) % {M};\n").add(&mut after);
                                rope![format!("&mut {place}")]
                            }
                            FnPtr(..) => {
                                self.scope.clear();
                                self.taken.clear();
                                (self.mult, self.cost, self.nest) = (1, 0, 0);
                                self.value(t).unwrap()
                            }
                            Param(1) => rope![P::Name(kind.2)],
                            _ => unreachable!("{t:?}"),
                        });
                    }
                    let c = P::Call(f, if generic { vec![Adt(kind.0), Item(kind.2)] } else { vec![] }, args);
                    match &ret {
                        Unit => rope![c, ";\n"].add(&mut r),
                        Adt(a) => {
                            let dig = self.w.funcs.iter().position(|f| f.owner == Owner::Adt(*a) && f.name == "digest").unwrap();
                            rope!["acc = (acc * 31 + ", P::Call(dig, vec![], vec![vec![c]]), format!(") % {M};\n")].add(&mut r);
                        }
                        t => rope!["acc = (acc * 31 + ", c, if *t == I64 { "" } else { " as i64" }, format!(") % {M};\n")].add(&mut r),
                    }
                    after.add(&mut r);
                }
            }
            "acc".add(&mut r);
            let name = format!("drive_{}_{k}", self.module);
            self.w.funcs.push(Func { name: name.clone(), module: self.module, owner: Owner::None, doc: String::new(), tparams: vec![], params: vec![("seed".into(), I64, false)], ret: I64, body: r, wher: false, cost: 0 });
            names.push(name);
        }
        let body = rope!["let mut acc = seed;\n", names.iter().map(|n| format!("acc = {n}(acc);\n")).collect::<String>(), "acc"];
        self.w.funcs.push(Func { name: format!("drive_{}", self.module), module: self.module, owner: Owner::None, doc: String::new(), tparams: vec![], params: vec![("seed".into(), I64, false)], ret: I64, body, wher: false, cost: 0 });
        self.module
    }
}

fn trim(mut r: R) -> R {
    if let Some(P::S(s)) = r.last_mut() { while s.ends_with('\n') { s.pop(); } }
    r
}

/// The program, and what its closures are like.
pub fn program(cfg: &Cfg) -> (String, String) {
    let mut g = Gen::new(cfg);
    let mut n = 0;
    let mut mods = vec![];
    const MOD: &[(f64, f64)] = &[(0.0, 30.0), (0.1, 60.0), (0.5, 180.0), (0.75, 330.0), (0.9, 700.0), (1.0, 1500.0)];
    while n < cfg.lines {
        let want = (g.rng.quantile(MOD) as usize).min(cfg.lines - n).max(12);
        let (got, fns) = g.module(want);
        n += got;
        mods.push((g.module, fns));
    }
    let mix = report(&g, n);
    let mut root = String::from("extern \"C\" {\nfn putchar(c: i32) -> i32;\n}\nfn show(n: i64) {\nif n >= 10 {\nshow(n / 10);\n}\nunsafe {\nputchar((n % 10) as i32 + 48);\n}\n}\n\
        fn hide(n: i64) -> i64 {\nn\n}\nfn report(n: i64) {\nshow(if n < 0 { 1000000 - n } else { n });\nunsafe {\nputchar(10);\n}\n}\nfn main() {\nlet mut acc = hide(1);\n");
    for i in 0..MAX_INSTANCES { root += &format!("acc = (acc * 7 + kinds::Kind{i}::make(acc).num()) % {M};\n"); }
    root += "report(acc);\n";
    for (m, fns) in mods {
        g.module = m;
        g.drive(&fns, cfg);
        root += &format!("acc = {}::drive_{m}(acc);\nreport(acc);\n", g.w.mods[m]);
    }
    root += "}\n";
    (Printer::new(&g.w, cfg.handwritten).program(&root), mix)
}

fn report(g: &Gen, n: usize) -> String {
    let m = &g.mix;
    let all: usize = m.place.iter().sum();
    let own = g.w.funcs.iter().filter(|f| f.module > 2).count();
    let pc = |v: &[usize], names: &[&str]| {
        let t = v.iter().sum::<usize>().max(1);
        v.iter().zip(names).map(|(n, s)| format!("{s} {:.0}%", 100.0 * *n as f64 / t as f64)).collect::<Vec<_>>().join(", ")
    };
    let one = |n: usize| format!("{:.0}%", 100.0 * n as f64 / all.max(1) as f64);
    format!(
        "without drivers, combi and kinds: {n} code lines, {own} fns, {} generic; {all} closures, {:.0} per kLOC\n\
         places: {}\ncaptured variables: {}\ncaptures: {}\nparameters: {}\nkinds: {}\n\
         blocks {}, annotated parameters {}, move {}; fn items as values: {}\n",
        g.generic.len(), 1000.0 * all as f64 / n.max(1) as f64,
        pc(&m.place, &["argument", "variable", "field", "fn pointer"]), pc(&m.captures, &["0", "1", "2", "3", "4+"]),
        pc(&m.modes, &["shared", "unique", "by value"]), pc(&m.params, &["0", "1", "2", "3+"]), pc(&m.kinds, &["Fn", "FnMut", "FnOnce"]),
        one(m.blocks), one(m.annotated), one(m.by_move), m.items,
    )
}
