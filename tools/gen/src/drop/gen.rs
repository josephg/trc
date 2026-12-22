//! Types, fns and drivers of the `drop` profile. Every statement is written in both forms at once.
use super::{Cfg, MAX_INSTANCES};
use crate::names;
use crate::rng::Rng;
use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

const M: i64 = 1_000_003;
/// Dynamic cost allowed per fn; bounds the run time of the program.
const MAX_COST: u64 = 3000;
/// Numbers in fields, parameters and results stay below this.
const STORED: f64 = 4e9;

#[derive(Clone, PartialEq, Debug)]
enum Ty {
    I64, U32, U8, Usize, Bool, Text, Buf, Handle, Guard, Fault, Param,
    Own(Rc<Ty>),
    List(Rc<Ty>),
    Opt(Rc<Ty>),
    Shared(Rc<Ty>),
    Adt(usize, Option<Rc<Ty>>),
}
use Ty::*;

#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Own,
    Ref,
    Mut,
}
#[derive(Clone, PartialEq)]
enum Ret {
    Unit,
    Val(Ty),
    Res(Ty),
}
struct Adt {
    name: String,
    module: usize,
    generic: bool,
    /// One variant without a name for a struct.
    variants: Vec<(String, Vec<(String, Ty)>)>,
    is_enum: bool,
    drop_impl: bool,
    cost: u64,
}
#[derive(Clone)]
struct Func {
    name: String,
    module: usize,
    owner: Option<usize>,
    params: Vec<(String, Ty, Pass)>,
    ret: Ret,
    /// Has a type parameter of its own.
    generic: bool,
    cost: u64,
}
#[derive(Clone, PartialEq, Debug)]
enum State {
    Live,
    Moved,
    /// Moved on some paths: the variable's flag knows.
    Maybe,
}
#[derive(Clone)]
struct Var {
    name: String,
    ty: Ty,
    pass: Pass,
    mutable: bool,
    /// Bound of a number.
    b: f64,
    /// Sums whose value is not bounded well.
    acc: bool,
    /// Exists in the hand-written form only.
    temp: bool,
    hidden: usize,
    /// Borrowed by an earlier argument: not to be changed or moved.
    pinned: usize,
    loops: usize,
    block: usize,
    state: State,
    /// Fields moved out.
    parts: Vec<String>,
    flag: bool,
    /// Empty line after the declaration.
    decl: usize,
    /// Empty lines before each move.
    moves: Vec<usize>,
}
/// Which form a line belongs to.
#[derive(Clone, Copy, PartialEq)]
enum W {
    Both,
    Drop,
    Hand,
}
#[derive(Clone)]
struct E {
    s: String,
    atom: bool,
    b: f64,
}
impl E {
    fn new(s: impl Into<String>, atom: bool, b: f64) -> E {
        E { s: s.into(), atom, b }
    }
    fn at(&self) -> String {
        if self.atom { self.s.clone() } else { format!("({})", self.s) }
    }
    fn fit(self) -> String {
        if self.b > STORED { format!("{} % {M}", self.at()) } else { self.s }
    }
}
/// A call or another value: its text in both forms. Temporaries are in scope until `end_temps`.
struct V {
    d: String,
    h: String,
}
type Lines = Vec<(W, String)>;

struct Gen {
    rng: Rng,
    adts: Vec<Adt>,
    funcs: Vec<Func>,
    names: HashSet<String>,
    mods: Vec<String>,
    module: usize,
    uses: BTreeSet<String>,
    // The fn.
    lines: Lines,
    vars: Vec<Var>,
    taken: HashSet<String>,
    ret: Ret,
    open: bool,
    loops: usize,
    block: usize,
    blocks: usize,
    nest: usize,
    mult: u64,
    cost: u64,
    /// The block's end cannot be reached.
    div: bool,
    /// Moves on the way out of the innermost loop.
    broke: Vec<(usize, usize)>,
    /// Variables of the enclosing loop level may be moved, since `break` follows.
    leaving: bool,
    /// Temporaries of a `match` that may turn out to be its block's tail expression: number of lines after it, their
    /// releases, and the line before those. They then drop after the block's locals.
    tail: Option<(usize, Vec<String>, usize)>,
    params: usize,
    /// End of the variables bound by the pattern in front of the block, which outlive its tail expression.
    bound: usize,
    /// Fns of the current module and imported ones.
    vis: Vec<usize>,
}

fn list(t: Ty) -> Ty {
    List(Rc::new(t))
}
fn opt(t: Ty) -> Ty {
    Opt(Rc::new(t))
}
fn own(t: Ty) -> Ty {
    Own(Rc::new(t))
}
fn shared(t: Ty) -> Ty {
    Shared(Rc::new(t))
}
fn subst(t: &Ty, a: &Ty) -> Ty {
    match t {
        Param => a.clone(),
        Own(t) => own(subst(t, a)),
        List(t) => list(subst(t, a)),
        Opt(t) => opt(subst(t, a)),
        Shared(t) => shared(subst(t, a)),
        Adt(i, Some(t)) => Adt(*i, Some(Rc::new(subst(t, a)))),
        t => t.clone(),
    }
}
/// The type arguments, alternating between types that need dropping and types that do not.
fn argument(i: usize) -> Ty {
    match i {
        0 => Text,
        1 => I64,
        2 => Buf,
        3 => U32,
        4 => own(I64),
        5 => Usize,
        6 => list(Text),
        7 => U8,
        8 => Handle,
        9 => opt(U32),
        10 => opt(Text),
        11 => Bool,
        12 => shared(Text),
        13 => opt(I64),
        14 => own(Buf),
        _ => list(I64),
    }
}

impl Gen {
    // ---- types

    fn needs(&self, t: &Ty) -> bool {
        match t {
            I64 | U32 | U8 | Usize | Bool => false,
            Adt(i, a) => {
                let d = &self.adts[*i];
                d.drop_impl || d.variants.iter().flat_map(|v| &v.1).any(|f| match (&f.1, a) {
                    // A recursive type is behind a pointer, which needs dropping.
                    (t, Some(a)) => self.needs(&subst(t, a)),
                    (t, None) => self.needs(t),
                })
            }
            _ => true,
        }
    }
    fn tcost(&self, t: &Ty) -> u64 {
        match t {
            I64 | U32 | U8 | Usize | Bool => 1,
            Text | Buf | Fault => 10,
            Handle | Guard => 3,
            Param => 20,
            Own(t) | Shared(t) => 4 + self.tcost(t),
            List(t) => 6 + 3 * self.tcost(t),
            Opt(t) => 1 + self.tcost(t),
            Adt(i, a) => self.adts[*i].cost + a.as_ref().map_or(0, |a| self.tcost(a)),
        }
    }
    fn import(&mut self, s: &str) {
        self.uses.insert(s.to_string());
    }
    fn adt_name(&mut self, i: usize) -> String {
        let (n, m) = (self.adts[i].name.clone(), self.adts[i].module);
        if m != self.module {
            let p = format!("crate::{}::{n}", self.mods[m]);
            self.import(&p);
        }
        n
    }
    fn head(&mut self, t: &Ty) -> (String, Option<Rc<Ty>>) {
        let (n, a) = match t {
            I64 => return ("i64".into(), None),
            U32 => return ("u32".into(), None),
            U8 => return ("u8".into(), None),
            Usize => return ("usize".into(), None),
            Bool => return ("bool".into(), None),
            Param => return ("T".into(), None),
            Adt(i, a) => return (self.adt_name(*i), a.clone()),
            Text => ("Text", None),
            Buf => ("Buf", None),
            Handle => ("Handle", None),
            Guard => ("Guard", None),
            Fault => ("Fault", None),
            Own(t) => ("Own", Some(t.clone())),
            List(t) => ("List", Some(t.clone())),
            Opt(t) => ("Opt", Some(t.clone())),
            Shared(t) => ("Shared", Some(t.clone())),
        };
        self.import(&format!("crate::base::{n}"));
        (n.into(), a)
    }
    fn ty(&mut self, t: &Ty) -> String {
        match self.head(t) {
            (n, None) => n,
            (n, Some(a)) => format!("{n}<{}>", self.ty(&a)),
        }
    }
    /// As the start of a path in an expression.
    fn path(&mut self, t: &Ty) -> String {
        match self.head(t) {
            (n, None) => n,
            (n, Some(a)) => format!("{n}::<{}>", self.ty(&a)),
        }
    }

    // ---- names

