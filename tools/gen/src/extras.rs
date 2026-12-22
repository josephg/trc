// The options `--closures` and `--drop` of profile `real`: statements of their own, mixed in at the rates below. Nothing
// here runs, and no random number is drawn, unless an option is on.
//
// Per 1000 code lines, real rates from SPEC 13.4 and `experiments/measure/drops.py`:
// closures 14.1, `Fn` bounds 1.4, Drop impls 0.24, variables of types that need dropping 31, parameters of such types 11.
// Measured in the output, `--lines 100000 --closures` | `--lines 85000 --closures --drop`, seed 1: closures 13.5 | 14.1;
// places where something may drop 1.9 | 25 (corpus: 29), variables dropped somewhere 0 | 10 (11), parameters 1.9 | 5.9
// (4.4), temporaries 0 | 6.0 (6.6), variables needing drop 0.6 | 14 (31), parameters 7.6 | 11 (11), moves of these 8 | 22
// (117), Drop impls 0 | 0.19. In MIR a type parameter counts as needing drop, hence the numbers without `--drop`.
//
// Assumed, because not measured: what closures are for (45% `Opt` and `Res`, 30% slices, 10% called where they are made,
// 10% passed to a fn of the module, 5% changing a variable outside), and the mix of owning types (texts, lists, boxes
// and structs of these in about equal parts).

// Higher than the rates above, because drivers, constructors and helpers have none, and some attempts fail.
const CLOSURES: f64 = 0.0185;
const FN_BOUNDS: f64 = 0.0014;
const DROP_IMPLS: f64 = 0.00024;
const OWNED_VARS: f64 = 0.075;
const OWNED_PARAMS: f64 = 0.011;
const OWNER_TYPES: f64 = 0.0022;
/// Items of `numbers.rs`, and calls of them, for the rates of experiments/measure/numbers.py.
const NUMBER_ITEMS: f64 = 0.0016;
const NUMBER_CALLS: f64 = 0.0032;

pub const CLOSURE_PRELUDE: &str = include_str!("extras_closures.txt");
pub const DROP_PRELUDE: &str = include_str!("extras_drop.txt");

/// An owning type.
#[derive(Clone, Copy, PartialEq, Debug)]
enum O {
    Text,
    List(P),
    /// A struct of this module.
    Item(usize),
    Boxed(usize),
    Group(usize),
}

#[derive(Clone, Copy, PartialEq)]
struct Owned {
    t: O,
    /// Number of enclosing loops of its declaration: a move further inside could happen twice.
    depth: usize,
    /// Behind a reference.
    by_ref: bool,
}

struct Owner {
    name: S,
    /// Type of the elements it collects.
    elem: P,
    drops: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    /// Owned value to number.
    Take,
    /// Reference to number.
    Look,
    /// Owned value to owned value.
    Turn,
    /// Numbers to `Res` of an owned value.
    Make,
}

struct OwnFn {
    name: S,
    what: What,
    t: O,
    params: Vec<P>,
    cost: u64,
}

/// A fn of the module that takes a closure.
struct Taker {
    name: S,
    kind: u8,
    p: P,
}

#[derive(Default)]
pub struct Extra {
    ready: bool,
    closures: usize,
    takers: Vec<Taker>,
    /// Views of `Opt` and `Res` whose arguments are plain.
    opts: Vec<(AdtId, Ty)>,
    owners: Vec<Owner>,
    fns: Vec<OwnFn>,
    vars: usize,
    /// `return` is not possible: the result is an owned value.
    no_return: bool,
    pub text: String,
    macros: Macros,
    /// With the number of calls.
    numbers: Vec<(crate::numbers::Item, usize)>,
    calls: usize,
}

const ELEMS: [P; 5] = [P::U8, P::U16, P::U32, P::U64, P::Usize];