    fn global(&mut self, f: impl Fn(&mut Rng) -> String) -> String {
        for n in 0.. {
            let mut s = f(&mut self.rng);
            if n > 20 {
                s = format!("{s}{}", self.rng.below(10000));
            }
            if self.names.insert(s.clone()) {
                return s;
            }
        }
        unreachable!()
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
    fn local(&mut self) -> String {
        let s = if self.rng.pct(75) { self.rng.pick(names::NOUNS).to_string() } else { format!("{}_{}", self.rng.pick(names::ADJS), self.rng.pick(names::NOUNS)) };
        self.unused(&s)
    }

    // ---- lines and scopes

    fn b(&mut self, s: impl Into<String>) {
        self.lines.push((W::Both, s.into()));
    }
    fn d(&mut self, s: impl Into<String>) {
        self.lines.push((W::Drop, s.into()));
    }
    fn h(&mut self, s: impl Into<String>) {
        self.lines.push((W::Hand, s.into()));
    }
    /// One line of each form, or one for both.
    fn v(&mut self, d: String, h: String) {
        if d == h {
            self.b(d);
        } else {
            self.d(d);
            self.h(h);
        }
    }
    fn count(&self) -> usize {
        self.lines.iter().filter(|l| l.0 != W::Hand).count()
    }
    fn declare(&mut self, name: &str, ty: Ty, pass: Pass, mutable: bool) -> usize {
        self.h("");
        self.vars.push(Var {
            name: name.into(), ty, pass, mutable, b: STORED, acc: false, temp: false, hidden: 0, pinned: 0, loops: self.loops, block: self.block,
            state: State::Live, parts: vec![], flag: false, decl: self.lines.len() - 1, moves: vec![],
        });
        self.vars.len() - 1
    }
    fn number(&mut self, name: &str, b: f64, acc: bool) {
        let i = self.declare(name, I64, Pass::Own, acc);
        (self.vars[i].b, self.vars[i].acc) = (b, acc);
    }
    fn releases(&self, from: usize) -> Vec<String> {
        let mut r = vec![];
        for v in self.vars[from..].iter().rev() {
            if v.pass != Pass::Own || !self.needs(&v.ty) || v.state == State::Moved {
                continue;
            }
            if !v.parts.is_empty() {
                let Adt(i, a) = &v.ty else { unreachable!() };
                for (n, t) in &self.adts[*i].variants[0].1 {
                    let t = a.as_ref().map_or(t.clone(), |a| subst(t, a));
                    if !v.parts.contains(n) && self.needs(&t) {
                        r.push(format!("{}.{n}.release();", v.name));
                    }
                }
            } else if v.state == State::Maybe {
                r.push(format!("if {}_live {{", v.name));
                r.push(format!("{}.release();", v.name));
                r.push("}".into());
            } else {
                r.push(format!("{}.release();", v.name));
            }
        }
        r
    }
    fn release_from(&mut self, from: usize) {
        for s in self.releases(from) {
            self.h(s);
        }
    }
    /// The inside of a block. Returns whether its end is not reached.
    fn scope(&mut self, mult: u64, f: impl FnOnce(&mut Gen)) -> bool {
        let n = self.vars.len();
        self.blocks += 1;
        let block = std::mem::replace(&mut self.block, self.blocks);
        let bound = std::mem::replace(&mut self.bound, n);
        let div = std::mem::replace(&mut self.div, false);
        self.nest += 1;
        self.mult *= mult;
        f(self);
        self.mult /= mult;
        self.nest -= 1;
        if !self.div {
            let tail = self.take_tail();
            self.release_from(self.bound);
            self.vars.truncate(self.bound);
            self.put_tail(tail);
            for s in self.releases(n) {
                self.h(s);
            }
        }
        self.bound = bound;
        self.vars.truncate(n);
        self.block = block;
        std::mem::replace(&mut self.div, div)
    }
    /// If the block ends here, its last `match` was the tail expression.
    fn take_tail(&mut self) -> Vec<String> {
        match self.tail.take() {
            Some((n, rel, from)) if n == self.lines.len() => {
                self.lines.truncate(from);
                rel
            }
            _ => vec![],
        }
    }
    fn put_tail(&mut self, rel: Vec<String>) {
        if !rel.is_empty() {
            let from = self.lines.len();
            for s in &rel {
                self.h(s.clone());
            }
            self.tail = Some((self.lines.len(), rel, from));
        }
    }
    fn looped(&mut self, mult: u64, f: impl FnOnce(&mut Gen)) {
        let broke = std::mem::take(&mut self.broke);
        self.loops += 1;
        self.scope(mult, f);
        self.loops -= 1;
        for (v, line) in std::mem::replace(&mut self.broke, broke) {
            self.vars[v].state = State::Maybe;
            self.flag(v);
            self.lines[line].1 = format!("{}_live = false;", self.vars[v].name);
        }
    }
    fn flag(&mut self, v: usize) {
        let name = self.vars[v].name.clone();
        self.vars[v].flag = true;
        self.lines[self.vars[v].decl].1 = format!("let mut {name}_live = true;");
        for m in std::mem::take(&mut self.vars[v].moves) {
            self.lines[m].1 = format!("{name}_live = false;");
        }
    }
    /// Blocks of which one runs. `more` tells whether there may be none that runs.
    fn branches(&mut self, more: bool, fs: Vec<Box<dyn FnOnce(&mut Gen) -> bool + '_>>) {
        let before: Vec<(State, usize)> = self.vars.iter().map(|v| (v.state.clone(), v.moves.len())).collect();
        let mut ends: Vec<Vec<State>> = if more { vec![before.iter().map(|x| x.0.clone()).collect()] } else { vec![] };
        for f in fs {
            for (v, s) in self.vars.iter_mut().zip(&before) {
                v.state = s.0.clone();
            }
            let from: Vec<usize> = self.vars.iter().map(|v| v.moves.len()).collect();
            if f(self) {
                for (v, n) in self.vars.iter_mut().zip(from) {
                    v.moves.truncate(n);
                }
            } else {
                ends.push(self.vars.iter().map(|v| v.state.clone()).collect());
            }
        }
        if ends.is_empty() {
            self.div = true;
        }
        for i in 0..before.len() {
            let mut it = ends.iter().map(|e| &e[i]);
            let first = it.next().unwrap_or(&before[i].0).clone();
            let same = it.all(|s| *s == first);
            self.vars[i].state = if same { first } else { State::Maybe };
            if !same {
                self.flag(i);
            }
        }
    }
    /// Undoes everything if `f` fails.
    fn attempt(&mut self, f: impl FnOnce(&mut Gen) -> Option<()>) -> bool {
        let (vars, n, cost) = (self.vars.clone(), self.lines.len(), self.cost);
        if f(self).is_some() {
            return true;
        }
        self.vars = vars;
        self.lines.truncate(n);
        self.cost = cost;
        false
    }
    fn afford(&mut self, cost: u64) -> Option<()> {
        let c = self.cost + self.mult * cost;
        if c > MAX_COST {
            return None;
        }
        self.cost = c;
        Some(())
    }
    /// Recent ones are more likely.
    fn recent<T: Clone>(&mut self, v: &[T]) -> Option<T> {
        if v.is_empty() {
            return None;
        }
        Some(v[v.len() - 1 - self.rng.zipf(v.len())].clone())
    }

    // ---- places and numbers

    fn usable(&self, i: usize) -> bool {
        let v = &self.vars[i];
        v.hidden == 0 && !v.temp && v.state == State::Live && v.parts.is_empty()
    }
    /// Variables and fields: text, type, whether they can be changed, and the variable.
    fn places(&self) -> Vec<(String, Ty, bool, usize)> {
        let mut r = vec![];
        for i in 0..self.vars.len() {
            if !self.usable(i) {
                continue;
            }
            let v = &self.vars[i];
            let m = v.pinned == 0 && match v.pass {
                Pass::Own => v.mutable,
                Pass::Ref => false,
                Pass::Mut => true,
            };
            if let Adt(a, arg) = &v.ty {
                let a = &self.adts[*a];
                if !a.is_enum && a.module == self.module {
                    for (n, t) in &a.variants[0].1 {
                        r.push((format!("{}.{n}", v.name), arg.as_ref().map_or(t.clone(), |x| subst(t, x)), m, i));
                    }
                }
            }
            r.push((v.name.clone(), v.ty.clone(), m, i));
        }
        r
    }
    fn atoms(&mut self, sums: bool) -> Vec<(E, u64)> {
        let mut r = vec![];
        for (s, t, _, i) in self.places() {
            let v = &self.vars[i];
            let plain = s == v.name;
            match &t {
                I64 if plain && v.acc => {
                    if sums {
                        r.push((E::new(format!("{s} % {M}"), false, 1e6), 1));
                    }
                }
                I64 if plain && v.pass != Pass::Own => {}
                I64 => r.push((E::new(s, true, if plain { v.b } else { STORED }), 1)),
                U32 | U8 | Usize if !plain => r.push((E::new(format!("{s} as i64"), false, 65535.0), 1)),
                U32 | U8 | Usize | Bool | Guard => {}
                t => {
                    let c = self.tcost(t);
                    r.push((E::new(format!("{s}.num()"), true, 1e6), c));
                    match t {
                        Text | List(_) | Buf => r.push((E::new(format!("{s}.len() as i64"), false, 1e4), 1)),
                        Shared(_) => r.push((E::new(format!("{s}.count()"), true, 1e4), 1)),
                        Handle => r.push((E::new(format!("{s}.id()"), true, 1e6), 1)),
                        Fault => r.push((E::new(format!("{s}.code"), true, 1e6), 1)),
                        Own(t) if **t == Text => r.push((E::new(format!("{s}.get().hash()"), true, 1e6), 10)),
                        _ => {}
                    }
                }
            }
        }
        r
    }
    fn atom(&mut self, sums: bool) -> E {
        let v = self.atoms(sums);
        for _ in 0..3 {
            if let Some((e, c)) = self.recent(&v) {
                if self.afford(c).is_some() {
                    if e.s.contains(".num()") {
                        self.import("crate::base::Value");
                    }
                    return e;
                }
            }
        }
        self.lit()
    }
    fn lit(&mut self) -> E {
        let n = self.rng.range(1, 60);
        E::new(n.to_string(), true, n as f64)
    }
    /// A number that is not a sum of this fn unless `sums`.
    fn num(&mut self, depth: usize, sums: bool) -> E {
        if depth == 0 || self.rng.pct(30) {
            return self.atom(sums);
        }
        let a = self.num(depth - 1, sums);
        let c = if self.rng.pct(50) { self.lit() } else { self.num(depth - 1, sums) };
        match self.rng.below(10) {
            0..=4 => E::new(format!("{} + {}", a.at(), c.at()), false, a.b + c.b),
            5..=6 => E::new(format!("{} - {}", a.at(), c.at()), false, a.b + c.b),
            7..=8 if a.b < 1e9 => {
                let l = self.lit();
                E::new(format!("{} * {}", a.at(), l.s), false, a.b * l.b)
            }
            _ => {
                let l = self.rng.range(3, 997);
                E::new(format!("{} % {l}", a.at()), false, l as f64)
            }
        }
    }
    /// Small and not negative.
    fn small(&mut self) -> String {
        if self.rng.pct(25) {
            return self.rng.range(1, 31).to_string();
        }
        let e = self.num(1, true);
        format!("{} & 31", e.at())
    }
    fn cond(&mut self) -> String {
        let bools: Vec<String> = self.places().into_iter().filter_map(|p| match p.1 {
            Bool if p.0.contains('.') => Some(p.0),
            List(_) => Some(format!("{}.is_empty()", p.0)),
            Opt(_) => Some(format!("{}.is_some()", p.0)),
            _ => None,
        }).collect();
        if self.rng.pct(30) {
            if let Some(s) = self.recent(&bools) {
                return s;
            }
        }
        let a = self.num(1, true);
        let k = if self.rng.pct(60) { self.lit() } else { self.atom(true) };
        match self.rng.below(6) {
            0 | 1 => format!("{} > {}", a.at(), k.at()),
            2 | 3 => format!("{} < {}", a.at(), k.at()),
            4 => format!("{} % 3 == {}", a.at(), self.rng.below(3)),
            _ => format!("{} != {}", a.at(), k.at()),
        }
    }

    // ---- owned values

    fn hide(&mut self, i: usize, on: bool) {
        if on { self.vars[i].hidden += 1 } else { self.vars[i].hidden -= 1 }
    }
    fn move_out(&mut self, i: usize) {
        if self.needs(&self.vars[i].ty) {
            self.h("");
            let line = self.lines.len() - 1;
            self.vars[i].state = State::Moved;
            if self.vars[i].loops < self.loops {
                self.broke.push((i, line));
            } else {
                self.vars[i].moves.push(line);
            }
        }
    }
    fn movable(&self, i: usize) -> bool {
        let v = &self.vars[i];
        // `self` moves only as a whole and by name, which reads badly.
        v.pass == Pass::Own && v.pinned == 0 && self.usable(i) && v.name != "self" && (v.loops == self.loops || self.leaving && v.loops + 1 == self.loops && v.block != 0)
    }
    fn candidates(&self, t: &Ty) -> Vec<usize> {
        (0..self.vars.len()).filter(|&i| self.vars[i].ty == *t && self.needs(t) && self.movable(i)).collect()
    }
    /// `T::make(..)` or another constructor, which leaves no temporaries.
    fn fresh(&mut self, t: &Ty, depth: usize) -> Option<String> {
        self.afford(self.tcost(t))?;
        let r = self.rng.below(100);
        Some(match t {
            I64 => {
                let s = self.num(1, true).fit();
                // Literals alone would leave the type open in `Own::new(..)`.
                if s.contains(char::is_alphabetic) { s } else { format!("{}i64", self.lit().s) }
            }
            U32 => format!("({}) as u32", self.small()),
            U8 => format!("({}) as u8", self.small()),
            Usize => format!("({}) as usize", self.small()),
            Bool => self.cond(),
            Text if r < 35 => {
                let w = self.rng.pick(names::NOUNS);
                format!("{}::from(b\"{w}\")", self.path(t))
            }
            Text if r < 60 => format!("{}::number({})", self.path(t), self.small()),
            Text if r < 70 => format!("{}::new()", self.path(t)),
            Handle => format!("{}::open({})", self.path(t), self.small()),
            Guard => format!("{}::enter()", self.path(t)),
            Fault => format!("{}::new({})", self.path(t), self.small()),
            Opt(_) if r < 25 => {
                self.head(t);
                format!("{}::None", self.path(t))
            }
            Opt(x) if r < 75 && depth > 0 => {
                self.head(t);
                format!("Opt::Some({})", self.owned(x, depth - 1)?)
            }
            Own(x) if r < 60 && depth > 0 => {
                self.head(t);
                format!("Own::new({})", self.owned(x, depth - 1)?)
            }
            Shared(x) if depth > 0 => {
                self.head(t);
                format!("Shared::new({})", self.owned(x, depth - 1)?)
            }
            List(_) if r < 25 => format!("{}::new()", self.path(t)),
            List(_) if r < 40 => format!("{}::with_capacity({})", self.path(t), self.rng.range(1, 8)),
            Adt(i, a) if !self.adts[*i].is_enum && self.adts[*i].module == self.module && r < 55 && depth > 0 => {
                let fields = self.adts[*i].variants[0].1.clone();
                let mut v = vec![];
                for (n, f) in fields {
                    let f = a.as_ref().map_or(f.clone(), |a| subst(&f, a));
                    v.push(format!("{n}: {}", self.owned(&f, depth - 1)?));
                }
                format!("{} {{ {} }}", self.adt_name(*i), v.join(", "))
            }
            t => {
                self.import("crate::base::Value");
                format!("{}::make({})", self.path(t), self.small())
            }
        })
    }
    /// A value to give away: a variable that is moved, or a new one.
    fn owned(&mut self, t: &Ty, depth: usize) -> Option<String> {
        if let Shared(_) = t {
            let v: Vec<String> = self.places().into_iter().filter(|p| p.1 == *t).map(|p| p.0).collect();
            if self.rng.pct(50) {
                if let Some(s) = self.recent(&v) {
                    return Some(format!("{s}.share()"));
                }
            }
        }
        let v = self.candidates(t);
        if self.rng.pct(75) {
            if let Some(i) = self.recent(&v) {
                self.move_out(i);
                return Some(self.vars[i].name.clone());
            }
        }
        self.fresh(t, depth)
    }

    // ---- calls

    fn temp(&mut self, t: &Ty, value: &str) -> String {
        let n = self.unused("temp");
        self.h(format!("let mut {n} = {value};"));
        let i = self.declare(&n, t.clone(), Pass::Own, true);
        self.vars[i].temp = true;
        n
    }
    /// Temporaries from `n` on go out of scope.
    fn end_temps(&mut self, n: usize) {
        self.release_from(n);
        self.vars.truncate(n);
    }
    /// The call of a fn. Its owner's and its own type parameter is `arg`.
    fn call(&mut self, f: usize, arg: Option<&Ty>) -> Option<V> {
        let f = self.funcs[f].clone();
        self.afford(f.cost + 5)?;
        let sub = |t: &Ty| arg.map_or(t.clone(), |a| subst(t, a));
        let (mut d, mut h) = (vec![], vec![]);
        let (mut hid, mut pin) = (vec![], vec![]);
        for (n, t, pass) in &f.params {
            let t = sub(t);
            let method = n == "self";
            let fits: Vec<(String, usize)> = self.places().into_iter().filter(|p| p.1 == t && (*pass != Pass::Mut || p.2)).map(|p| (p.0, p.3)).collect();
            let place = self.recent(&fits);
            match pass {
                Pass::Own => {
                    let s = self.owned(&t, 1)?;
                    // A struct literal could not stand in the head of an `if`.
                    if method && s.contains(' ') && !s.ends_with(')') {
                        return None;
                    }
                    d.push(s.clone());
                    h.push(s);
                }
                Pass::Ref => match place {
                    Some((s, i)) if self.rng.pct(80) => {
                        self.vars[i].pinned += 1;
                        pin.push(i);
                        let s = if method || self.vars[i].pass != Pass::Own && s == self.vars[i].name { s } else { format!("&{s}") };
                        d.push(s.clone());
                        h.push(s);
                    }
                    _ => {
                        let s = self.fresh(&t, 0)?;
                        let n = self.temp(&t, &s);
                        d.push(if method { s } else { format!("&{s}") });
                        h.push(if method { n } else { format!("&{n}") });
                    }
                },
                Pass::Mut => {
                    let (s, i) = place?;
                    self.hide(i, true);
                    hid.push(i);
                    let s = if method || self.vars[i].pass == Pass::Mut && s == self.vars[i].name { s } else { format!("&mut {s}") };
                    d.push(s.clone());
                    h.push(s);
                }
            }
        }
        for i in hid {
            self.hide(i, false);
        }
        for i in pin {
            self.vars[i].pinned -= 1;
        }
        let turbo = match arg {
            Some(a) if f.generic => format!("::<{}>", self.ty(a)),
            _ => String::new(),
        };
        let join = |g: &mut Gen, v: Vec<String>| match f.owner {
            Some(_) if f.params.first().is_some_and(|p| p.0 == "self") => {
                format!("{}.{}{turbo}({})", v[0], f.name, v[1..].join(", "))
            }
            Some(o) => format!("{}::{}{turbo}({})", g.path(&Adt(o, arg.map(|a| Rc::new(a.clone())))), f.name, v.join(", ")),
            None => format!("{}{turbo}({})", f.name, v.join(", ")),
        };
        if f.owner.is_none() && f.module != self.module {
            let p = format!("crate::{}::{}", self.mods[f.module], f.name);
            self.import(&p);
        }
        Some(V { d: join(self, d), h: join(self, h) })
    }
    /// A visible fn with this kind of result, and its type argument.
    fn find(&mut self, ok: impl Fn(&Ret) -> bool) -> Option<(usize, Option<Ty>)> {
        let v: Vec<usize> = self.vis.iter().copied().filter(|&f| ok(&self.funcs[f].ret)).collect();
        let f = self.recent(&v)?;
        let fu = &self.funcs[f];
        if !fu.generic && !fu.owner.is_some_and(|o| self.adts[o].generic) {
            return Some((f, None));
        }
        // In generic code mostly the own parameter. Elsewhere the drivers decide about instances.
        if !self.open {
            return None;
        }
        Some((f, Some(Param)))
    }
    fn result_of(&self, r: &Ret, arg: &Option<Ty>) -> Ty {
        let t = match r {
            Ret::Unit => I64,
            Ret::Val(t) | Ret::Res(t) => t.clone(),
        };
        arg.as_ref().map_or(t.clone(), |a| subst(&t, a))
    }

    // ---- statements

    fn sum(&mut self) -> String {
        let v: Vec<String> = self.vars.iter().filter(|v| v.acc && v.hidden == 0).map(|v| v.name.clone()).collect();
        self.recent(&v).unwrap()
    }
    fn add(&mut self, d: String, h: String) {
        let s = self.sum();
        self.v(format!("{s} += {d};"), format!("{s} += {h};"));
    }
    /// Types worth having values of.
    fn wanted(&mut self) -> Ty {
        let inner = |g: &mut Gen| match g.rng.below(10) {
            0..=2 => Text,
            3..=4 => I64,
            5 => Handle,
            _ if g.open => Param,
            _ => {
                let v: Vec<usize> = (0..g.adts.len()).filter(|&a| !g.adts[a].generic && (g.adts[a].module == g.module || a % 7 == g.module % 7)).collect();
                g.recent(&v).map_or(Text, |a| Adt(a, None))
            }
        };
        let t = inner(self);
        match self.rng.below(20) {
            0..=4 => list(t),
            5..=8 => Text,
            9..=10 => own(t),
            11..=12 => opt(t),
            13 => shared(t),
            14 => Buf,
            15 => Handle,
            _ if t == I64 => Text,
            _ => t,
        }
    }
    fn let_owned(&mut self) -> Option<()> {
        let t = self.wanted();
        let value = self.fresh(&t, 2)?;
        let n = self.local();
        let m = self.rng.pct(60) || matches!(t, List(_));
        let typed = value.starts_with("Opt::<") || self.rng.pct(8);
        let ty = if typed { format!(": {}", self.ty(&t)) } else { String::new() };
        self.b(format!("let {}{n}{ty} = {value};", if m { "mut " } else { "" }));
        self.declare(&n, t, Pass::Own, m);
        Some(())
    }
    fn push(&mut self) -> Option<()> {
        let v: Vec<_> = self.places().into_iter().filter(|p| p.2 && matches!(p.1, List(_) | Text | Buf)).collect();
        let (s, t, _, i) = self.recent(&v)?;
        self.afford(12)?;
        self.hide(i, true);
        let line = match &t {
            List(x) => format!("{s}.push({});", self.owned(x, 1)?),
            Text if self.rng.pct(50) => format!("{s}.push(b'{}');", (b'a' + self.rng.below(26) as u8) as char),
            Text => format!("{s}.push_number({});", self.small()),
            _ => format!("{s}.set({}, {});", self.rng.below(8), self.num(1, true).s),
        };
        self.hide(i, false);
        self.b(line);
        Some(())
    }
    fn assign(&mut self) -> Option<()> {
        // Also variables that were moved out of, wholly or on some paths.
        let gone: Vec<usize> = (0..self.vars.len()).filter(|&i| {
            let v = &self.vars[i];
            v.state != State::Live && v.mutable && v.pass == Pass::Own && !v.temp && v.block == self.block && v.parts.is_empty() && v.hidden == 0
        }).collect();
        if !gone.is_empty() && self.rng.pct(70) {
            let i = self.recent(&gone)?;
            let v = self.vars[i].clone();
            let value = self.fresh(&v.ty, 1)?;
            if v.state == State::Maybe {
                let n = self.unused("new");
                self.d(format!("{} = {value};", v.name));
                self.h(format!("let {n} = {value};"));
                self.h(format!("if {}_live {{", v.name));
                self.h(format!("{}.release();", v.name));
                self.h("}");
                self.h(format!("{} = {n};", v.name));
            } else {
                self.b(format!("{} = {value};", v.name));
            }
            if v.flag {
                self.h(format!("{}_live = true;", v.name));
            }
            self.vars[i].state = State::Live;
            // The flag, if it is ever needed, is right again.
            self.vars[i].moves.clear();
            return Some(());
        }
        let v: Vec<_> = self.places().into_iter().filter(|p| p.2 && !matches!(p.1, U32 | U8 | Usize | Bool) && !(self.vars[p.3].acc)).collect();
        let (s, t, _, i) = self.recent(&v)?;
        let s = if self.vars[i].pass == Pass::Mut && s == self.vars[i].name {
            if s == "self" { return None; }
            format!("*{s}")
        } else { s };
        self.hide(i, true);
        let value = self.owned(&t, 1)?;
        self.hide(i, false);
        if self.needs(&t) {
            let n = self.unused("old");
            self.h(format!("let {n} = {s};"));
            self.b(format!("{s} = {value};"));
            self.h(format!("{n}.release();"));
        } else {
            self.b(format!("{s} = {value};"));
        }
        Some(())
    }
    /// A call whose result is a number, or is used as one.
    fn use_call(&mut self) -> Option<()> {
        let (f, arg) = self.find(|r| !matches!(r, Ret::Res(_)))?;
        let n = self.vars.len();
        let c = self.call(f, arg.as_ref())?;
        let ret = self.funcs[f].ret.clone();
        match &ret {
            Ret::Unit => self.v(format!("{};", c.d), format!("{};", c.h)),
            Ret::Val(I64) => self.add(c.d, c.h),
            r => {
                // The result is a temporary too.
                let t = self.result_of(r, &arg);
                let x = self.temp(&t, &c.h);
                self.import("crate::base::Value");
                self.add(format!("{}.num()", c.d), format!("{x}.num()"));
            }
        }
        self.end_temps(n);
        Some(())
    }
    /// `let x = f(..);`, or for a `Res` what `?` stands for.
    fn let_call(&mut self) -> Option<()> {
        let (f, arg) = self.find(|r| !matches!(r, Ret::Unit | Ret::Val(I64)))?;
        let n = self.vars.len();
        let c = self.call(f, arg.as_ref())?;
        let ret = self.funcs[f].ret.clone();
        let t = self.result_of(&ret, &arg);
        let x = self.local();
        let m = if self.rng.pct(50) { "mut " } else { "" };
        if let Ret::Res(_) = ret {
            self.import("crate::base::Res");
            let mine = self.ret.clone();
            let value = |g: &mut Gen| match &mine {
                Ret::Res(_) => Some(("Res::Err(fault)".to_string(), true)),
                Ret::Val(I64) => Some(("fault.code".to_string(), false)),
                Ret::Val(Fault) => Some(("fault".to_string(), true)),
                Ret::Val(t) => Some((g.fresh(t, 0)?, false)),
                Ret::Unit => None,
            };
            let y = self.unused("found");
            self.v(format!("let {m}{x} = match {} {{", c.d), format!("let {m}{x} = match {} {{", c.h));
            self.b(format!("Res::Ok({y}) => {y},"));
            let (v, moved) = match value(self) {
                Some((v, m)) => (format!(" {v}"), m),
                None if mine == Ret::Unit => (String::new(), false),
                None => return None,
            };
            let fault = self.releases(0);
            self.d(format!("Res::Err(fault) => return{v},"));
            self.h("Res::Err(fault) => {");
            let bare = v.is_empty();
            if !bare {
                self.h(format!("let out ={v};"));
            }
            if !moved {
                self.h("fault.release();");
            }
            for s in fault {
                self.h(s);
            }
            self.h(if bare { "return;" } else { "return out;" });
            self.h("}");
            self.b("};");
        } else {
            self.v(format!("let {m}{x} = {};", c.d), format!("let {m}{x} = {};", c.h));
        }
        self.end_temps(n);
        self.declare(&x, t, Pass::Own, !m.is_empty());
        Some(())
    }
    /// A temporary in a condition drops before the body, one in a `match` after it.
    fn head_temp(&mut self, budget: usize) -> Option<()> {
        let (f, arg) = self.find(|r| matches!(r, Ret::Val(t) if *t != I64))?;
        let n = self.vars.len();
        self.import("crate::base::Value");
        let c = self.call(f, arg.as_ref())?;
        let t = self.result_of(&self.funcs[f].ret.clone(), &arg);
        let x = self.temp(&t, &c.h);
        if self.rng.pct(55) {
            let k = self.rng.range(2, 60);
            let test = self.unused("test");
            self.h(format!("let {test} = {x}.num() % 64 > {k};"));
            self.end_temps(n);
            self.v(format!("if {}.num() % 64 > {k} {{", c.d), format!("if {test} {{"));
            self.branches(true, vec![Box::new(move |g| g.scope(1, |g| g.body(budget)))]);
            self.b("}");
        } else {
            self.v(format!("match {}.num() & 3 {{", c.d), format!("match {x}.num() & 3 {{"));
            let k = 1 + self.rng.below(2);
            let from = self.lines.len();
            self.branches(false, (0..=k).map(|i| -> Box<dyn FnOnce(&mut Gen) -> bool> {
                Box::new(move |g: &mut Gen| {
                    g.b(if i == k { "_ => {".into() } else { format!("{i} => {{") });
                    let d = g.scope(1, |g| g.body(budget / (k + 1)));
                    g.b("}");
                    d
                })
            }).collect());
            // On a way out from inside, the order depends on whether this is a tail expression, which is not known yet.
            let leaves = self.lines[from..].iter().any(|l| ["return", "break;", "continue;"].iter().any(|w| l.1.contains(w)));
            self.b(if leaves { "};" } else { "}" });
            let rel = self.releases(n);
            self.vars.truncate(n);
            if leaves && !self.div {
                for s in rel {
                    self.h(s);
                }
            } else if !self.div {
                self.put_tail(rel);
            }
        }
        Some(())
    }
    fn leave(&mut self) {
        let e = match self.ret.clone() {
            Ret::Unit => None,
            r => Some(self.result(&r)),
        };
        self.finish("return ", e);
        self.div = true;
    }
    /// The value of the fn.
    fn result(&mut self, r: &Ret) -> String {
        match r {
            Ret::Unit => String::new(),
            Ret::Val(I64) => {
                let e = if self.rng.pct(70) { E::new(self.sum(), true, 1e18) } else { self.num(1, true) };
                format!("{} % {M}", e.at())
            }
            Ret::Val(t) => self.surely(t),
            Ret::Res(t) => {
                self.import("crate::base::Res");
                if self.div || self.nest > 1 && self.rng.pct(60) {
                    self.import("crate::base::Fault");
                    return format!("Res::Err(Fault::new({}))", self.small());
                }
                format!("Res::Ok({})", self.surely(t))
            }
        }
    }
    /// A value of the type, whatever it costs.
    fn surely(&mut self, t: &Ty) -> String {
        let leaving = std::mem::replace(&mut self.leaving, false);
        let v = self.candidates(t);
        let r = if let Some(i) = self.recent(&v) {
            self.move_out(i);
            self.vars[i].name.clone()
        } else if !self.needs(t) && *t == I64 {
            self.num(1, true).fit()
        } else {
            self.import("crate::base::Value");
            format!("{}::make({})", self.path(t), self.small())
        };
        self.leaving = leaving;
        r
    }
    fn finish(&mut self, kw: &str, e: Option<String>) {
        let tail = if kw.is_empty() && e.is_none() { self.take_tail() } else { vec![] };
        let mut rel = self.releases(self.params);
        rel.extend(tail);
        let params = self.vars.split_off(self.params);
        rel.extend(self.releases(0));
        self.vars.extend(params);
        let end = if kw.is_empty() { "" } else { ";" };
        match e {
            None => {
                for s in rel {
                    self.h(s);
                }
                if !kw.is_empty() {
                    self.b("return;");
                }
            }
            Some(e) if rel.is_empty() => self.b(format!("{kw}{e}{end}")),
            Some(e) => {
                self.d(format!("{kw}{e}{end}"));
                self.h(format!("let out = {e};"));
                for s in rel {
                    self.h(s);
                }
                self.h(format!("{kw}out{end}"));
            }
        }
    }
    fn body(&mut self, budget: usize) {
        let from = self.count();
        let mut fails = 0;
        while !self.div && fails < 12 && (self.count() == from || self.count() < from + budget) {
            let left = (from + budget).saturating_sub(self.count()).max(1);
            if !self.statement(left) {
                fails += 1;
            }
        }
        if self.count() == from {
            let e = self.lit();
            self.add(e.s.clone(), e.s);
        }
    }
    fn statement(&mut self, left: usize) -> bool {
        let big = left >= 4 && self.nest < 5;
        let w = |x: f64, c: bool| if c { x } else { 0.0 };
        let weights = [
            9.0,                                 // 0 let x = owned
            13.0,                                // 1 push
            5.0,                                 // 2 assign
            10.0,                                // 3 call for a number
            6.0,                                 // 4 let x = call
            w(3.0, big),                         // 5 temporary in a head
            w(12.0, big),                        // 6 if
            w(4.0, left >= 3),                   // 7 early return
            w(6.0, big),                         // 8 for
            w(3.0, big),                         // 9 while let pop
            w(3.0, big),                         // 10 match by value
            w(6.0, big),                         // 11 match by reference
            3.0,                                 // 12 destructure
            w(3.0, big),                         // 13 if let take
            w(1.5, big),                         // 14 guard and block
            32.0,                                // 15 let number
            32.0,                                // 16 sum
            w(3.0, self.loops > 0 && left >= 3), // 17 break, continue
            w(3.0, big),                         // 18 loop
            w(3.0, big),                         // 19 move on one path
        ];
        let k = self.rng.weighted(&weights);
        let budget = (left - 2).min(self.rng.range(1, 14) as usize).max(1);
        self.attempt(|g| match k {
            0 => g.let_owned(),
            1 => g.push(),
            2 => g.assign(),
            3 => g.use_call(),
            4 => g.let_call(),
            5 => g.head_temp(budget),
            6 => {
                let c = g.cond();
                g.b(format!("if {c} {{"));
                let mut fs: Vec<Box<dyn FnOnce(&mut Gen) -> bool>> = vec![];
                let two = budget >= 4 && g.rng.pct(40);
                let each = if two { budget / 2 } else { budget };
                fs.push(Box::new(move |g| g.scope(1, |g| g.body(each))));
                if two {
                    fs.push(Box::new(move |g| {
                        g.b("} else {");
                        g.scope(1, |g| g.body(each))
                    }));
                }
                g.branches(!two, fs);
                g.b("}");
                Some(())
            }
            7 => {
                let c = g.cond();
                g.b(format!("if {c} {{"));
                g.branches(true, vec![Box::new(|g| g.scope(1, |g| {
                    if g.rng.pct(35) {
                        let _ = g.attempt(|g| g.use_call());
                    }
                    g.leave();
                }))]);
                g.b("}");
                Some(())
            }
            8 => {
                let lists: Vec<_> = g.places().into_iter().filter(|p| matches!(p.1, List(_))).collect();
                let i = g.rng.pick(&["i", "index", "at"]);
                let i = g.unused(i);
                if g.rng.pct(50) {
                    let (s, t, _, v) = g.recent(&lists)?;
                    let List(x) = t else { unreachable!() };
                    g.afford(5 * (g.tcost(&x) + 5))?;
                    g.import("crate::base::Value");
                    g.b(format!("for {i} in 0..{s}.len() {{"));
                    // The list stays as it is during the loop.
                    let (m, p) = (g.vars[v].mutable, g.vars[v].pass);
                    g.vars[v].mutable = false;
                    if p == Pass::Mut { g.vars[v].hidden += 1; }
                    let mv = std::mem::replace(&mut g.vars[v].loops, 0);
                    g.looped(5, |g| {
                        g.add(format!("{s}.at({i}).num()"), format!("{s}.at({i}).num()"));
                        if budget > 2 { g.body(budget - 1); }
                    });
                    (g.vars[v].mutable, g.vars[v].loops) = (m, mv);
                    if p == Pass::Mut { g.vars[v].hidden -= 1; }
                } else {
                    let n = g.rng.range(2, 6);
                    g.afford(5)?;
                    g.b(format!("for {i} in 0..{n}i64 {{"));
                    g.looped(n as u64, |g| {
                        g.number(&i, 6.0, false);
                        g.body(budget);
                    });
                }
                g.b("}");
                Some(())
            }
            9 => {
                let v: Vec<_> = g.places().into_iter().filter(|p| p.2 && matches!(p.1, List(_))).collect();
                let (s, t, _, i) = g.recent(&v)?;
                let List(x) = t else { unreachable!() };
                g.afford(20)?;
                g.import("crate::base::Opt");
                let n = g.local();
                g.b(format!("while let Opt::Some({n}) = {s}.pop() {{"));
                g.hide(i, true);
                g.looped(6, |g| {
                    g.declare(&n, (*x).clone(), Pass::Own, false);
                    if *x == I64 { g.vars.last_mut().unwrap().b = STORED; }
                    g.bound = g.vars.len();
                    g.body(budget);
                });
                g.hide(i, false);
                g.b("}");
                Some(())
            }
            10 | 11 => g.match_enum(k == 10, budget),
            12 => g.destructure(),
            13 => {
                let v: Vec<_> = g.places().into_iter().filter(|p| p.2 && matches!(p.1, Opt(_))).collect();
                let (s, t, _, i) = g.recent(&v)?;
                let Opt(x) = t else { unreachable!() };
                g.import("crate::base::Opt");
                let n = g.local();
                g.b(format!("if let Opt::Some({n}) = {s}.take() {{"));
                g.hide(i, true);
                g.branches(true, vec![Box::new(|g| g.scope(1, |g| {
                    g.declare(&n, (*x).clone(), Pass::Own, false);
                    g.bound = g.vars.len();
                    g.body(budget);
                }))]);
                g.hide(i, false);
                g.b("}");
                Some(())
            }
            19 => g.give_away(),
            14 => {
                g.b("{");
                let d = g.scope(1, |g| {
                    let n = g.unused("_guard");
                    let v = g.fresh(&Guard, 0).unwrap_or_else(|| "Guard::enter()".into());
                    g.import("crate::base::Guard");
                    g.b(format!("let {n} = {v};"));
                    g.declare(&n, Guard, Pass::Own, false);
                    if g.rng.pct(50) {
                        g.add(format!("{n}.level()"), format!("{n}.level()"));
                    }
                    g.body(budget);
                    // The temporaries would outlive this block, but the hand-written form declares them in it.
                    if let Some((n, _, from)) = g.tail.take() {
                        if n == g.lines.len() {
                            g.lines[from - 1].1.push(';');
                        }
                    }
                });
                g.b("}");
                g.div |= d;
                Some(())
            }
            15 => {
                let e = g.num(2, true);
                let b = e.b.min(STORED);
                let s = e.fit();
                let n = g.local();
                let ty = if s.contains(char::is_alphabetic) { "" } else { ": i64" };
                g.b(format!("let {n}{ty} = {s};"));
                g.number(&n, b, false);
                Some(())
            }
            16 => {
                if g.rng.pct(40) {
                    let s = g.sum();
                    let (k, e) = (g.rng.range(2, 9), g.num(1, false));
                    // The sum may be large already.
                    g.b(format!("{s} = ({s} % {M} * {k} + {}) % {M};", e.at()));
                } else {
                    let e = g.num(2, false);
                    g.add(e.s.clone(), e.s);
                }
                Some(())
            }
            17 => {
                let c = g.cond();
                g.b(format!("if {c} {{"));
                let brk = g.rng.pct(60);
                g.branches(true, vec![Box::new(|g| {
                    let from = g.vars.iter().rposition(|v| v.loops < g.loops).map_or(0, |i| i + 1);
                    g.scope(1, |g| {
                        if g.rng.pct(50) {
                            g.leaving = brk;
                            if !g.attempt(|g| g.push()) {
                                let _ = g.attempt(|g| g.use_call());
                            }
                            g.leaving = false;
                        }
                        g.release_from(from);
                        g.b(if brk { "break;" } else { "continue;" });
                        g.div = true;
                    })
                })]);
                g.b("}");
                Some(())
            }
            _ => {
                let i = g.unused("step");
                let n = g.rng.range(2, 6);
                g.afford(6)?;
                g.b(format!("let mut {i} = 0i64;"));
                g.b("loop {");
                g.looped(n as u64, |g| {
                    g.b(format!("{i} += 1;"));
                    // First, so that `continue` does not pass it.
                    g.b(format!("if {i} > {n} {{"));
                    g.b("break;");
                    g.b("}");
                    g.number(&i, 6.0, false);
                    g.body(budget);
                });
                g.b("}");
                g.number(&i, 7.0, false);
                Some(())
            }
        })
    }
    /// Moves a variable if a condition holds, so that a flag is needed.
    fn give_away(&mut self) -> Option<()> {
        let v: Vec<usize> = (0..self.vars.len()).filter(|&i| self.movable(i) && self.needs(&self.vars[i].ty) && self.vars[i].ty != Guard).collect();
        let i = self.recent(&v)?;
        self.afford(self.tcost(&self.vars[i].ty) + 5)?;
        let (x, t) = (self.vars[i].name.clone(), self.vars[i].ty.clone());
        self.hide(i, true);
        let c = self.cond();
        let lists: Vec<String> = self.places().into_iter().filter(|p| p.2 && p.1 == list(t.clone())).map(|p| p.0).collect();
        self.hide(i, false);
        let to = self.recent(&lists);
        self.import("crate::base::Value");
        self.b(format!("if {c} {{"));
        self.branches(true, vec![Box::new(|g| g.scope(1, |g| {
            g.move_out(i);
            match to {
                Some(l) => g.b(format!("{l}.push({x});")),
                None => {
                    let k = g.local();
                    g.head(&own(t.clone()));
                    g.b(format!("let {k} = Own::new({x});"));
                    g.declare(&k, own(t), Pass::Own, false);
                    g.add(format!("{k}.num()"), format!("{k}.num()"));
                }
            }
        }))]);
        self.b("}");
        Some(())
    }
    fn match_enum(&mut self, by_value: bool, budget: usize) -> Option<()> {
        let v: Vec<_> = self.places().into_iter().filter(|p| {
            let e = matches!(&p.1, Adt(a, _) if self.adts[*a].is_enum && self.adts[*a].module == self.module);
            e && (!by_value || p.0 == self.vars[p.3].name && self.movable(p.3) && matches!(&p.1, Adt(a, _) if !self.adts[*a].drop_impl))
        }).collect();
        let (s, t, _, i) = match self.recent(&v) {
            Some(x) => x,
            None if by_value => {
                // A new value, as from a call.
                let v: Vec<usize> = (0..self.adts.len()).filter(|&a| self.adts[a].is_enum && self.adts[a].module == self.module && !self.adts[a].drop_impl).collect();
                let t = Adt(self.recent(&v)?, None);
                let s = self.fresh(&t, 0)?;
                (s, t, false, usize::MAX)
            }
            None => return None,
        };
        let Adt(a, _) = t else { unreachable!() };
        let n = self.adt_name(a);
        let variants = self.adts[a].variants.clone();
        if by_value {
            if i != usize::MAX { self.move_out(i); }
            self.b(format!("match {s} {{"));
        } else {
            let r = if self.vars[i].pass != Pass::Own && s == self.vars[i].name { "" } else { "&" };
            self.b(format!("match {r}{s} {{"));
            // Changing it while its parts are borrowed is not allowed.
            self.hide(i, true);
        }
        let each = budget / variants.len();
        self.branches(false, variants.into_iter().map(|(v, fs)| -> Box<dyn FnOnce(&mut Gen) -> bool> {
            let n = n.clone();
            Box::new(move |g: &mut Gen| {
                let ns: Vec<String> = fs.iter().map(|f| if g.needs(&f.1) || g.rng.pct(60) { g.local() } else { "_".into() }).collect();
                let pat = if fs.is_empty() { String::new() } else { format!("({})", ns.join(", ")) };
                g.b(format!("{n}::{v}{pat} => {{"));
                let d = g.scope(1, |g| {
                    for (x, (_, t)) in ns.into_iter().zip(fs) {
                        if x != "_" {
                            g.declare(&x, t, if by_value { Pass::Own } else { Pass::Ref }, false);
                        }
                    }
                    g.bound = g.vars.len();
                    g.body(each);
                });
                g.b("}");
                d
            })
        }).collect());
        self.b("}");
        if !by_value {
            self.hide(i, false);
        }
        Some(())
    }
    /// `let S { a, .. } = s;` or `let a = s.a;`: the other fields stay with `s`.
    fn destructure(&mut self) -> Option<()> {
        let v: Vec<usize> = (0..self.vars.len()).filter(|&i| {
            let Adt(a, _) = &self.vars[i].ty else { return false };
            let d = &self.adts[*a];
            self.vars[i].pass == Pass::Own && self.usable(i) && self.vars[i].block == self.block && !d.is_enum && !d.drop_impl && d.module == self.module && self.needs(&self.vars[i].ty)
        }).collect();
        let i = self.recent(&v)?;
        let (s, Adt(a, arg)) = (self.vars[i].name.clone(), self.vars[i].ty.clone()) else { unreachable!() };
        let fields = self.adts[a].variants[0].1.clone();
        let whole = self.rng.pct(60);
        let mut taken = vec![];
        for (n, t) in &fields {
            if self.rng.pct(if whole { 65 } else { 40 }) && (whole || taken.is_empty()) {
                let t = arg.as_ref().map_or(t.clone(), |x| subst(t, x));
                taken.push((n.clone(), t));
            }
        }
        if !taken.iter().any(|t| self.needs(&t.1)) {
            return None;
        }
        let mut pats = vec![];
        let mut vars = vec![];
        for (n, t) in &taken {
            let x = if self.taken.insert(n.clone()) { n.clone() } else { self.local() };
            pats.push(if x == *n { x.clone() } else { format!("{n}: {x}") });
            vars.push((x, t.clone()));
        }
        if whole {
            if taken.len() < fields.len() { pats.push("..".into()); }
            let n = self.adt_name(a);
            self.b(format!("let {n} {{ {} }} = {s};", pats.join(", ")));
        } else {
            self.b(format!("let {} = {s}.{};", vars[0].0, taken[0].0));
        }
        self.vars[i].parts = taken.into_iter().map(|t| t.0).collect();
        for (x, t) in vars {
            self.declare(&x, t, Pass::Own, false);
        }
        Some(())
    }

    // ---- fns

    fn start(&mut self, ret: Ret, open: bool) {
        self.lines.clear();
        self.vars.clear();
        self.taken = ["self", "total", "out", "fault", "seed", "acc", "super", "crate"].iter().map(|s| s.to_string()).collect();
        (self.ret, self.open) = (ret, open);
        (self.loops, self.block, self.nest, self.mult, self.cost, self.div, self.leaving) = (0, 1, 0, 1, 0, false, false);
        self.broke.clear();
        self.blocks = 1;
        self.tail = None;
        self.params = 0;
    }
    fn func(&mut self, name: String, owner: Option<usize>, params: Vec<(String, Ty, Pass)>, ret: Ret, generic: bool, budget: usize, out: &mut Lines) {
        self.start(ret.clone(), generic || owner.is_some_and(|o| self.adts[o].generic));
        for p in &params {
            self.taken.insert(p.0.clone());
        }
        let mut ps = vec![];
        for (n, t, pass) in &params {
            let m = *pass == Pass::Own && (self.needs(t) && self.rng.pct(50));
            let i = self.declare(n, t.clone(), *pass, m);
            self.vars[i].block = 1;
            let (mu, amp) = (if m { "mut " } else { "" }, match pass { Pass::Own => "", Pass::Ref => "&", Pass::Mut => "&mut " });
            ps.push(if n == "self" { format!("{amp}{mu}self") } else { format!("{mu}{n}: {amp}{}", self.ty(t)) });
        }
        self.params = params.len();
        let r = match &ret {
            Ret::Unit => String::new(),
            Ret::Val(t) => format!(" -> {}", self.ty(t)),
            Ret::Res(t) => {
                self.import("crate::base::Res");
                format!(" -> Res<{}>", self.ty(t))
            }
        };
        if generic {
            self.import("crate::base::Value");
        }
        let head = format!("pub fn {name}{}({}){r} {{", if generic { "<T: Value>" } else { "" }, ps.join(", "));
        if budget <= 3 && ret != Ret::Unit {
            self.nest = 0;
            let e = match &ret {
                Ret::Val(I64) => self.num(2, true).fit(),
                r => self.result(r),
            };
            self.finish("", Some(e));
        } else {
            let e = self.atom(false);
            self.b(format!("let mut total = {};", e.fit()));
            // An unsuffixed literal would leave the type open.
            if self.lines.last().unwrap().1.trim_end_matches(';').ends_with(|c: char| c.is_ascii_digit()) {
                let s = self.lines.last_mut().unwrap();
                s.1 = s.1.replacen("let mut total =", "let mut total: i64 =", 1);
            }
            self.number("total", 1e18, true);
            self.nest = 1;
            self.body(budget - 2 - (ret != Ret::Unit) as usize);
            if self.div {
                // The last statement was a `return` on all paths.
            } else if ret == Ret::Unit {
                if let Some(p) = params.iter().find(|p| p.2 == Pass::Mut) {
                    let s = self.places().into_iter().find(|q| q.1 == I64 && q.2 && q.0.starts_with(&format!("{}.", p.0)));
                    if let Some(q) = s {
                        self.b(format!("{} = total % {M};", q.0));
                    }
                }
                self.finish("", None);
            } else {
                self.nest = 0;
                let e = self.result(&ret);
                self.finish("", Some(e));
            }
        }
        out.push((W::Both, head));
        out.append(&mut self.lines);
        out.push((W::Both, "}".into()));
        let cost = self.cost + 5;
        self.funcs.push(Func { name, module: self.module, owner, params, ret, generic, cost });
    }
    fn params(&mut self, n: usize, r: &mut Vec<(String, Ty, Pass)>, open: bool) {
        self.taken = ["self", "total", "out", "fault", "seed", "acc"].iter().map(|s| s.to_string()).collect();
        self.open = open;
        for _ in 0..n {
            let name = self.local();
            let t = if self.rng.pct(45) { I64 } else { self.wanted() };
            let pass = if t == I64 { Pass::Own } else { [Pass::Own, Pass::Own, Pass::Ref, Pass::Ref, Pass::Mut][self.rng.below(5)] };
            r.push((name, t, pass));
        }
    }
    fn ret(&mut self, open: bool) -> Ret {
        self.open = open;
        match self.rng.below(100) {
            0..=9 => Ret::Unit,
            10..=54 => Ret::Val(I64),
            55..=79 => Ret::Val(self.wanted()),
            _ => Ret::Res(self.wanted()),
        }
    }
    fn size(&mut self) -> usize {
        // SPEC 13.2, cut at 60.
        (self.rng.quantile(&[(0.0, 3.0), (0.25, 3.0), (0.5, 6.0), (0.75, 11.0), (0.9, 24.0), (0.95, 38.0), (0.99, 60.0), (1.0, 60.0)]).round()) as usize
    }

    fn adt(&mut self, out: &mut Lines) -> usize {
        let name = self.global(names::type_name);
        let id = self.adts.len();
        let generic = self.rng.pct(16);
        let is_enum = !generic && self.rng.pct(25);
        self.open = generic;
        self.taken.clear();
        self.adts.push(Adt { name: name.clone(), module: self.module, generic, variants: vec![], is_enum, drop_impl: false, cost: 5 });
        let me = Adt(id, generic.then(|| Rc::new(Param)));
        let mut variants = vec![];
        let mut cost = 5;
        let recursive = !generic && self.rng.pct(15);
        let n = if is_enum { self.rng.range(2, 5) } else { 1 } as usize;
        for v in 0..n {
            let vn = if is_enum {
                names::camel(&{ let s = self.rng.pick(names::NOUNS); self.unused(s) })
            } else { String::new() };
            let k = if is_enum { [0, 1, 1, 2][self.rng.below(4)] } else { (self.rng.quantile(&[(0.0, 1.0), (0.25, 1.4), (0.5, 2.0), (0.75, 3.0), (0.9, 6.0), (1.0, 10.0)]).round()) as usize };
            let mut fs = vec![];
            for f in 0..k {
                let n = if is_enum { String::new() } else { self.local() };
                let t = match self.rng.below(100) {
                    _ if generic && f == 0 => [Param, list(Param), opt(Param), own(Param)][self.rng.below(4)].clone(),
                    0..=34 => I64,
                    35..=40 => Usize,
                    41..=45 => U32,
                    46..=50 => Bool,
                    51..=55 => U8,
                    _ => loop {
                        // Not itself, which is in the list already.
                        let t = self.wanted();
                        if t != me && !self.mentions(&t, id) && self.tcost(&t) < 60 { break t; }
                    },
                };
                cost += self.tcost(&t);
                fs.push((n, t));
            }
            if recursive && v == n - 1 {
                let n = if is_enum { String::new() } else { self.unused("next") };
                fs.push((n, opt(own(me.clone()))));
                cost = cost * 3 + 10;
            }
            variants.push((vn, fs));
        }
        self.adts[id].variants = variants.clone();
        self.adts[id].cost = cost;
        let drop_impl = self.rng.pct(7);
        self.adts[id].drop_impl = drop_impl;
        let needs = generic || self.needs(&me);
        // The definition.
        let (tp, args, bound) = if generic { ("<T>", "<T>", "<T: Value>") } else { ("", "", "") };
        out.push((if needs { W::Hand } else { W::Both }, "#[derive(Clone, Copy)]".into()));
        let b = |s: String| (W::Both, s);
        out.push(b(format!("pub {} {name}{tp} {{", if is_enum { "enum" } else { "struct" })));
        for (v, fs) in &variants {
            if is_enum {
                let ts: Vec<String> = fs.iter().map(|f| self.ty(&f.1)).collect();
                out.push(b(if ts.is_empty() { format!("{v},") } else { format!("{v}({}),", ts.join(", ")) }));
            } else {
                for (n, t) in fs { let t = self.ty(t); out.push(b(format!("pub {n}: {t},"))); }
            }
        }
        out.push(b("}".into()));
        out.push(b(String::new()));
        // Its Value impl, which has `release` in the hand-written form.
        self.import("crate::base::Value");
        out.push(b(format!("impl{bound} Value for {name}{args} {{")));
        out.push(b(format!("fn make(n: i64) -> {name}{args} {{")));
        let make = |g: &mut Gen, t: &Ty, k: usize| match t {
            I64 => ["n".to_string(), format!("n * {}", k + 2), format!("n + {}", k + 1)][k % 3].clone(),
            Usize => "(n & 63) as usize".into(),
            U32 => format!("(n * {} & 255) as u32", k + 3),
            U8 => "(n & 127) as u8".into(),
            Bool => format!("n % {} == 0", k + 2),
            t if g.mentions(t, id) => format!("{}::make(n / 3)", g.path(t)),
            t => format!("{}::make({})", g.path(t), if k == 0 { "n".into() } else { format!("n + {k}") }),
        };
        let count = variants.len();
        if is_enum {
            out.push(b(format!("match n % {count} {{")));
        }
        for (i, (v, fs)) in variants.iter().enumerate() {
            let xs: Vec<String> = fs.iter().enumerate().map(|(k, f)| make(self, &f.1, k)).collect();
            if is_enum {
                let pat = if i + 1 == count { "_".into() } else { i.to_string() };
                out.push(b(format!("{pat} => {name}::{v}{},", if xs.is_empty() { String::new() } else { format!("({})", xs.join(", ")) })));
            } else {
                out.push(b(format!("{name} {{")));
                for (x, f) in xs.iter().zip(fs) { out.push(b(format!("{}: {x},", f.0))); }
                out.push(b("}".into()));
            }
        }
        if is_enum { out.push(b("}".into())); }
        out.push(b("}".into()));
        out.push(b("fn num(&self) -> i64 {".into()));
        let term = |s: String, t: &Ty, r: bool| match t {
            I64 if r => format!("*{s} % {M}"),
            I64 => format!("{s} % {M}"),
            Usize | U32 | U8 | Bool => format!("{}{s} as i64", if r { "*" } else { "" }),
            _ => format!("{s}.num()"),
        };
        if is_enum { out.push(b("match self {".into())); }
        for (i, (v, fs)) in variants.iter().enumerate() {
            let mut sum = i.to_string();
            for (k, f) in fs.iter().enumerate() {
                let s = if is_enum { format!("v{k}") } else { format!("self.{}", f.0) };
                let e = term(s, &f.1, is_enum);
                sum = if k == 0 && i == 0 { e } else { format!("{sum} + {}", if e.contains(" % ") { format!("({e})") } else { e }) };
            }
            let sum = if fs.len() > 1 { format!("({sum}) % {M}") } else { sum };
            if is_enum {
                let ps: Vec<String> = (0..fs.len()).map(|k| format!("v{k}")).collect();
                out.push(b(format!("{name}::{v}{} => {sum},", if ps.is_empty() { String::new() } else { format!("({})", ps.join(", ")) })));
            } else {
                out.push(b(sum));
            }
        }
        if is_enum { out.push(b("}".into())); }
        out.push(b("}".into()));
        // What the Drop impl does besides dropping the fields.
        let own_drop = if is_enum { format!("trace({id});") } else {
            let f = variants[0].1.iter().find(|f| matches!(f.1, I64 | List(_) | Text));
            match f {
                Some((n, I64)) => format!("trace(self.{n});"),
                Some((n, _)) => format!("trace(self.{n}.len() as i64);"),
                None => format!("trace({id});"),
            }
        };
        let h = |s: String| (W::Hand, s);
        out.push(h("fn release(self) {".into()));
        if drop_impl {
            self.import("crate::base::trace");
            out.push(h(own_drop.clone()));
        }
        if needs {
            if is_enum && variants.iter().any(|v| v.1.iter().any(|f| self.needs(&f.1))) {
                out.push(h("match self {".into()));
                for (v, fs) in &variants {
                    let ps: Vec<String> = fs.iter().enumerate().map(|(k, f)| if self.needs(&f.1) { format!("v{k}") } else { "_".into() }).collect();
                    if ps.iter().all(|p| p == "_") { continue; }
                    out.push(h(format!("{name}::{v}({}) => {{", ps.join(", "))));
                    for p in ps.iter().filter(|p| *p != "_") { out.push(h(format!("{p}.release();"))); }
                    out.push(h("}".into()));
                }
                out.push(h("_ => {}".into()));
                out.push(h("}".into()));
            } else if !is_enum {
                for (n, t) in &variants[0].1 {
                    if self.needs(t) { out.push(h(format!("self.{n}.release();"))); }
                }
            }
        }
        out.push(h("}".into()));
        out.push(b("}".into()));
        out.push(b(String::new()));
        if drop_impl {
            let d = |s: String| (W::Drop, s);
            out.push(d(format!("impl{tp} Drop for {name}{args} {{")));
            out.push(d("fn drop(&mut self) {".into()));
            out.push(d(own_drop));
            out.push(d("}".into()));
            out.push(d("}".into()));
            out.push(d(String::new()));
        }
        id
    }
    fn mentions(&self, t: &Ty, id: usize) -> bool {
        match t {
            Own(t) | List(t) | Opt(t) | Shared(t) => self.mentions(t, id),
            Adt(i, a) => *i == id || a.as_ref().is_some_and(|a| self.mentions(a, id)),
            _ => false,
        }
    }

    // ---- modules

    fn generate(&mut self, want: usize) -> (Lines, Vec<usize>) {
        let name = self.global(names::mod_name);
        self.mods.push(name);
        self.module = self.mods.len() - 1;
        self.uses.clear();
        let mut out: Lines = vec![];
        // Fns of earlier modules that may be called.
        let old = self.funcs.len();
        self.vis = (0..12).filter_map(|_| (old > 0).then(|| self.rng.below(old))).collect();
        self.vis.retain(|&f| { let f = &self.funcs[f]; f.owner.is_none() && f.cost < 400 });
        self.vis.sort();
        self.vis.dedup();
        let size = |out: &Lines| out.iter().filter(|l| l.0 != W::Hand && !l.1.is_empty()).count();
        while size(&out) < want {
            if self.rng.pct(45) {
                let from = self.funcs.len();
                let a = self.adt(&mut out);
                let generic = self.adts[a].generic;
                let (tp, args) = if generic { ("<T: Value>", "<T>") } else { ("", "") };
                out.push((W::Both, format!("impl{tp} {}{args} {{", self.adts[a].name)));
                let me = Adt(a, generic.then(|| Rc::new(Param)));
                let k = 1 + (self.rng.quantile(&[(0.0, 1.0), (0.5, 2.0), (0.75, 4.0), (0.9, 8.0), (1.0, 14.0)])) as usize;
                let mut used = HashSet::new();
                for i in 0..k {
                    let n = loop { let n = names::fn_name(&mut self.rng); if used.insert(n.clone()) { break n; } };
                    let mut ps = vec![("self".to_string(), me.clone(), [Pass::Ref, Pass::Ref, Pass::Mut, Pass::Mut, Pass::Own][self.rng.below(5)])];
                    let c = [0, 0, 1, 1, 2][self.rng.below(5)];
                    self.params(c, &mut ps, generic);
                    let r = self.ret(generic);
                    let b = self.size();
                    if i > 0 { out.push((W::Both, String::new())); }
                    self.func(n, Some(a), ps, r, false, b, &mut out);
                    self.vis.push(self.funcs.len() - 1);
                }
                let _ = from;
                out.push((W::Both, "}".into()));
            } else {
                let generic = self.rng.pct(22);
                let n = self.global(names::fn_name);
                let mut ps = vec![];
                let c = 1 + self.rng.below(3);
                self.params(c, &mut ps, generic);
                if generic && !ps.iter().any(|p| p.1 == Param) { let n = self.unused("value"); ps.push((n, Param, Pass::Own)); }
                let r = self.ret(generic);
                let b = self.size();
                self.func(n, None, ps, r, generic, b, &mut out);
                self.vis.push(self.funcs.len() - 1);
            }
            out.push((W::Both, String::new()));
        }
        let fns = (old..self.funcs.len()).collect();
        (out, fns)
    }
    /// Fns that call everything in the module.
    fn drive(&mut self, fns: &[usize], cfg: &Cfg, out: &mut Lines) {
        let mut calls = vec![];
        for &f in fns {
            let fu = &self.funcs[f];
            if fu.generic || fu.owner.is_some_and(|o| self.adts[o].generic) {
                calls.extend((0..cfg.uses).map(|i| (f, Some(argument(i % cfg.instances)))));
            } else {
                calls.push((f, None));
            }
        }
        let mut parts = 0;
        for chunk in calls.chunks(10) {
            self.start(Ret::Val(I64), false);
            for (f, arg) in chunk {
                self.drive_one(*f, arg.as_ref());
            }
            self.release_from(0);
            out.push((W::Both, format!("fn drive_{parts}(seed: i64) -> i64 {{")));
            out.push((W::Both, "let mut acc = seed;".into()));
            out.append(&mut self.lines);
            out.push((W::Both, "acc".into()));
            out.push((W::Both, "}".into()));
            out.push((W::Both, String::new()));
            parts += 1;
        }
        out.push((W::Both, "pub fn drive(seed: i64) -> i64 {".into()));
        out.push((W::Both, "let mut acc = seed;".into()));
        for i in 0..parts {
            out.push((W::Both, format!("acc = drive_{i}(acc);")));
        }
        out.push((W::Both, "acc".into()));
        out.push((W::Both, "}".into()));
    }
    fn drive_one(&mut self, f: usize, arg: Option<&Ty>) {
        self.import("crate::base::Value");
        let fu = self.funcs[f].clone();
        let sub = |t: &Ty| arg.map_or(t.clone(), |a| subst(t, a));
        let from = self.vars.len();
        let (mut d, mut h, mut after) = (vec![], vec![], vec![]);
        for (k, (n, t, pass)) in fu.params.iter().enumerate() {
            let t = sub(t);
            let method = n == "self";
            let value = if t == I64 { format!("(acc + {k}) & 63") } else { format!("{}::make((acc + {k}) & 31)", self.path(&t)) };
            match pass {
                Pass::Own => {
                    d.push(value.clone());
                    h.push(value);
                }
                Pass::Ref => {
                    let typed = if t == I64 { "i64::make(acc & 63)".to_string() } else { value };
                    let x = self.temp(&t, &typed);
                    d.push(if method { typed } else { format!("&{typed}") });
                    h.push(if method { x } else { format!("&{x}") });
                }
                Pass::Mut => {
                    let x = self.unused("arg");
                    self.b(format!("let mut {x} = {value};"));
                    self.declare(&x, t, Pass::Own, true);
                    after.push(x.clone());
                    let x = if method { x } else { format!("&mut {x}") };
                    d.push(x.clone());
                    h.push(x);
                }
            }
        }
        let turbo = match arg {
            Some(a) if fu.generic => format!("::<{}>", self.ty(a)),
            _ => String::new(),
        };
        let call = |v: Vec<String>| match fu.owner {
            Some(_) => format!("{}.{}{turbo}({})", v[0], fu.name, v[1..].join(", ")),
            None => format!("{}{turbo}({})", fu.name, v.join(", ")),
        };
        let (d, h) = (call(d), call(h));
        match &fu.ret {
            Ret::Unit => self.v(format!("{d};"), format!("{h};")),
            Ret::Val(I64) => self.v(format!("acc = (acc * 31 + {d}) % {M};"), format!("acc = (acc * 31 + {h}) % {M};")),
            Ret::Val(t) => {
                let n = self.temp(&sub(t), &h);
                self.v(format!("acc = (acc * 31 + {d}.num()) % {M};"), format!("acc = (acc * 31 + {n}.num()) % {M};"));
            }
            Ret::Res(t) => {
                let t = sub(t);
                self.import("crate::base::Res");
                self.v(format!("match {d} {{"), format!("match {h} {{"));
                for (p, t) in [("Ok", t), ("Err", Fault)] {
                    let sum = format!("acc = (acc * 31 + result.num()) % {M}");
                    self.d(format!("Res::{p}(result) => {sum},"));
                    self.h(format!("Res::{p}(result) => {{"));
                    self.h(format!("{sum};"));
                    if self.needs(&t) { self.h("result.release();"); }
                    self.h("}");
                }
                // Also as the last statement: the temporaries go before the variables of the block.
                self.b("};");
            }
        }
        // Temporaries go at the end of the statement, the others at the end of the block.
        let vars = self.vars.split_off(from);
        let (temps, vars) = vars.into_iter().partition(|v| v.temp);
        self.vars.extend::<Vec<Var>>(temps);
        self.end_temps(from);
        self.vars.extend::<Vec<Var>>(vars);
        for x in after {
            self.b(format!("acc = (acc * 7 + {x}.num()) % {M};"));
        }
    }
}

/// Indents and writes the lines of one form.
fn print(lines: &Lines, hand: bool, ind: usize, out: &mut String) {
    let skip = if hand { W::Drop } else { W::Hand };
    let mut depth = ind;
    let mut blank = true;
    for (w, s) in lines {
        // In lines of the hand-written form only, empty means unused.
        if *w == skip || *w == W::Hand && s.is_empty() || s.is_empty() && blank {
            continue;
        }
        if s.starts_with('}') {
            depth -= 1;
        }
        if !s.is_empty() {
            for _ in 0..depth {
                out.push_str("    ");
            }
        }
        out.push_str(s);
        out.push('\n');
        blank = s.is_empty();
        if s.ends_with('{') {
            depth += 1;
        }
    }
}

const ROOT: &str = "\
extern \"C\" {
    fn putchar(c: i32) -> i32;
    fn exit(code: i32) -> !;
}