impl<'w> Gen<'w> {
    fn extra_names(&mut self) {
        if self.taken.is_empty() {
            self.taken = self.w.taken(self.m as usize);
        }
    }
    fn extra_fn_name(&mut self) -> S {
        self.extra_names();
        World::fresh(&mut self.taken, || names::fn_name(&mut self.rng))
    }
    /// How many of something with this rate the module gets.
    fn quota(&mut self, rate: f64) -> usize {
        let x = self.w.mods[self.m as usize].lines as f64 * rate;
        x as usize + self.rng.pct((x.fract() * 100.0) as usize) as usize
    }
    /// Makes the items of the module that the statements use.
    pub fn extra_items(&mut self) {
        if self.x.ready || !self.w.cfg.extras() {
            return;
        }
        self.x.ready = true;
        let w = self.w;
        if w.cfg.macros {
            self.macro_items();
        }
        if w.cfg.closures {
            for a in 0..w.adts.len() as AdtId {
                if let Some((OPT_ID, v)) = w.generic(a) {
                    if a != OPT_ID && !w.open(v[0]) && matches!(v[0], Ty::P(_)) {
                        self.x.opts.push((a, v[0]));
                    }
                }
            }
            for _ in 0..self.quota(FN_BOUNDS) {
                let name = self.extra_fn_name();
                let t = Taker { name, kind: self.rng.below(4) as u8, p: self.rng.pick(&ELEMS) };
                let p = t.p.name();
                let mix = self.path(Item::Support("mix"));
                let s = match t.kind {
                    0 => format!("pub fn {name}<F: Fn({p}) -> {p}>(count: usize, f: F) -> u64 {{\n    let mut sum = 0;\n    for i in 0..count % 8 {{\n        sum = {mix}(sum, f(i as {p}) as u64);\n    }}\n    sum\n}}\n\n"),
                    1 => format!("pub fn {name}<F>(limit: usize, mut f: F)\nwhere\n    F: FnMut({p}),\n{{\n    let mut left = limit % 8;\n    while left > 0 {{\n        left -= 1;\n        f(left as {p});\n    }}\n}}\n\n"),
                    2 => format!("pub fn {name}<T: Copy, F: Fn(T) -> bool>(first: T, second: T, f: F) -> T {{\n    if f(first) {{\n        first\n    }} else {{\n        second\n    }}\n}}\n\n"),
                    _ => format!("pub fn {name}<T>(ready: bool, value: T, f: impl_FnOnce) -> T {{\n    if ready {{\n        return value;\n    }}\n    f()\n}}\n\n").replace("<T>", "<T, F: FnOnce() -> T>").replace("impl_FnOnce", "F"),
                };
                self.code_lines += lines_of(&s) - 1;
                self.x.text += &s;
                self.x.takers.push(t);
            }
        }
        if w.cfg.numbers {
            self.extra_names();
            for _ in 0..self.quota(NUMBER_ITEMS) {
                let k = self.rng.weighted(&crate::numbers::REAL);
                let taken = &mut self.taken;
                let i = crate::numbers::item(&mut self.rng, k, &mut |r, ty| World::fresh(taken, || if ty { names::type_name(r) } else { names::fn_name(r) }).into());
                self.code_lines += i.text.lines().filter(|l| !l.is_empty()).count();
                self.x.text += &i.text;
                self.x.numbers.push((i, 0));
            }
        }
        if w.cfg.drops {
            // A small module has none, and uses the types of the prelude.
            for _ in 0..self.quota(OWNER_TYPES) {
                self.owner();
            }
            let n = self.quota(OWNED_PARAMS * 0.8);
            for _ in 0..n {
                self.own_fn();
            }
        }
    }

    fn number_stmt(&mut self, out: &mut Vec<St>) -> R<()> {
        self.afford(1, 400)?;
        let i = (0..self.x.numbers.len()).min_by_key(|&i| self.x.numbers[i].1)?;
        let (f, params, ret) = { let n = &mut self.x.numbers[i]; n.1 += 1; (leak(n.0.name.clone()), n.0.params.clone(), n.0.ret) };
        self.x.calls += 1;
        self.callee(f);
        let args = params.iter().map(|&t| {
            let e = E::C(self.gen(Ty::P(P::U32), 1, false).e.bx(), t);
            if t.starts_with('f') { E::B("/", e.bx(), E::A("16.0").bx()) } else { e }
        }).collect();
        let e = E::Call(f, args);
        // Numbers in variables are smaller than their types allow.
        let x = self.fit(P::U32, int(if ret == "u32" { e } else { E::C(e.bx(), "u32") }, P::U32.full()), P::U32.inv());
        self.declare(Ty::P(P::U32), x, out, false);
        Some(())
    }

    // ---- closures ----