pub fn stop() -> ! {
    unsafe { exit(3) }
}

fn show(n: i64) {
    if n >= 10 {
        show(n / 10);
    }
    unsafe {
        putchar((n % 10) as i32 + 48);
    }
}

/// Hides a value from constant propagation.
fn hide(n: i64) -> i64 {
    n
}

fn report(n: i64) {
    show(if n < 0 { 1000000 - n } else { n });
    unsafe {
        putchar(10);
    }
}
";

pub fn program(cfg: &Cfg) -> String {
    let mut g = Gen {
        rng: Rng::stream(cfg.seed, 13000), adts: vec![], funcs: vec![], names: HashSet::new(), mods: vec!["base".into()], module: 0,
        uses: BTreeSet::new(), lines: vec![], vars: vec![], taken: HashSet::new(), ret: Ret::Unit, open: false, loops: 0, block: 0, blocks: 0,
        nest: 0, mult: 1, cost: 0, div: false, broke: vec![], leaving: false, tail: None, params: 0, bound: 0, vis: vec![],
    };
    debug_assert!(cfg.instances <= MAX_INSTANCES);
    g.names.extend(["Own", "List", "Opt", "Shared", "Text", "Buf", "Handle", "Guard", "Fault", "Res", "Value", "Drop", "Copy", "Clone", "Fn", "Self", "base", "trace",
        "hide", "show", "report", "stop", "main", "drive"].map(String::from));
    let mut out = String::from("#![allow(warnings)]\n\npub mod base {\n");
    for l in include_str!("base.txt").lines() {
        let l = match l.split_at_checked(2) {
            Some(("D|", r)) if !cfg.handwritten => r,
            Some(("H|", r)) if cfg.handwritten => r,
            Some(("D|" | "H|", _)) => continue,
            _ => l,
        };
        // Like the other modules, indented.
        out += &if l.is_empty() { "\n".to_string() } else { format!("    {l}\n") };
    }
    out += "}\n";
    let mut n = 0;
    let mut main = String::from("\nfn main() {\n    let mut acc = hide(1);\n");
    const MOD: &[(f64, f64)] = &[(0.0, 30.0), (0.1, 60.0), (0.5, 180.0), (0.75, 330.0), (0.9, 700.0), (1.0, 1500.0)];
    while n < cfg.lines {
        let want = (g.rng.quantile(MOD) as usize).min(cfg.lines - n).max(12);
        let (mut lines, fns) = g.generate(want);
        n += lines.iter().filter(|l| l.0 != W::Hand && !l.1.is_empty()).count() + g.uses.len();
        g.drive(&fns, cfg, &mut lines);
        let name = g.mods[g.module].clone();
        out += &format!("\npub mod {name} {{\n");
        for u in &g.uses {
            out += &format!("    use {u};\n");
        }
        out.push('\n');
        print(&lines, cfg.handwritten, 1, &mut out);
        out += "}\n";
        main += &format!("    acc = {name}::drive(acc);\n    report(acc);\n");
    }
    out.push('\n');
    out += ROOT;
    out += &main;
    out += "    report(base::traced());\n    report(base::live());\n}\n";
    out
}