    /// Runs `f`, in which locals may be read only, and nothing is hoisted: for what goes into a closure, or is
    /// evaluated while one exists.
    fn quiet<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let hoist = std::mem::replace(&mut self.hoist, false);
        let pre = std::mem::take(&mut self.pre);
        let n = self.locals.len();
        let mut held = vec![];
        for l in &mut self.locals {
            l.ro += 1;
            if l.excl && !l.dead {
                held.extend(l.org.iter().filter(|&&o| o != TEMP).map(|&o| o as usize));
            }
        }
        for &o in &held {
            self.locals[o].fz += 1;
        }
        let r = f(self);
        self.locals.truncate(n);
        for &o in &held {
            self.locals[o].fz -= 1;
        }
        for l in &mut self.locals {
            l.ro -= 1;
        }
        assert!(self.pre.is_empty());
        self.pre = pre;
        self.hoist = hoist;
        r
    }
    /// `|a, b| body`; `run` is how often it may be called.
    fn closure(&mut self, params: &[(Ty, bool)], ret: Ty, known: bool, run: u64) -> E {
        self.x.closures += 1;
        self.quiet(|g| {
            let from = g.locals.len();
            let mult = g.mult;
            g.mult *= run;
            let mut ps = vec![];
            for &(t, typed) in params {
                let pat = std::mem::replace(&mut g.pat_from, from);
                let name = g.fresh_name();
                g.pat_from = pat;
                let i = g.push(name, t, false);
                if t.is_ref() {
                    g.locals[i].org = vec![i as u16];
                }
                ps.push(if typed { format!("{name}: {}", g.ty(t, "")) } else { name.to_string() });
            }
            let n = g.locals.len();
            let mut body = g.closure_body(ret, known);
            for _ in 0..4 {
                // Most closures use their parameters.
                let s = format!("{body:?}");
                if params.is_empty() || g.locals[from..n].iter().any(|l| s.contains(&format!("A(\"{}\")", l.name))) {
                    break;
                }
                g.locals.truncate(n);
                body = g.closure_body(ret, known);
            }
            g.mult = mult;
            E::Clo(leak(format!("|{}|", ps.join(", "))), body.bx())
        })
    }
    fn closure_body(&mut self, ret: Ty, known: bool) -> E {
        let g = self;
        let d = 1 + g.rng.pct(35) as i32;
            if g.rng.pct(20) {
                let p = g.prim();
                let x = g.num_or_bool(p);
                let name = g.fresh_name();
                let i = g.push(name, Ty::P(p), false);
                g.locals[i].iv = x.iv;
                let tail = g.gen(ret, d, known).e;
                E::Blk(Block { stmts: vec![St::Let(name, None, Some(x.e))], tail: Some(tail.bx()) })
            } else {
                g.gen(ret, d, known).e
            }
    }
    fn num_or_bool(&mut self, p: P) -> X {
        let x = self.gen(Ty::P(p), 1, false);
        X { iv: if p.is_int() { x.iv } else { p.inv() }, ..x }
    }
    fn plain(&self, t: Ty) -> bool {
        !self.w.has_lt(t) && !t.is_ref() && !matches!(t, Ty::Ptr(_) | Ty::Arr(..)) && self.can(t)
    }
    fn closure_stmt(&mut self, out: &mut Vec<St>) -> R<()> {
        match self.rng.weighted(&[45.0, 30.0, 10.0, 10.0, 5.0]) {
            0 => self.closure_opt(out),
            1 => self.closure_slice(out),
            2 => {
                // Called in the next statement.
                let (p, r) = (self.rng.pick(&ELEMS), Ty::P(self.rng.pick(&ELEMS)));
                let two = self.rng.pct(30);
                let ps = vec![(Ty::P(p), true); 1 + two as usize];
                let c = self.closure(&ps, r, false, 2);
                let f = self.fresh_name();
                out.push(St::Let(f, None, Some(c)));
                let i = self.push(f, Ty::Unit, false);
                self.locals[i].fz = 1;
                let e = self.quiet(|g| {
                    let call = |g: &mut Self| {
                        let a = ps.iter().map(|x| g.gen(x.0, 1, true).e).collect();
                        g.hit(K::Path);
                        g.hit(K::Call);
                        E::Call(f, a)
                    };
                    let a = call(g);
                    if g.rng.pct(40) {
                        let b = call(g);
                        g.b(K::Bit, "|", a, b)
                    } else {
                        a
                    }
                });
                // `|` stays below the next power of two, which is within the bounds or needs a mask.
                let Ty::P(q) = r else { unreachable!() };
                let x = self.fit(q, int(e, q.full()), q.inv());
                self.declare(r, x, out, false);
                Some(())
            }
            3 => self.closure_taker(out),
            _ => {
                let p = self.rng.pick(&ELEMS);
                self.afford(16, 20)?;
                let s = self.slice(Ty::P(p), 1);
                self.hold(&s);
                let (name, i) = self.sum_var(P::U64);
                let mix = self.path(Item::Support("mix"));
                let c = self.closure(&[(Ty::P(p), false)], Ty::P(P::U64), true, 16);
                let E::Clo(ps, body) = c else { unreachable!() };
                self.callee(mix);
                let set = E::Asg("=", E::A(name).bx(), E::Call(mix, vec![E::A(name), *body]).bx());
                let e = self.walk(s.e.clone(), vec![("visit", vec![E::Clo(ps, set.bx())])]);
                self.release(&s);
                out.append(&mut self.pre);
                out.push(St::Let(leak(format!("mut {name}")), None, Some(E::A("0u64"))));
                out.push(St::Ex(e, true));
                self.locals[i].fz = 0;
                Some(())
            }
        }
    }
    /// A variable that a closure changes: declared before it, but not used in it otherwise.
    fn sum_var(&mut self, p: P) -> (S, usize) {
        let name = self.fresh_name();
        let i = self.push(name, Ty::P(p), true);
        self.locals[i].fz = 1;
        (name, i)
    }
    fn afford(&self, runs: u64, each: u64) -> R<()> {
        (self.mult < 2000 && self.spent + self.mult * runs * each < self.cap).then_some(())
    }
    fn closure_opt(&mut self, out: &mut Vec<St>) -> R<()> {
        let w = self.w;
        let fits = |g: &Self, t: Ty| match t {
            Ty::Adt(a) => match w.generic(a) {
                Some((OPT_ID | RES_ID, v)) => v.iter().all(|&t| g.plain(t)),
                _ => false,
            },
            _ => false,
        };
        let q = self.find(24, |g, q| fits(g, q.ty));
        let (x, t) = match q {
            Some(q) if self.rng.pct(80) => (self.copy_of(&q), q.ty),
            _ => match self.chain(|f| !f.ret.is_ref() && !w.open(f.ret) && fits_plain(w, f.ret), 1) {
                Some(x) => x,
                None => {
                    let f = self.find_call(|f| !w.open(f.ret) && fits_plain(w, f.ret))?;
                    (self.call_fn(f, 1), w.func(f).ret)
                }
            },
        };
        if !fits(self, t) {
            // Nothing is lost: the call becomes a statement of its own.
            self.declare(t, x, out, false);
            return None;
        }
        let Ty::Adt(a) = t else { unreachable!() };
        let (of, v) = w.generic(a).unwrap();
        let b = Ty::P(P::Bool);
        let some = v[0];
        let num = Ty::P(self.rng.pick(&ELEMS));
        let (m, args, ret): (S, Vec<E>, Ty) = if of == OPT_ID {
            match self.rng.weighted(&[30.0, 14.0, 10.0, 14.0, 8.0, 24.0]) {
                0 => {
                    // `Opt<U>` must be a type that the program has.
                    let to = if self.x.opts.is_empty() || self.rng.pct(30) { (a, some) } else { self.x.opts[self.rng.below(self.x.opts.len())] };
                    ("map", vec![self.closure(&[(some, false)], to.1, false, 1)], Ty::Adt(to.0))
                }
                1 => {
                    let d = self.quiet(|g| g.gen(num, 0, false).e);
                    ("map_or", vec![d, self.closure(&[(some, false)], num, true, 1)], num)
                }
                2 => ("is_some_and", vec![self.closure(&[(some, false)], b, true, 1)], b),
                3 => ("filter", vec![self.closure(&[(Ty::Ref(lt(some)), false)], b, true, 1)], t),
                4 => ("or_else", vec![self.closure(&[], t, true, 1)], t),
                _ => ("unwrap_or_else", vec![self.closure(&[], some, true, 1)], some),
            }
        } else {
            match self.rng.weighted(&[50.0, 20.0, 15.0, 15.0]) {
                0 => ("map_err", vec![self.closure(&[(v[1], false)], v[1], false, 1)], t),
                1 => ("unwrap_or_else", vec![self.closure(&[(v[1], false)], some, true, 1)], some),
                2 => ("map", vec![self.closure(&[(some, false)], some, false, 1)], t),
                _ => {
                    let d = self.quiet(|g| g.gen(num, 0, false).e);
                    ("map_or", vec![d, self.closure(&[(some, false)], num, true, 1)], num)
                }
            }
        };
        let e = self.meth(x.e, m, args);
        self.declare(ret, X { iv: self.inv(ret), ..val(e) }, out, false);
        Some(())
    }
    /// `items(s).a(..).b(..)`.
    fn walk(&mut self, s: E, steps: Vec<(S, Vec<E>)>) -> E {
        self.need_steps();
        let f = self.path(Item::Support("items"));
        self.callee(f);
        let mut e = E::Call(f, vec![s]);
        for (m, a) in steps {
            e = self.meth(e, m, a);
        }
        e
    }
    fn need_steps(&mut self) {
        if !self.uses.iter().any(|u| u.1.contains(&"Steps as _")) {
            self.uses.push(("crate".into(), vec!["Steps as _"]));
        }
    }
    fn closure_slice(&mut self, out: &mut Vec<St>) -> R<()> {
        let mut p = self.rng.pick(&ELEMS);
        self.afford(64, 25)?;
        let s = self.slice(Ty::P(p), 1);
        self.hold(&s);
        let mut steps: Vec<(S, Vec<E>)> = vec![];
        let b = Ty::P(P::Bool);
        if self.rng.pct(35) {
            steps.push(("kept", vec![self.closure(&[(Ty::Ref(lt(Ty::P(p))), false)], b, true, 64)]));
        }
        if self.rng.pct(45) {
            let to = self.rng.pick(&ELEMS);
            steps.push(("mapped", vec![self.closure(&[(Ty::P(p), false)], Ty::P(to), false, 64)]));
            p = to;
        }
        let t = Ty::P(p);
        let mut ret = b;
        match self.rng.below(5) {
            0 => steps.push(("any_of", vec![self.closure(&[(t, false)], b, true, 64)])),
            1 => steps.push(("all_of", vec![self.closure(&[(t, false)], b, true, 64)])),
            2 => {
                ret = t;
                let d = self.quiet(|g| g.gen(t, 0, false).e);
                steps.push(("first_or", vec![d, self.closure(&[(t, false)], b, true, 64)]));
            }
            _ => {
                ret = Ty::P(self.rng.pick(&ELEMS));
                let d = self.quiet(|g| g.gen(ret, 0, false).e);
                steps.push(("folded", vec![d, self.closure(&[(ret, false), (t, false)], ret, true, 64)]));
            }
        }
        let e = self.walk(s.e.clone(), steps);
        self.release(&s);
        self.declare(ret, X { iv: self.inv(ret), ..val(e) }, out, false);
        Some(())
    }
    fn closure_taker(&mut self, out: &mut Vec<St>) -> R<()> {
        if self.x.takers.is_empty() {
            return None;
        }
        self.afford(8, 25)?;
        let i = self.rng.below(self.x.takers.len());
        let (f, kind, q) = (self.x.takers[i].name, self.x.takers[i].kind, self.x.takers[i].p);
        let p = Ty::P(q);
        self.callee(f);
        let u = Ty::P(P::Usize);
        let (e, ret) = match kind {
            0 => {
                let n = self.quiet(|g| g.gen(u, 1, true).e);
                (E::Call(f, vec![n, self.closure(&[(p, false)], p, true, 8)]), Ty::P(P::U64))
            }
            1 => {
                let n = self.quiet(|g| g.gen(u, 1, true).e);
                // Not a name that `n` uses, which comes after it in the text.
                let (name, i) = loop {
                    let r = self.sum_var(q);
                    if !format!("{n:?}").contains(&format!("A(\"{}\")", r.0)) {
                        break r;
                    }
                    self.locals.pop();
                };
                let c = self.closure(&[(p, false)], p, true, 8);
                let E::Clo(ps, body) = c else { unreachable!() };
                let set = E::Asg("=", E::A(name).bx(), body);
                out.append(&mut self.pre);
                let start = self.lit(format!("0{}", q.name()));
                out.push(St::Let(leak(format!("mut {name}")), None, Some(start)));
                out.push(St::Ex(E::Call(f, vec![n, E::Clo(ps, set.bx())]), true));
                self.locals[i].fz = 0;
                return Some(());
            }
            2 => {
                let (a, b) = self.quiet(|g| (g.gen(p, 1, false).e, g.gen(p, 1, true).e));
                (E::Call(f, vec![a, b, self.closure(&[(p, false)], Ty::P(P::Bool), true, 1)]), p)
            }
            _ => {
                let (a, b) = self.quiet(|g| (g.boolean(1, false), g.gen(p, 1, false).e));
                (E::Call(f, vec![a, b, self.closure(&[], p, true, 1)]), p)
            }
        };
        self.declare(ret, X { iv: self.inv(ret), ..val(e) }, out, false);
        Some(())
    }

    // ---- owning types ----

    fn own_path(&mut self, name: S) -> S {
        self.extra_names();
        if self.uses.iter().any(|u| u.0 == "crate::owning" && u.1.contains(&name)) {
            return name;
        }
        if !self.taken.insert(name) {
            return leak(format!("crate::owning::{name}"));
        }
        match self.uses.iter_mut().find(|u| u.0 == "crate::owning") {
            Some(u) => u.1.push(name),
            None => self.uses.push(("crate::owning".into(), vec![name])),
        }
        name
    }
    fn own_ty(&mut self, t: O) -> String {
        match t {
            O::Text => self.own_path("Text").into(),
            O::List(p) => format!("{}<{}>", self.own_path("List"), p.name()),
            O::Item(i) => self.x.owners[i].name.into(),
            O::Boxed(i) => format!("{}<{}>", self.own_path("Own"), self.x.owners[i].name),
            O::Group(i) => format!("{}<{}>", self.own_path("List"), self.x.owners[i].name),
        }
    }
    fn own_pick(&mut self) -> O {
        let n = self.x.owners.len();
        match self.rng.weighted(&[3.0, 3.0, 3.0, 1.5, 1.5]) {
            2 if n > 0 => O::Item(self.rng.below(n)),
            3 if n > 0 => O::Boxed(self.rng.below(n)),
            4 if n > 0 => O::Group(self.rng.below(n)),
            0 | 3 => O::Text,
            _ => O::List(self.rng.pick(&ELEMS)),
        }
    }
    fn owner(&mut self) {
        self.extra_names();
        let name = World::fresh(&mut self.taken, || names::type_name(&mut self.rng));
        let elem = self.rng.pick(&ELEMS);
        let p = elem.name();
        let drops = self.rng.pct((DROP_IMPLS / OWNER_TYPES * 100.0) as usize);
        let (text, list) = (self.own_path("Text"), self.own_path("List"));
        let n = self.x.owners.len();
        // Fields: name, type, initial value, what it adds to the sum.
        let mut f: Vec<(S, String, String, String)> = vec![("count", "usize".into(), "count".into(), "self.count as u64".into())];
        if self.rng.pct(60) {
            let t = names::sentence(&mut self.rng, 2);
            f.push(("title", text.into(), format!("{text}::from(\"{t}\")"), "self.title.hash()".into()));
        }
        f.push(("items", format!("{list}<{p}>"), format!("{list}::of((count & 63) as {p})"), "self.items.len() as u64".into()));
        if n > 0 && self.rng.pct(50) {
            let o = self.x.owners[self.rng.below(n)].name;
            if self.rng.pct(50) {
                f.push(("inner", o.into(), format!("{o}::new(count / 2)"), "self.inner.total()".into()));
            } else {
                let (own, opt) = (self.own_path("Own"), "crate::Opt");
                f.push(("next", format!("{opt}<{own}<{o}>>"), format!("if count & 1 == 0 {{\n                {opt}::None\n            }} else {{\n                {opt}::Some({own}::new({o}::new(count / 2)))\n            }}"),
                    format!("match &self.next {{\n                {opt}::Some(next) => next.get().total(),\n                {opt}::None => 1,\n            }}")));
            }
        }
        for i in (1..f.len()).rev() {
            f.swap(i, self.rng.below(i + 1));
        }
        let mut s = format!("pub struct {name} {{\n");
        for x in &f {
            s += &format!("    {}: {},\n", x.0, x.1);
        }
        s += &format!("}}\n\nimpl {name} {{\n    pub fn new(count: usize) -> {name} {{\n        {name} {{\n");
        for x in &f {
            s += &if x.0 == x.2 { format!("            {},\n", x.0) } else { format!("            {}: {},\n", x.0, x.2) };
        }
        s += "        }\n    }\n\n    pub fn total(&self) -> u64 {\n        let mut sum = 0u64;\n";
        for x in &f {
            s += &format!("        sum = sum.rotate_left(5) ^ {};\n", if x.3.starts_with("match") { format!("({})", x.3) } else { x.3.clone() });
        }
        s = s.replace("sum.rotate_left(5)", "sum.wrapping_mul(31)");
        s += &format!("        sum\n    }}\n\n    pub fn note(&mut self, value: {p}) {{\n        if self.items.len() < 40 {{\n            self.items.push(value);\n        }}\n    }}\n");
        if !drops {
            s += &format!("\n    pub fn into_items(self) -> {list}<{p}> {{\n        self.items\n    }}\n");
        }
        s += "}\n\n";
        if drops {
            s += &format!("impl Drop for {name} {{\n    fn drop(&mut self) {{\n        crate::owning::trace(self.count as u64);\n    }}\n}}\n\n");
        }
        self.code_lines += s.lines().filter(|l| !l.is_empty()).count();
        self.x.text += &s;
        self.x.owners.push(Owner { name, elem, drops });
    }
    fn own_fn(&mut self) {
        let what = [What::Take, What::Look, What::Turn, What::Make][self.rng.weighted(&[5.0, 1.5, 3.0, 2.5])];
        let t = self.own_pick();
        let name = self.extra_fn_name();
        // Any fn without type parameters: its context is empty.
        self.cur = self.w.fns.iter().position(|f| f.of == Some(SINK_ID) && f.name == "finish").unwrap() as FnId;
        let number = matches!(what, What::Take | What::Look);
        self.start(0, false, None, if number { Ty::P(P::U64) } else { Ty::Unit }, 1500);
        self.x.no_return = !number;
        let params: Vec<P> = (0..if what == What::Make { 1 + self.rng.below(2) } else { self.rng.below(3) }).map(|_| self.rng.pick(&ELEMS)).collect();
        let ty = self.own_ty(t);
        let mut ps = vec![];
        if what != What::Make {
            let x = self.fresh_name();
            let m = what != What::Look && self.rng.pct(30);
            ps.push(format!("{}{x}: {}{ty}", if m { "mut " } else { "" }, if what == What::Look { "&" } else { "" }));
            self.own_push(x, t, m, what == What::Look);
        }
        for &p in &params {
            let x = self.fresh_name();
            ps.push(format!("{x}: {}", p.name()));
            let i = self.push(x, Ty::P(p), false);
            self.locals[i].param = true;
        }
        let ret = match what {
            What::Take | What::Look => "u64".into(),
            What::Turn => ty.clone(),
            What::Make => format!("crate::Res<{ty}, crate::SinkError>"),
        };
        let one = format!("pub fn {name}({}) -> {ret} {{", ps.join(", "));
        let mut s = if one.len() <= 100 { one } else { format!("pub fn {name}(\n    {},\n) -> {ret} {{", ps.join(",\n    ")) };
        let head = lines_of(&s) + 2;
        let mut left = self.rng.range(1, 14) as i32;
        let mut stmts = vec![];
        if what == What::Make {
            self.hit(K::If);
            self.hit(K::Return);
            let c = self.cond(1);
            stmts.push(St::Ex(E::If(c.bx(), Block { stmts: vec![St::Ex(E::Ret(Some(E::A("crate::Res::Err(crate::SinkError::Full)").bx())), true)], tail: None }, None), false));
        }
        while left > 0 {
            self.stmt(left, &mut stmts);
            left -= self.flush(&mut stmts, &mut s, 4).max(1);
        }
        self.hoist = false;
        let e = if number {
            let a = self.gen(Ty::P(P::U64), 1, false).e;
            match self.own_find(|_| true) {
                Some(i) => {
                    let b = self.own_num(i);
                    self.b(K::Bit, "^", b, a)
                }
                None => a,
            }
        } else {
            let e = match self.own_find(|x| x.t == t && !x.by_ref) {
                Some(i) if self.own_movable(i) => self.own_move(i),
                _ => self.own_make(t, 1),
            };
            if what == What::Make { E::Call("crate::Res::Ok", vec![e]) } else { e }
        };
        stmts.push(St::Ex(e, false));
        self.flush(&mut stmts, &mut s, 4);
        self.code_lines += head;
        s += "\n}\n\n";
        self.x.text += &s;
        self.x.no_return = false;
        self.x.fns.push(OwnFn { name, what, t, params, cost: self.spent + 40 });
    }

    /// Declares an owned variable. Its type hides it from everything but the fns here.
    fn own_push(&mut self, name: S, t: O, is_mut: bool, by_ref: bool) -> usize {
        self.x.vars += !by_ref as usize;
        let i = self.push(name, Ty::Unit, is_mut);
        self.locals[i].fz = 1;
        self.locals[i].own = Some(Owned { t, depth: self.loops.len(), by_ref });
        i
    }
    fn own_find(&mut self, ok: impl Fn(&Owned) -> bool) -> R<usize> {
        let v: Vec<usize> = (0..self.locals.len()).filter(|&i| !self.locals[i].dead && self.locals[i].own.as_ref().is_some_and(&ok)).collect();
        (!v.is_empty()).then(|| v[v.len() - 1 - self.rng.zipf(v.len())])
    }
    fn own_movable(&self, i: usize) -> bool {
        self.locals[i].own.is_some_and(|x| !x.by_ref && x.depth == self.loops.len())
    }
    fn own_move(&mut self, i: usize) -> E {
        // Also after a move on some paths only.
        self.locals[i].dead = true;
        self.hit(K::Path);
        E::A(self.locals[i].name)
    }
    fn own_part(&mut self, i: usize) -> E {
        self.hit(K::Path);
        E::A(self.locals[i].name)
    }
    /// A number (u64) from an owned value.
    fn own_measure(&mut self, t: O, e: E) -> E {
        match t {
            O::Text => self.meth(e, "hash", vec![]),
            O::Item(_) => self.meth(e, "total", vec![]),
            O::Boxed(_) => {
                let e = self.meth(e, "get", vec![]);
                self.meth(e, "total", vec![])
            }
            O::List(_) | O::Group(_) => {
                let e = self.meth(e, "len", vec![]);
                self.hit(K::Cast);
                E::C(e.bx(), "u64")
            }
        }
    }
    fn own_num(&mut self, i: usize) -> E {
        let e = self.own_part(i);
        self.own_measure(self.locals[i].own.unwrap().t, e)
    }
    /// A new value.
    fn own_make(&mut self, t: O, d: i32) -> E {
        self.spent += self.mult * 60;
        let ty = |g: &mut Self, s: S| g.own_path(s);
        match t {
            O::Text => {
                let p = ty(self, "Text");
                if self.rng.pct(65) {
                    let n = self.rng.range(1, 3) as usize;
                    let s = names::sentence(&mut self.rng, n);
                    let l = self.lit(format!("\"{s}\""));
                    let f = leak(format!("{p}::from"));
                    self.callee(f);
                    E::Call(f, vec![l])
                } else {
                    let x = self.quiet(|g| g.gen(Ty::P(P::U64), d, true).e);
                    let f = leak(format!("{p}::number"));
                    self.callee(f);
                    E::Call(f, vec![x])
                }
            }
            O::List(p) => {
                let l = ty(self, "List");
                let x = self.quiet(|g| g.gen(Ty::P(p), d, true).e);
                let f = leak(format!("{l}::<{}>::of", p.name()));
                self.callee(f);
                E::Call(f, vec![x])
            }
            O::Item(i) => {
                let x = self.quiet(|g| g.gen(Ty::P(P::Usize), d, true).e);
                let f = leak(format!("{}::new", self.x.owners[i].name));
                self.callee(f);
                E::Call(f, vec![x])
            }
            O::Boxed(i) | O::Group(i) => {
                let f = if matches!(t, O::Boxed(_)) { ty(self, "Own") } else { ty(self, "List") };
                let x = match self.own_find(|x| x.t == O::Item(i) && !x.by_ref) {
                    Some(j) if self.own_movable(j) => self.own_move(j),
                    _ => self.own_make(O::Item(i), d),
                };
                let f = leak(format!("{f}::{}", if matches!(t, O::Boxed(_)) { "new" } else { "of" }));
                self.callee(f);
                E::Call(f, vec![x])
            }
        }
    }
    /// A call of one of the fns above, or nothing if there is none for the type.
    fn own_call(&mut self, what: What, t: Option<O>, first: impl FnOnce(&mut Self, O) -> E) -> R<(E, O)> {
        let left = self.cap.saturating_sub(self.spent);
        let v: Vec<usize> = (0..self.x.fns.len()).filter(|&i| {
            let f = &self.x.fns[i];
            f.what == what && t.is_none_or(|t| t == f.t) && f.cost * self.mult < left
        }).collect();
        if v.is_empty() {
            return None;
        }
        let i = v[self.rng.below(v.len())];
        let (name, t, cost) = (self.x.fns[i].name, self.x.fns[i].t, self.x.fns[i].cost);
        self.spent += cost * self.mult;
        self.callee(name);
        let mut a = if what == What::Make { vec![] } else { vec![first(self, t)] };
        for p in self.x.fns[i].params.clone() {
            a.push(self.quiet(|g| g.gen(Ty::P(p), 1, true).e));
        }
        Some((E::Call(name, a), t))
    }
    fn own_number(&mut self, e: E, out: &mut Vec<St>) {
        self.declare(Ty::P(P::U64), int(e, P::U64.full()), out, false);
    }
    fn own_let(&mut self, t: O, e: E, out: &mut Vec<St>) {
        let name = self.fresh_name();
        let m = self.rng.pct(45);
        out.append(&mut self.pre);
        out.push(St::Let(if m { leak(format!("mut {name}")) } else { name }, None, Some(e)));
        self.own_push(name, t, m, false);
    }
    fn own_stmt(&mut self, budget: i32, out: &mut Vec<St>) -> R<()> {
        self.afford(1, 400)?;
        let few = (self.x.vars as f64) < OWNED_VARS * (self.code_lines as f64 + 20.0) && self.rng.pct(50);
        if few {
            match self.rng.weighted(&[5.0, if self.can_return() { 5.0 } else { 0.0 }, 3.0]) {
                1 => {
                    // The desugared `?`.
                    let (e, t) = self.own_call(What::Make, None, |_, _| E::A(""))?;
                    let (ok, err) = (self.path(Item::Variant(RES_ID, 0)), self.path(Item::Variant(RES_ID, 1)));
                    let hoist = std::mem::replace(&mut self.hoist, false);
                    let n0 = self.locals.len();
                    let x = self.fresh_name();
                    self.hit(K::Match);
                    self.hit(K::Path);
                    self.hit(K::Return);
                    let r = if self.ret == Ty::Unit { None } else { Some(self.result(1, true).bx()) };
                    self.locals.truncate(n0);
                    self.hoist = hoist;
                    let arms = vec![
                        Arm { pat: leak(format!("{ok}({x})")), guard: None, body: E::A(x) },
                        Arm { pat: leak(format!("{err}(_)")), guard: None, body: E::Ret(r) },
                    ];
                    self.own_let(t, E::Match(e.bx(), arms), out);
                    return Some(());
                }
                2 => {
                    let i = self.own_find(|x| !x.by_ref)?;
                    if self.own_movable(i) {
                        let t = self.locals[i].own.unwrap().t;
                        let (e, t) = self.own_call(What::Turn, Some(t), |g, _| g.own_move(i))?;
                        self.own_let(t, e, out);
                        return Some(());
                    }
                }
                _ => {}
            }
            let t = self.own_pick();
            let e = self.own_make(t, 1);
            self.own_let(t, e, out);
            return Some(());
        }
        match self.rng.weighted(&[25.0, 25.0, 30.0, 50.0, 6.0, if budget >= 6 { 12.0 } else { 0.0 }, 5.0, 8.0]) {
            0 => {
                let i = self.own_find(|_| true)?;
                let e = self.own_num(i);
                self.own_number(e, out);
            }
            1 => {
                // Changed in place.
                let i = self.own_mutable()?;
                let t = self.locals[i].own.unwrap().t;
                let e = self.own_part(i);
                let (m, a) = match t {
                    O::Text => ("append", self.quiet(|g| g.gen(Ty::P(P::U64), 1, true).e)),
                    O::List(p) => ("push", self.quiet(|g| g.gen(Ty::P(p), 1, true).e)),
                    O::Item(k) => ("note", self.quiet(|g| g.gen(Ty::P(g.x.owners[k].elem), 1, true).e)),
                    O::Boxed(k) => {
                        let x = self.quiet(|g| g.gen(Ty::P(g.x.owners[k].elem), 1, true).e);
                        let e = self.meth(e, "get_mut", vec![]);
                        let e = self.meth(e, "note", vec![x]);
                        out.push(St::Ex(e, true));
                        return Some(());
                    }
                    O::Group(k) => ("push", match self.own_find(|x| x.t == O::Item(k) && !x.by_ref) {
                        Some(j) if self.own_movable(j) => self.own_move(j),
                        _ => self.own_make(O::Item(k), 1),
                    }),
                };
                self.spent += self.mult * 10;
                let e = self.meth(e, m, vec![a]);
                out.push(St::Ex(e, true));
            }
            2 => {
                // Moved into a call, or a new value for it.
                let i = self.own_find(|x| !x.by_ref).filter(|&i| self.own_movable(i));
                let t = i.map(|i| self.locals[i].own.unwrap().t);
                let (e, _) = self.own_call(What::Take, t, |g, t| match i {
                    Some(i) => g.own_move(i),
                    None => g.own_make(t, 1),
                })?;
                self.own_number(e, out);
            }
            3 => {
                // A temporary.
                let t = self.own_pick();
                let x = self.own_make(t, 1);
                let e = self.own_measure(t, x);
                self.own_number(e, out);
            }
            4 => {
                let i = self.own_mutable()?;
                let t = self.locals[i].own.unwrap().t;
                self.own_movable(i).then_some(())?;
                let e = self.own_make(t, 1);
                if self.locals[i].dead {
                    return None;
                }
                let x = self.own_part(i);
                self.hit(K::Assign);
                out.push(St::Ex(E::Asg("=", x.bx(), e.bx()), true));
            }
            5 => {
                let i = self.own_mutable()?;
                let O::Group(k) = self.locals[i].own.unwrap().t else { return None };
                let l = self.own_part(i);
                let e = self.meth(l, "pop", vec![]);
                let some = self.path(Item::Variant(OPT_ID, 1));
                let n0 = self.locals.len();
                let x = self.fresh_name();
                self.own_push(x, O::Item(k), false, false);
                self.hit(K::IfLet);
                let b = self.block(budget.min(10) - 2, None);
                self.locals.truncate(n0);
                out.push(St::Ex(E::If(E::Let(leak(format!("{some}({x})")), e.bx()).bx(), b, None), false));
            }
            6 => {
                let i = self.own_find(|x| !x.by_ref)?;
                let O::Item(k) = self.locals[i].own.unwrap().t else { return None };
                if self.x.owners[k].drops || !self.own_movable(i) {
                    return None;
                }
                let e = self.own_move(i);
                let e = self.meth(e, "into_items", vec![]);
                self.own_let(O::List(self.x.owners[k].elem), e, out);
            }
            _ => {
                let i = self.own_find(|_| true)?;
                let x = self.locals[i].own.unwrap();
                let (e, _) = self.own_call(What::Look, Some(x.t), |g, _| {
                    let e = g.own_part(i);
                    if x.by_ref {
                        return e;
                    }
                    g.hit(K::Ref);
                    E::U("&", e.bx())
                })?;
                self.own_number(e, out);
            }
        }
        Some(())
    }
    fn own_mutable(&mut self) -> R<usize> {
        let i = self.own_find(|x| !x.by_ref)?;
        self.locals[i].is_mut.then_some(i)
    }

    /// One statement of the options, if one is due.
    fn extra_stmt(&mut self, budget: i32, out: &mut Vec<St>) -> bool {
        if self.level >= 100 {
            return false;
        }
        let lines = self.code_lines as f64 + 20.0;
        let cfg = &self.w.cfg;
        if cfg.macros {
            if let Some(k) = self.macro_due(lines) {
                if self.macro_stmt(k, budget, out).is_some() {
                    self.x.macros.count[k] += 1.0;
                    return true;
                }
                out.append(&mut self.pre);
            }
        }
        if cfg.numbers && (self.x.calls as f64) < NUMBER_CALLS * lines && self.rng.pct(45) && self.number_stmt(out).is_some() {
            return true;
        }
        if cfg.closures && (self.x.closures as f64) < CLOSURES * lines && self.rng.pct(45) && self.closure_stmt(out).is_some() {
            return true;
        }
        if cfg.drops && self.rng.pct(45) && self.own_stmt(budget, out).is_some() {
            return true;
        }
        // What a failed attempt hoisted is valid by itself.
        out.append(&mut self.pre);
        false
    }
}

const OPT_ID: AdtId = 0;
const RES_ID: AdtId = 1;
const SINK_ID: AdtId = 3;

fn fits_plain(w: &World, t: Ty) -> bool {
    matches!(t, Ty::Adt(a) if matches!(w.generic(a), Some((OPT_ID | RES_ID, _))))
}
