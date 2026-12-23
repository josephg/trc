//! Fns, and the expressions and statements in them. An expression is made for a type, out of what is in scope.
use super::layout::{line, BLOCK, BODY, BRACE, DOT, END, PAREN, SEP};
use super::*;

/// Lines of a fn: the row "code lines per fn" of SPEC 13.2.
const SIZE: &[(f64, f64)] = &[(0.0, 3.0), (0.25, 3.0), (0.5, 6.0), (0.75, 11.0), (0.9, 24.0), (0.95, 38.0), (0.99, 88.0), (0.999, 287.0), (1.0, 900.0)];

#[derive(Clone)]
pub struct V {
    pub s: String,
    pub t: T,
    pub set: bool,
    /// A local that can be moved out of.
    pub own: bool,
    pub off: bool,
    /// An index or a counter: `+ 1` is no overflow.
    pub small: bool,
}
/// A place: as a value, before a dot, before `.clone()`.
#[derive(Clone)]
struct P { val: String, recv: String, cl: String, t: T, root: usize }
struct It { s: String, item: T, de: bool, exact: bool }

pub struct G<'a> {
    pub w: &'a mut World,
    pub r: &'a mut Rng,
    pub vars: Vec<V>,
    pub used: HashSet<String>,
    /// The type whose impl this is in.
    pub me: Option<usize>,
    pub ret: T,
    /// `?` and `return` are possible (not in closures).
    pub leave: bool,
    /// What the expression is for says its type.
    pub known: bool,
    /// Nothing borrowed may be changed.
    pub frozen: usize,
    /// No calls of fns of the program: bodies whose cost nobody counts.
    pub cheap: bool,
    pub deep: usize,
    pub cost: u64,
    pub mult: u64,
}

pub fn atom(e: &str) -> String {
    let mut d = 0;
    let mut plain = !e.starts_with(['&', '*', '-', '!', '|']);
    for c in e.chars() { match c { '(' | '[' | '{' => d += 1, ')' | ']' | '}' => d -= 1, ' ' | '?' if d == 0 && c == ' ' => plain = false, _ => {} } }
    if plain { e.into() } else { format!("({e})") }
}
/// For the head of `if`, `match`, `while` and `for`, where a struct literal needs brackets.
fn head(e: &str) -> String {
    let (mut d, mut bad) = (0, false);
    for c in e.chars() { match c { '(' | '[' => d += 1, ')' | ']' => d -= 1, '{' if d == 0 => bad = true, _ => {} } }
    if bad { format!("({e})") } else { e.into() }
}
fn args(v: &[String]) -> String { if v.is_empty() { "()".into() } else { format!("({PAREN}{}{END})", v.join(&format!(",{SEP}"))) } }
fn fields(v: &[String]) -> String { format!("{{{BRACE}{}{END}}}", v.join(&format!(",{SEP}"))) }
fn is_int(t: &T) -> bool { matches!(t, T::I(_)) }

impl<'a> G<'a> {
    pub fn new(w: &'a mut World, r: &'a mut Rng) -> G<'a> {
        G { w, r, vars: vec![], used: ["self", "out", "std", "core", "crate"].iter().map(|s| s.to_string()).collect(), me: None, ret: T::Unit, leave: false, known: true, frozen: 0, cheap: false, deep: 0, cost: 4, mult: 1 }
    }
    pub fn var(&mut self, s: &str, t: T) { self.vars.push(V { s: s.into(), t, set: false, own: false, off: false, small: false }); }
    pub fn local(&mut self) -> String { let s = self.w.word_not(self.r, &mut self.used); s }
    fn with<X>(&mut self, known: bool, f: impl FnOnce(&mut Self) -> X) -> X { let old = std::mem::replace(&mut self.known, known); let x = f(self); self.known = old; x }

    // ---- places
    fn expand(&self, p: P, d: usize, all: &mut Vec<P>) {
        match &p.t {
            T::Ref(u) => { let n = if matches!(p.cl.as_str(), c if c.starts_with("(*")) { format!("(*{}", &p.cl[1..]) } else { format!("(*{})", p.cl) };
                // `x.clone()` on `x: &U` is a `U`; one more reference needs a star.
                let cl = if matches!(**u, T::Ref(_)) { n } else { p.cl.clone() };
                self.expand(P { val: format!("*{}", p.val), recv: p.recv.clone(), cl, t: (**u).clone(), root: p.root }, d, all); }
            T::Bx(u) | T::Rc(u) => { let v = format!("*{}", p.val); self.expand(P { cl: format!("({v})"), val: v, recv: p.recv.clone(), t: (**u).clone(), root: p.root }, d, all); }
            T::Adt(a) if d > 0 => { let mut one = |n: &str, t: &T| { let s = format!("{}.{n}", p.recv); self.expand(P { val: s.clone(), recv: s.clone(), cl: s, t: t.clone(), root: p.root }, d - 1, all); };
                match &self.w.adts[*a].kind { Kind::Struct(fs) => for (n, t) in fs { one(n, t) }, Kind::New(t) => one("0", t), _ => {} } }
            T::Tup(a, b) if d > 0 => for (n, t) in [("0", a), ("1", b)] { let s = format!("{}.{n}", p.recv); self.expand(P { val: s.clone(), recv: s.clone(), cl: s, t: (**t).clone(), root: p.root }, d - 1, all); },
            _ => {}
        }
        all.push(p);
    }
    fn places(&self) -> Vec<P> {
        let mut all = vec![];
        let from = self.vars.len().saturating_sub(14);
        for (i, v) in self.vars.iter().enumerate() { if !v.off && (i >= from || i < 4) { self.expand(P { val: v.s.clone(), recv: v.s.clone(), cl: v.s.clone(), t: v.t.clone(), root: i }, 2, &mut all); } }
        all
    }
    /// One of them, late ones more often.
    fn some<'p>(&mut self, v: &[&'p P]) -> Option<&'p P> { if v.is_empty() { None } else { Some(v[v.len() - 1 - self.r.zipf(v.len())]) } }
    fn place(&mut self, f: impl Fn(&World, &T) -> bool) -> Option<P> {
        let all = self.places();
        let v: Vec<&P> = all.iter().filter(|p| f(self.w, &p.t)).collect();
        self.some(&v).cloned()
    }
    fn value(&mut self, p: &P) -> Option<String> { if self.w.copy(&p.t) { Some(p.val.clone()) } else if self.w.clone(&p.t) { Some(format!("{}.clone()", p.cl)) } else { None } }
    fn place_of(&mut self, t: &T) -> Option<P> {
        // `&dyn A` is no argument for `&impl A`.
        if matches!(t, T::Has(_)) { return None; }
        self.place(|_, u| u == t || matches!((t, u), (T::Str, T::Stat)))
    }

    // ---- values
    pub fn int(&mut self, ty: S) -> String {
        let n = match self.r.weighted(&[50.0, 25.0, 15.0, 7.0]) { 0 => self.r.below(3).to_string(), 1 => self.r.range(2, 32).to_string(), 2 => self.r.range(8, 127).to_string(), _ => if ty == "u8" || ty.starts_with('i') { format!("0x{:x}", self.r.below(128)) } else { format!("0x{:x}", self.r.below(0xffff)) } };
        if self.known { n } else { format!("{n}{ty}") }
    }
    fn text(&mut self) -> String { let n = 1 + self.r.zipf(5); let s = names::sentence(self.r, n); if self.r.pct(60) { format!("\"{}\"", s.to_lowercase()) } else { format!("\"{s}\"") } }
    pub fn all(&mut self, ts: &[T], d: usize) -> Vec<String> { self.with(true, |g| ts.iter().map(|t| g.expr(t, d)).collect()) }
    /// Out of nothing, as small as possible.
    pub fn make(&mut self, t: &T) -> String {
        match t {
            T::I(s) => self.int(s), T::F64 => format!("{}.{}{}", self.r.below(50), self.r.below(100), if self.known { "" } else { "f64" }), T::Bool => self.r.pick(&["true", "false"]).into(), T::Char => format!("'{}'", (b'a' + self.r.below(26) as u8) as char), T::Unit => "()".into(),
            T::Stat | T::Str => self.text(), T::String => if self.r.pct(20) { "String::new()".into() } else { let s = self.text(); if self.r.pct(40) { format!("{s}.to_string()") } else { format!("String::from({s})") } },
            T::Adt(a) => self.make_adt(*a, 0),
            T::Opt(t) => if self.known && self.r.pct(50) { "None".into() } else { format!("Some({})", self.make(t)) },
            T::Res(t, e) => { let v = self.make(t); if self.known { format!("Ok({v})") } else { let (a, b) = (self.w.text(t), self.w.adt(*e)); format!("Ok::<{a}, {b}>({v})") } }
            T::Vec(t) => if self.known && self.r.pct(88) { "Vec::new()".into() } else { format!("vec![{}]", self.make(t)) },
            T::Sl(t) => format!("&[{}]", self.make(t)), T::Arr(t, n) => if self.w.copy(t) { format!("[{}; {n}]", self.make(t)) } else { let v: Vec<String> = (0..*n).map(|_| self.make(t)).collect(); format!("[{}]", v.join(", ")) },
            T::Ref(t) => format!("&{}", self.make(t)), T::Tup(a, b) => format!("({}, {})", self.make(a), self.make(b)), T::Bx(t) => format!("Box::new({})", self.make(t)), T::Rc(t) => format!("Rc::new({})", self.make(t)),
            T::Map(a, b) => if self.known { "BTreeMap::new()".into() } else { let (a, b) = (self.w.text(a), self.w.text(b)); format!("BTreeMap::<{a}, {b}>::new()") },
            T::Dyn(tr) => { let a = self.implementor(*tr); let v = self.with(true, |g| g.make_adt(a, 0)); if self.known { format!("Box::new({v})") } else { format!("(Box::new({v}) as Box<dyn {}>)", self.w.tr(*tr)) } }
            T::Has(tr) => { let a = self.implementor(*tr); format!("&{}", self.make_adt(a, 0)) }
            T::Out => "out".into(), T::Iter(_) => unreachable!(),
        }
    }
    fn implementor(&mut self, tr: usize) -> usize { let w = &*self.w; let v: Vec<usize> = w.traits[tr].impls.iter().copied().filter(|&a| w.sees(a)).collect(); let v = if v.is_empty() { w.traits[tr].impls.clone() } else { v }; /* The first one has no field that needs a later one: ends the recursion. */ if self.deep > 1 { *self.w.traits[tr].impls.iter().min().unwrap() } else { v[self.r.zipf(v.len())] } }
    fn make_adt(&mut self, a: usize, d: usize) -> String { self.deep += 1; let s = self.make_adt_(a, d); self.deep -= 1; s }
    fn make_adt_(&mut self, a: usize, d: usize) -> String {
        let name = if self.me == Some(a) && self.r.pct(70) { "Self".to_string() } else { self.w.adt(a) };
        let x = &self.w.adts[a];
        let (default, new) = (x.default, x.new.clone());
        if default && self.r.pct(60) { return format!("{name}::default()"); }
        if let Some(ps) = new { if self.r.pct(92) { let v = if d == 0 { self.with(true, |g| ps.iter().map(|t| g.make(t)).collect::<Vec<_>>()) } else { self.all(&ps, d - 1) }; return format!("{name}::new{}", args(&v)); } }
        let one = |g: &mut Self, t: &T| g.with(true, |g| if d == 0 { g.make(t) } else { g.expr(t, d - 1) });
        match &self.w.adts[a].kind {
            Kind::New(t) => { let t = t.clone(); format!("{name}({})", one(self, &t)) }
            Kind::Struct(fs) => {
                let fs = fs.clone();
                let keep = if default && fs.len() > 2 && self.r.pct(50) { 1 + self.r.below(2) } else { fs.len() };
                let mut v: Vec<String> = fs[..keep].iter().map(|(n, t)| { let e = one(self, t); if e == *n { e } else { format!("{n}: {e}") } }).collect();
                if keep < fs.len() { v.push(format!("..{name}::default()")); return format!("{name} {}", fields(&v)).replace(&format!("default(){END}"), &format!("default(){END}")); }
                format!("{name} {}", fields(&v))
            }
            Kind::Enum(vs) => {
                let vs = vs.clone();
                let units: Vec<&String> = vs.iter().filter(|v| matches!(v.1, Payload::Unit)).map(|v| &v.0).collect();
                if !units.is_empty() && (d == 0 || self.r.pct(55)) { let u = units[self.r.below(units.len())].clone(); return format!("{name}::{u}"); }
                let (n, p) = &vs[self.r.below(vs.len())];
                match p { Payload::Unit => format!("{name}::{n}"), Payload::Tuple(ts) => { let v: Vec<String> = ts.iter().map(|t| one(self, t)).collect(); format!("{name}::{n}{}", args(&v)) } Payload::Fields(fs) => { let v: Vec<String> = fs.iter().map(|(f, t)| { let e = one(self, t); if e == *f { e } else { format!("{f}: {e}") } }).collect(); format!("{name}::{n} {}", fields(&v)) } }
            }
        }
    }

    // ---- calls
    fn afford(&self, c: u64) -> bool { !self.cheap && self.cost + c * self.mult < 30_000 }
    fn call_of(&mut self, f: usize, d: usize, stay: bool) -> Option<String> {
        let x = self.w.fns[f].clone();
        if !self.afford(x.cost) || x.recv == Recv::Mut || x.params.contains(&T::Out) && !self.vars.iter().any(|v| v.t == T::Out && !v.off) { return None; }
        let at = match (x.adt, x.recv) {
            (None, _) => { self.w.uses(&x.name, x.m); x.name.clone() }
            (Some(a), Recv::None) => format!("{}::{}", if self.me == Some(a) && self.r.pct(80) { "Self".into() } else { self.w.adt(a) }, x.name),
            (Some(a), k) => {
                let p = self.place(|_, t| *t == T::Adt(a));
                if k == Recv::Own && !self.w.adts[a].copy { return None; }
                match p { Some(p) => format!("{}{DOT}.{}", p.recv, x.name), None if stay || d == 0 || self.r.pct(60) => return None, None => { let e = self.with(false, |g| g.make_adt(a, d - 1)); format!("{}.{}", atom(&e), x.name) } }
            }
        };
        self.cost += x.cost * self.mult;
        self.w.fns[f].called = true;
        let v = self.all(&x.params, d.saturating_sub(1));
        Some(format!("{at}{}", args(&v)))
    }
    fn call(&mut self, t: &T, d: usize, stay: bool) -> Option<String> {
        if self.cheap { return None; }
        let v = self.w.by_ret.get(t)?;
        let n = v.len();
        // People call what they have the arguments for.
        let mut c: Vec<(usize, usize)> = (0..6).map(|_| self.w.by_ret[t][n - 1 - self.r.zipf(n)]).map(|f| (f, f)).collect();
        for x in &mut c { let ps = self.w.fns[x.1].params.clone(); x.0 = ps.iter().filter(|t| **t != T::Out && self.place_of(t).is_none()).count(); }
        c.sort_by_key(|x| x.0);
        for (_, f) in c.drain(..3) { if let Some(e) = self.call_of(f, d, stay) { return Some(e); } }
        None
    }
    /// A method of a trait of the program.
    fn trait_call(&mut self, t: &T, d: usize) -> Option<String> {
        if self.cheap { return None; }
        let mut v = vec![];
        for p in self.places() {
            let trs = match &p.t { T::Has(x) | T::Dyn(x) => vec![*x], T::Adt(a) => self.w.adts[*a].traits.clone(), _ => continue };
            for tr in trs { for m in &self.w.traits[tr].methods { if m.2 == *t { v.push((p.recv.clone(), tr, m.clone())); } } }
        }
        if v.is_empty() || !self.afford(60) { return None; }
        let (recv, tr, m) = v.swap_remove(self.r.below(v.len()));
        self.w.tr(tr);
        self.cost += 60 * self.mult;
        let a = self.all(&m.1, d.saturating_sub(1));
        Some(format!("{recv}{DOT}.{}{}", m.0, args(&a)))
    }

    // ---- expressions
    /// Of the place or literal kind, with a type of its own, for the left of a dot or an operator.
    fn typed(&mut self, t: &T, d: usize) -> String {
        if self.r.pct(80) || d == 0 { if let Some(p) = self.place_of(t) { return p.recv_or_val(); } }
        let e = self.with(false, |g| if d == 0 { g.make(t) } else { g.expr(t, d - 1) });
        atom(&e)
    }
    fn operand(&mut self, t: &T, d: usize) -> String {
        if self.r.pct(75) || d == 0 { if let Some(p) = self.place_of(t) { return p.val; } }
        let e = self.with(false, |g| if d == 0 { g.make(t) } else { g.expr(t, d - 1) });
        atom(&e)
    }
    fn lit(&mut self, t: &T) -> String { self.with(true, |g| g.make(t)) }

    /// A constant that can be seen from here.
    fn a_const(&mut self, t: &T) -> Option<String> {
        let c: Vec<(String, usize)> = self.w.seen_consts.iter().filter(|c| c.1 == *t).map(|c| (c.0.clone(), c.2)).collect();
        if c.is_empty() { return None; }
        let c = &c[self.r.below(c.len())]; self.w.uses(&c.0, c.1); Some(c.0.clone())
    }
    pub fn expr(&mut self, t: &T, d: usize) -> String {
        // `?` is more frequent than any operator.
        if self.leave && d > 0 && self.r.pct(30) { if let Some(e) = self.try_expr(t, d) { return e; } }
        if self.r.pct(if d == 0 { 93 } else { 52 }) { if let Some(p) = self.place_of(t) { if let Some(e) = self.value(&p) { return e; } } }
        // Values come from fns more than they are written out.
        if d == 0 { if self.deep == 0 && matches!(t, T::Adt(_) | T::String | T::Vec(_)) && self.r.pct(60) { self.deep = 1; let e = self.call(t, 0, true); self.deep = 0; if let Some(e) = e { return e; } } if matches!(t, T::I(_) | T::Stat | T::F64) && self.r.pct(45) { if let Some(c) = self.a_const(t) { return c; } } return self.make(t); }
        if self.r.pct(46) { if let Some(e) = self.call(t, d, false) { return e; } }
        if self.r.pct(20) { if let Some(e) = self.trait_call(t, d) { return e; } }
        if self.known && self.r.pct(3) && !matches!(t, T::Ref(_) | T::Str | T::Sl(_) | T::Has(_) | T::Out | T::Unit) {
            let c = self.cond(d - 1);
            let (a, b) = (self.expr(t, d - 1), self.expr(t, d - 1));
            return format!("if {} {{{BODY}{a}{END}}} else {{{BODY}{b}{END}}}", head(&c));
        }
        if self.r.pct(3) && !matches!(t, T::Ref(_) | T::Str | T::Sl(_) | T::Has(_) | T::Out | T::Unit | T::Opt(_) | T::Res(..)) { if let Some(e) = self.of_opt(t, d) { return e; } }
        if self.known && self.r.pct(4) { if let Some(c) = self.a_const(t) { return c; } }
        match t {
            T::I(s) => self.int_expr(s, d),
            T::F64 => match self.r.below(6) { 0 => { let p = self.place(|_, t| is_int(t)); p.map_or("1.0f64".into(), |p| format!("{} as f64", p.val)) } 1 => format!("{} * {}", self.operand(t, d - 1), self.lit(t)), 2 => format!("{} + {}", self.operand(t, d - 1), self.operand(t, d - 1)), 3 => format!("{}.{}()", self.typed_f(d), self.r.pick(&["sqrt", "abs", "floor", "round"])), 4 => format!("{}.max({})", self.typed_f(d), self.lit(t)), _ => self.make(t) },
            T::Bool => self.cond(d),
            T::Char => { if let Some(p) = self.place(|_, t| matches!(t, T::Str | T::Stat | T::String)) { return format!("{}{DOT}.chars(){DOT}.{}{DOT}.unwrap_or('{}')", p.recv, self.r.pick(&["next()", "last()", "nth(2)", "next_back()"]), self.r.pick(&['x', '_', ' '])); } self.make(t) }
            T::Stat => self.make(t),
            T::Str => self.str_expr(d),
            T::String => match self.r.below(4) {
                0 | 1 => { let e = self.str_expr(d); if e.starts_with("&*") { format!("String::from(&{}[..])", &e[2..]) } else if e.starts_with('&') && !e.ends_with(']') { format!("{}.clone()", &e[1..]) } else if e.starts_with('&') { format!("String::from({e})") } else { format!("{}.to_string()", atom(&e)) } }
                2 if self.known => { let e = self.text(); format!("{e}.into()") }
                3 => { let n = 1 + self.r.below(2); let (f, a) = self.message(n); format!("format!({PAREN}{f}{a}{END})") }
                _ => self.make(t),
            },
            T::Adt(a) => self.adt_expr(*a, d),
            T::Opt(u) => self.opt_expr(u, d),
            T::Res(u, e) => { let (u, e) = ((**u).clone(), *e);
                if self.r.pct(35) { let o = self.with(false, |g| g.opt_expr(&u, d)); let x = self.with(true, |g| g.make_adt(e, 0)); return if self.r.pct(50) { format!("{}{DOT}.ok_or({x})", atom(&o)) } else { format!("{}{DOT}.ok_or_else(|| {x})", atom(&o)) }; }
                if !self.known { return self.make(t); }
                if self.r.pct(12) { let x = self.make_adt(e, 1); return format!("Err({x})"); }
                format!("Ok({})", self.expr(&u, d - 1)) }
            T::Vec(u) => {
                if self.r.pct(22) { if let Some(e) = self.collected(u, d) { return e; } }
                if self.r.pct(70) { return if self.known { "Vec::new()".into() } else { let u = self.w.text(u); format!("Vec::<{u}>::new()") }; }
                let v: Vec<String> = (0..self.r.range(1, 4)).map(|_| self.expr(u, d - 1)).collect();
                format!("vec![{PAREN}{}{END}]", v.join(&format!(",{SEP}")))
            }
            T::Sl(u) => { let u = (**u).clone();
                if let Some(p) = self.place(|_, t| matches!(t, T::Vec(x) | T::Arr(x, _) if **x == u)) { return match self.r.below(5) { 0 => format!("&{0}[..{0}.len() / 2]", p.recv), 1 => format!("&{0}[{0}.len().min({1})..]", p.recv, self.r.range(1, 3)), _ => format!("&{}", p.val) }; }
                self.make(t) }
            T::Arr(u, n) => { let v: Vec<String> = (0..*n).map(|_| self.expr(u, 0)).collect(); format!("[{}]", v.join(", ")) }
            T::Ref(u) => { if let Some(p) = self.place_of(u) { return format!("&{}", p.val); } format!("&{}", self.expr(u, d - 1)) }
            T::Tup(a, b) => format!("({}, {})", self.expr(a, d - 1), self.expr(b, d - 1)),
            T::Bx(u) => format!("Box::new({})", self.expr(u, d - 1)), T::Rc(u) => format!("Rc::new({})", self.expr(u, d - 1)),
            T::Has(tr) => { let tr = *tr; if let Some(p) = self.place(|w, t| matches!(t, T::Adt(a) if w.adts[*a].traits.contains(&tr))) { return format!("&{}", p.val); } self.make(t) }
            _ => self.make(t),
        }
    }
    /// A format string and what goes into it: `"..: {}", x`.
    fn message(&mut self, n: usize) -> (String, String) {
        let k = 1 + self.r.below(3);
        let mut f = names::sentence(self.r, k).to_lowercase();
        let mut a = String::new();
        for i in 0..n {
            let Some(p) = self.place(|w, t| w.debug(t) && *t != T::Unit) else { break };
            f += [": ", " ", ", ", " = "][if i == 0 { 0 } else { 1 + self.r.below(3) }];
            let how = if !self.w.display(&p.t) { self.r.pick(&[":?", ":?", ":?", ":#?"]) } else { match &p.t { T::I(_) if p.val == p.recv => self.r.pick(&["", "", "", "", "", ":?", ":#x", ":04", ":>6"]), T::F64 => self.r.pick(&["", ":.2", ":.3"]), T::Str | T::Stat | T::String => self.r.pick(&["", "", "", ":?", ":<8"]), _ => "" } };
            // A name can stand in the string.
            if self.r.pct(45) && p.recv.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') && p.recv != "self" { let _ = write!(f, "{{{}{how}}}", p.recv); } else { let _ = write!(f, "{{{how}}}"); let _ = write!(a, ",{SEP}{}", p.recv); }
        }
        (format!("\"{f}\""), a)
    }
    fn typed_f(&mut self, d: usize) -> String { if let Some(p) = self.place_of(&T::F64) { if !p.val.starts_with('*') { return p.val; } return format!("({})", p.val); } let _ = d; format!("{}_f64", self.lit(&T::F64)) }
    fn adt_expr(&mut self, a: usize, d: usize) -> String {
        let ops = self.w.adts[a].ops.clone();
        if !ops.is_empty() && self.r.pct(45) { let op = ops[self.r.below(ops.len())]; if op.len() == 1 && op != "!" { let t = T::Adt(a); return format!("{} {op} {}", self.operand(&t, d - 1), self.operand(&t, d - 1)); } }
        if self.r.pct(12) { let v: Vec<usize> = self.w.from.iter().filter(|x| x.1 == a).map(|x| x.0).collect(); if let Some(&f) = v.iter().min() { let e = self.with(true, |g| g.expr(&T::Adt(f), 0)); return if self.known { format!("{}.into()", atom(&e)) } else { format!("{}::from({e})", self.w.adt(a)) }; } }
        self.make_adt(a, d)
    }
    fn str_expr(&mut self, d: usize) -> String {
        let p = self.place(|_, t| matches!(t, T::Str | T::Stat | T::String));
        let Some(p) = p else { return self.make(&T::Str) };
        let s = &p.recv;
        match self.r.below(9) {
            0 | 1 => format!("{s}.{}()", self.r.pick(&["trim", "trim_start", "trim_end"])),
            2 => format!("&{s}[..{s}.len() / {}]", self.r.range(2, 4)),
            3 => format!("&{s}[{s}.len() / {}..]", self.r.range(2, 4)),
            4 => { let c = self.with(false, |g| g.make(&T::Char)); format!("{s}{DOT}.split({c}){DOT}.next(){DOT}.unwrap_or(\"\")") }
            5 => format!("{s}.strip_{}({}).unwrap_or({})", self.r.pick(&["prefix", "suffix"]), self.r.pick(&["\"the\"", "'a'", "\"x\""]), if p.t == T::String { "\"\"".into() } else { p.val.clone() }),
            _ => if p.t == T::String { if self.r.pct(50) || d == 0 { format!("{s}.as_str()") } else { format!("&*{s}") } } else { p.val.clone() },
        }
    }
    /// Unsigned and signed the same: nothing here can overflow or divide by zero.
    fn int_expr(&mut self, s: S, d: usize) -> String {
        let t = T::I(s);
        // Nobody calculates with two numbers.
        if self.r.pct(80) && self.place_of(&t).is_none() { return match self.call(&t, d, false) { Some(e) if self.r.pct(70) => e, _ => self.make(&t) }; }
        let w = |x: bool, n: f64| if x { n } else { 0.0 };
        let big = ["u32", "u64", "usize"].contains(&s);
        match self.r.weighted(&[8.0, w(s == "usize", 18.0), 5.0, 6.0, 2.0, 2.5, 1.6, 1.0, w(big, 1.2), w(s == "usize", 0.8), 0.8, w(s == "usize", 16.0)]) {
            0 => if self.r.pct(70) { if let Some(p) = self.place_of(&t) { return p.val; } self.make(&t) } else { self.make(&t) },
            1 => { if let Some(p) = self.place(|_, t| matches!(t, T::Vec(_) | T::Sl(_) | T::Str | T::Stat | T::String | T::Map(..) | T::Arr(..))) { let e = format!("{}.len()", p.recv); return match self.r.below(8) { 0 => format!("{e} + 1"), 1 => format!("{e} / 2"), 2 => format!("{e}.min({})", self.r.range(2, 20)), _ => e }; } self.make(&t) }
            2 => if let Some(p) = self.place(|_, u| is_int(u) && *u != t || matches!(u, T::Bool | T::Char)) {
                let from = match &p.t { T::I(s) => *s, T::Bool => "bool", _ => "char" };
                let up = matches!((from, s), ("u8", "u16" | "u32" | "u64" | "usize" | "i32" | "i64") | ("u16", "u32" | "u64" | "usize" | "i32" | "i64") | ("u32", "u64" | "i64") | ("i32", "i64") | ("bool", _) | ("char", "u32" | "u64"));
                if up && from != "char" && self.r.pct(40) { if self.known && self.r.pct(60) { format!("{}.into()", if p.val.starts_with('*') { format!("({})", p.val) } else { p.val }) } else { format!("{s}::from({})", p.val) } } else { format!("{} as {s}", p.val) } } else { self.make(&t) },
            3 => { let v: Vec<String> = self.vars.iter().filter(|v| v.small && !v.off && v.t == t).map(|v| v.s.clone()).collect(); if !v.is_empty() { return format!("{} {} {}", v[self.r.below(v.len())], self.r.pick(&["+", "+", "*"]), self.r.range(1, 3)); }
                let a = self.operand(&t, d - 1); match self.r.below(4) { 0 => format!("{a} % {} + 1", self.r.range(3, 60)), 1 => format!("{a} / {}", self.r.range(2, 16)), 2 => format!("{a} / 2 + {} / 2", self.operand(&t, 0)), _ => format!("{a} - {a} / 2") } }
            4 => { let a = self.operand(&t, d - 1); let op = self.r.pick(&["&", "|", "^", ">>", "&"]); if op == ">>" { format!("{a} >> {}", self.r.range(1, 7)) } else { let b = if self.r.pct(50) { self.lit(&t) } else { self.operand(&t, 0) }; format!("{a} {op} {b}") } }
            5 => { let a = match self.place_of(&t) { Some(p) if self.r.pct(75) => atom(&p.val), _ => { let e = self.with(false, |g| g.expr(&t, d - 1)); atom(&e) } }; let m = self.r.pick(&["wrapping_add", "saturating_sub", "max", "min", "saturating_add", "wrapping_mul", "max", "min"]); let b = self.with(true, |g| g.expr(&t, d - 1)); format!("{a}{DOT}.{m}({b})") }
            6 => { let a = self.typed(&t, d - 1); let m = self.r.pick(&["checked_add", "checked_sub", "checked_mul", "checked_div"]); let b = self.with(true, |g| g.expr(&t, 0)); format!("{a}{DOT}.{m}({b}){DOT}.{}", if self.r.pct(70) { format!("unwrap_or({})", self.lit(&t)) } else { "unwrap_or_default()".into() }) }
            7 => { let Some(it) = self.iter(d - 1) else { return self.make(&t) }; let (p, n) = self.param(&it.item, false); let e = self.closed(|g| g.with(false, |g| g.expr(&t, d - 1))); self.done(n); format!("{}{DOT}.map(|{p}| {e}){DOT}.{}{DOT}.unwrap_or({})", it.s, self.r.pick(&["max()", "min()", "last()", "next()"]), self.lit(&t)) }
            8 => { let Some(it) = self.iter(d - 1) else { return self.make(&t) }; let acc = self.local(); let (p, n) = self.param(&it.item, false); let e = self.closed(|g| g.operand(&t, d - 1)); self.done(n); if self.r.pct(50) { format!("{}{DOT}.map(|{p}| {e} % 100){DOT}.sum::<{s}>()", it.s) } else { format!("{}{DOT}.fold(0{s}, |{acc}, {p}| {acc}.wrapping_mul(31) ^ {e})", it.s) } }
            9 => { let Some(it) = self.iter(d - 1) else { return self.make(&t) }; if self.r.pct(50) { format!("{}{DOT}.count()", it.s) } else { let (p, n) = self.param(&it.item, false); let c = self.closed(|g| g.cond(d - 1)); self.done(n); format!("{}{DOT}.position(|{p}| {c}){DOT}.unwrap_or(0)", it.s) } }
            10 => { if let Some(p) = self.place(|_, t| matches!(t, T::Str | T::Stat | T::String)) { return format!("{}{DOT}.parse::<{s}>(){DOT}.{}", p.recv, if self.r.pct(50) { format!("unwrap_or({})", self.lit(&t)) } else { "unwrap_or_default()".into() }); } self.make(&t) }
            _ => { let Some(p) = self.place(|_, u| matches!(u, T::Vec(x) | T::Sl(x) | T::Arr(x, _) if **x == T::I("usize"))) else { return self.make(&t) }; if let T::Arr(_, n) = p.t { let i = self.operand(&t, 0); if self.r.pct(50) { format!("{}[{}]", p.recv, self.r.below(n)) } else { format!("{}[{i} % {n}]", p.recv) } } else { format!("{}{DOT}.first(){DOT}.copied(){DOT}.unwrap_or({})", p.recv, self.lit(&t)) } }
        }
    }
    pub fn cond(&mut self, d: usize) -> String {
        if self.r.pct(17) { let (a, b) = (self.cond(d.saturating_sub(1)), self.cond(d.saturating_sub(1))); for (x, y) in [(&a, &b), (&b, &a)] { if x == "true" || x == "false" { return y.clone(); } } let f = |s: &str| if s.contains("||") || s.contains("if ") || s.contains("&&") { format!("({s})") } else { s.to_string() }; return format!("{} {} {}", f(&a), self.r.pick(&["&&", "&&", "||"]), f(&b)); }
        if d > 0 && self.r.pct(16) { if let Some(e) = self.call(&T::Bool, d, false) { return if self.r.pct(20) { format!("!{e}") } else { e }; } }
        if d > 0 && self.r.pct(10) { if let Some(e) = self.trait_call(&T::Bool, d) { return e; } }
        let Some(p) = self.place(|_, t| !matches!(t, T::Unit | T::Has(_) | T::Out | T::Dyn(_) | T::Rc(_) | T::Bx(_))) else { return self.make(&T::Bool) };
        let not = if self.r.pct(25) { "!" } else { "" };
        match &p.t {
            T::Bool => format!("{not}{}", p.val),
            T::I(_) => { if d > 0 && self.r.pct(50) { if let Some(e) = self.call(&T::Bool, d, false) { return e; } } let op = self.r.pick(&["==", "!=", "<", ">", "==", ">=", "<="]); let b = if self.r.pct(35) { self.lit(&p.t) } else { self.operand(&p.t, d.saturating_sub(1)) }; format!("{} {op} {b}", p.val) }
            T::F64 => format!("{} {} {}", p.val, self.r.pick(&["<", ">"]), self.lit(&p.t)),
            T::Char => { let c = self.recv_star(&p); match self.r.below(4) { 0 => format!("{} == {}", p.val, self.make(&T::Char)), 1 => format!("matches!({}, 'a'..='z' | '_')", p.val), _ => format!("{not}{c}.{}()", self.r.pick(&["is_ascii_digit", "is_alphabetic", "is_whitespace", "is_ascii_uppercase"])) } }
            T::Str | T::Stat | T::String => match self.r.below(6) { 0 | 1 => format!("{not}{}.is_empty()", p.recv), 2 => { let s = self.text(); format!("{not}{}.starts_with({s})", p.recv) } 3 => format!("{not}{}.contains({})", p.recv, self.make(&T::Char)), 4 => { let s = self.text(); if p.t == T::String { format!("{} == {s}", p.val) } else { format!("{} == {s}", p.val) } } _ => format!("{}.len() > {}", p.recv, self.r.range(1, 20)) },
            T::Vec(u) | T::Sl(u) | T::Arr(u, _) => { let u = (**u).clone(); if d > 0 && self.r.pct(16) { let (q, n) = self.param(&T::Ref(bx(u)), false); let c = self.closed(|g| g.cond(d - 1)); self.done(n); format!("{}.iter().{}(|{q}| {c})", p.recv, self.r.pick(&["any", "all", "any"])) } else if self.w.eq(&u) && self.r.pct(25) { let e = self.with(true, |g| g.expr(&u, 0)); format!("{not}{}.contains(&{})", p.recv, e) } else if self.r.pct(60) { format!("{not}{}.is_empty()", p.recv) } else { format!("{}.len() {} {}", p.recv, self.r.pick(&["<", ">", "=="]), self.r.range(1, 9)) } }
            T::Map(..) => { let k = self.operand(&T::I("u32"), 0); format!("{not}{}.contains_key(&{k})", p.recv) }
            T::Opt(u) => { let u = (**u).clone(); if d > 0 && self.w.copy(&u) && self.r.pct(30) { let (q, n) = self.param(&u, false); let c = self.closed(|g| g.cond(d - 1)); self.done(n); format!("{}.is_some_and(|{q}| {c})", self.recv_star(&p)) } else { format!("{}.{}()", p.recv, self.r.pick(&["is_some", "is_none"])) } }
            T::Res(..) => format!("{}.{}()", p.recv, self.r.pick(&["is_ok", "is_err"])),
            T::Adt(a) => { let a = *a; if let Kind::Enum(vs) = &self.w.adts[a].kind { let vs = vs.clone(); let n = self.w.adt(a); let mut pat = |g: &mut Self| { let v = &vs[g.r.below(vs.len())]; format!("{n}::{}{}", v.0, match v.1 { Payload::Unit => "", Payload::Tuple(_) => "(..)", _ => " { .. }" }) }; let one = pat(self); /* Without Copy ours takes `*p == E::A` for a move: EXPERIMENTS 43. */ if self.w.eq(&p.t) && self.w.copy(&p.t) && !one.ends_with([')', '}']) && self.r.pct(50) { return format!("{} {} {one}", p.val, self.r.pick(&["==", "!="])); } return if self.r.pct(35) && vs.len() > 1 { let two = pat(self); if two == one { format!("{not}matches!({}, {one})", p.val) } else { format!("{not}matches!({}, {one} | {two})", p.val) } } else { format!("{not}matches!({}, {one})", p.val) }; }
                if self.w.ord(&p.t) && self.r.pct(50) { let e = self.operand(&p.t, 0); return format!("{} {} {}", p.val, self.r.pick(&["<", ">", "<="]), e); }
                if self.w.eq(&p.t) && (self.w.copy(&p.t) || !matches!(&self.w.adts[a].kind, Kind::Enum(vs) if vs.iter().all(|v| matches!(v.1, Payload::Unit)))) { let e = self.operand(&p.t, 0); return format!("{} == {e}", p.val); } self.make(&T::Bool) }
            T::Tup(..) if self.w.eq(&p.t) => { let e = self.operand(&p.t, 0); format!("{} == {e}", p.val) }
            _ => self.make(&T::Bool),
        }
    }
    /// Before a dot, where the method takes the value itself.
    fn recv_star(&mut self, p: &P) -> String { p.recv.clone() }

    // ---- closures and iterators
    /// Declares what a closure gets, and says how it is written; `done` with the second takes it away again.
    fn param(&mut self, t: &T, outer: bool) -> (String, usize) {
        let n = self.vars.len();
        let s = self.pattern(t, outer);
        (s, n)
    }
    fn pattern(&mut self, t: &T, _outer: bool) -> String {
        match t {
            T::Tup(a, b) if self.r.pct(85) => { let (a, b) = ((**a).clone(), (**b).clone()); format!("({}, {})", self.pattern(&a, false), self.pattern(&b, false)) }
            T::Ref(u) if self.w.copy(u) && !matches!(**u, T::Ref(_)) && self.r.pct(30) => { let u = (**u).clone(); let s = self.local(); self.var(&s, u); format!("&{s}") }
            _ => { let s = self.local(); self.var(&s, t.clone()); s }
        }
    }
    fn done(&mut self, n: usize) { for v in self.vars.split_off(n) { self.used.remove(&v.s); } }
    /// In a closure there is no `?` of the fn, and what it does is done several times.
    fn closed<X>(&mut self, f: impl FnOnce(&mut Self) -> X) -> X {
        let (leave, mult) = (std::mem::replace(&mut self.leave, false), self.mult);
        self.mult *= 6;
        let x = f(self);
        self.leave = leave; self.mult = mult;
        x
    }
    fn source(&mut self, d: usize) -> Option<It> {
        if d > 0 && self.r.pct(12) { for t in [T::I("u32"), T::I("usize")] { if let Some(s) = self.call(&T::Iter(bx(t.clone())), 1, true) { return Some(It { s, item: t, de: false, exact: false }); } } }
        let p = self.place(|_, t| matches!(t, T::Vec(_) | T::Sl(_) | T::Arr(..) | T::Map(..)));
        let p = if p.is_none() || self.r.pct(12) { let q = self.place(|_, t| matches!(t, T::Str | T::Stat | T::String)); q.or(p) } else { p };
        if p.is_none() || self.r.pct(8) { let n = p.filter(|_| self.r.pct(50)).map_or_else(|| format!("{}usize", self.r.range(2, 9)), |p| format!("{}.len()", p.recv)); return Some(It { s: format!("(0..{n})"), item: T::I("usize"), de: true, exact: false }); }
        let p = p?;
        let s = &p.recv;
        Some(match &p.t {
            T::Vec(u) | T::Sl(u) | T::Arr(u, _) => It { s: format!("{s}.iter()"), item: T::Ref(u.clone()), de: true, exact: true },
            T::Map(k, v) => if self.r.pct(60) { It { s: format!("{s}.values()"), item: T::Ref(v.clone()), de: false, exact: false } } else { It { s: format!("{s}.iter()"), item: T::Tup(bx(T::Ref(k.clone())), bx(T::Ref(v.clone()))), de: false, exact: false } },
            _ => match self.r.below(6) { 0 | 1 => It { s: format!("{s}.chars()"), item: T::Char, de: true, exact: false }, 2 | 3 => It { s: format!("{s}.bytes()"), item: T::I("u8"), de: true, exact: false }, 4 => It { s: format!("{s}.split('{}')", self.r.pick(&[' ', 'e', ','])), item: T::Str, de: false, exact: false }, _ => It { s: format!("{s}.split_whitespace()"), item: T::Str, de: false, exact: false } },
        })
    }
    /// With up to three adapters.
    fn iter(&mut self, d: usize) -> Option<It> {
        let mut it = self.source(d)?;
        for _ in 0..self.r.weighted(&[66.0, 26.0, 6.0, 2.0]) {
            let copied = matches!(&it.item, T::Ref(u) if self.w.copy(u) && !matches!(**u, T::Ref(_)));
            let cloned = matches!(&it.item, T::Ref(u) if self.w.clone(u) && !matches!(**u, T::Ref(_)));
            let w = |x: bool, n: f64| if x { n } else { 0.0 };
            match self.r.weighted(&[20.0, 14.0, 9.0, 6.0, w(it.de, 6.0), 5.0, 5.0, w(copied, 7.0), w(cloned && !copied, 4.0), 6.0, 2.0, w(matches!(it.item, T::Ref(_)) && it.exact, 4.0)]) {
                0 => { let t = match self.r.below(5) { 0 | 1 => self.w.int(self.r), 2 => T::Bool, _ => self.w.some_type(self.r, 0) }; let (p, n) = self.param(&it.item, false); let e = self.closed(|g| g.with(false, |g| g.expr(&t, d.min(1)))); self.done(n); it.s += &format!("{DOT}.map(|{p}| {e})"); it.item = t; }
                1 => { let (p, n) = self.param(&T::Ref(bx(it.item.clone())), false); let c = self.closed(|g| g.cond(d.min(1))); self.done(n); it.s += &format!("{DOT}.filter(|{p}| {c})"); it.exact = false; }
                2 => { it.s += &format!("{DOT}.enumerate()"); it.item = T::Tup(bx(T::I("usize")), bx(it.item)); it.de &= it.exact; }
                3 => { let Some(o) = self.source(0) else { continue }; it.s += &format!("{DOT}.zip({})", o.s.strip_suffix(".iter()").filter(|s| o.exact && !s.contains('(')).map_or(o.s.clone(), |s| format!("{s}.iter()"))); it.item = T::Tup(bx(it.item), bx(o.item)); it.exact &= o.exact; it.de = it.exact; }
                4 => it.s += &format!("{DOT}.rev()"),
                5 => { it.s += &format!("{DOT}.take({})", self.r.range(2, 12)); it.de &= it.exact; }
                6 => { it.s += &format!("{DOT}.skip({})", self.r.range(1, 3)); it.de &= it.exact; }
                k @ (7 | 8) => { it.s += &format!("{DOT}.{}()", if k == 7 && self.r.pct(70) { "copied" } else { "cloned" }); if let T::Ref(u) = it.item { it.item = *u; } }
                9 => { let t = match self.r.below(3) { 0 => self.w.int(self.r), _ => self.w.some_type(self.r, 0) }; let (p, n) = self.param(&it.item, false); let c = self.closed(|g| { let c = g.cond(0); let e = g.with(false, |g| g.expr(&t, d.min(1))); if g.r.pct(50) { format!("{}.then(|| {e})", atom(&c)) } else { format!("if {} {{{BODY}Some({e}){END}}} else {{{BODY}None{END}}}", head(&c)) } }); self.done(n); it.s += &format!("{DOT}.filter_map(|{p}| {c})"); it.item = t; it.exact = false; }
                10 => { let (p, n) = self.param(&T::Ref(bx(it.item.clone())), false); let c = self.closed(|g| g.cond(0)); self.done(n); it.s += &format!("{DOT}.take_while(|{p}| {c})"); it.exact = false; it.de = false; }
                _ => { let T::Ref(u) = it.item.clone() else { continue }; let Some(p) = self.place(|_, t| matches!(t, T::Vec(x) | T::Sl(x) | T::Arr(x, _) if *x == u)) else { continue }; it.s += &format!("{DOT}.chain({}.iter())", p.recv); it.exact = false; }
            }
        }
        Some(it)
    }
    fn collected(&mut self, u: &T, d: usize) -> Option<String> {
        let it = self.iter(d - 1)?;
        let end = if self.known { "collect()" } else { "collect::<Vec<_>>()" };
        if it.item == *u { return Some(format!("{}{DOT}.{end}", it.s)); }
        if matches!(&it.item, T::Ref(x) if **x == *u) && self.w.clone(u) { return Some(format!("{}{DOT}.cloned(){DOT}.{end}", it.s)); }
        let (p, n) = self.param(&it.item, false);
        let e = self.closed(|g| g.with(false, |g| g.expr(u, d - 1)));
        self.done(n);
        // A constructor or fn with one parameter needs no closure.
        if let Some(f) = e.strip_suffix(&format!("({p})")) { if !f.contains(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != ':') { return Some(format!("{}{DOT}.map({f}){DOT}.{end}", it.s)); } }
        Some(format!("{}{DOT}.map(|{p}| {e}){DOT}.{end}", it.s))
    }
    /// `Option<u>` in `known` or unknown surroundings: never a bare `None` in the latter.
    fn opt_expr(&mut self, u: &T, d: usize) -> String {
        if self.r.pct(30) { if let Some(e) = self.call(&T::Opt(bx(u.clone())), d, false) { return e; } }
        if self.r.pct(30) { if let Some(p) = self.place_of(&T::Opt(bx(u.clone()))) { if let Some(e) = self.value(&p) { return e; } } }
        if self.r.pct(35) && !matches!(u, T::Ref(_)) {
            if let Some(p) = self.place(|_, t| matches!(t, T::Vec(x) | T::Sl(x) | T::Arr(x, _) if **x == *u)) {
                let c = if self.w.copy(u) { "copied" } else if self.w.clone(u) { "cloned" } else { "" };
                if !c.is_empty() { let how = match self.r.below(4) { 0 => "first()".into(), 1 => "last()".into(), 2 => { let i = self.with(true, |g| g.expr(&T::I("usize"), 0)); format!("get({i})") } _ => { let (q, n) = self.param(&T::Ref(bx(T::Ref(bx(u.clone())))), false); let b = self.closed(|g| g.cond(d.min(1))); self.done(n); format!("iter(){DOT}.find(|{q}| {b})") } }; return format!("{}{DOT}.{how}{DOT}.{c}()", p.recv); }
            }
        }
        match u {
            T::I(s) if self.r.pct(40) => { let a = self.typed(u, d.saturating_sub(1)); let b = self.with(true, |g| g.expr(u, 0)); return format!("{a}.{}({b})", self.r.pick(&["checked_add", "checked_sub", "checked_mul"])).replace("self.checked", "self.checked").to_string() + if s.is_empty() { "x" } else { "" }; }
            T::Char if self.r.pct(60) => if let Some(p) = self.place(|_, t| matches!(t, T::Str | T::Stat | T::String)) { return format!("{}.chars().next()", p.recv); },
            _ => {}
        }
        // From an option of something else.
        if d > 0 && self.r.pct(22) { if let Some((o, t)) = self.any_opt(d - 1, false) {
            let (p, n) = self.param(&t, false);
            let e = self.closed(|g| { let e = g.with(false, |g| g.expr(u, d - 1)); if g.r.pct(20) { let c = g.cond(0); format!("and_then(|{p}| {}.then(|| {e}))", atom(&c)) } else { format!("map(|{p}| {e})") } });
            self.done(n);
            return format!("{o}{DOT}.{e}");
        } }
        if d > 0 && self.r.pct(20) { let c = self.cond(0); let e = self.closed(|g| g.with(false, |g| g.expr(u, d - 1))); return format!("{}.then(|| {e})", atom(&c)); }
        if self.known && self.r.pct(20) { return "None".into(); }
        let e = if d == 0 { self.make(u) } else { self.expr(u, d - 1) };
        format!("Some({e})")
    }
    /// An option of whatever there is, with what is in it. `stay`: it may only borrow from places.
    fn any_opt(&mut self, d: usize, stay: bool) -> Option<(String, T)> {
        for _ in 0..4 {
            match self.r.below(8) {
                0 | 1 => if let Some(p) = self.place(|_, t| matches!(t, T::Opt(_))) { let T::Opt(u) = p.t.clone() else { unreachable!() }; return Some(if self.w.copy(&p.t) { (atom(&p.val), *u) } else { (format!("{}.as_ref()", p.recv), T::Ref(u)) }); },
                2 | 3 => if let Some(p) = self.place(|_, t| matches!(t, T::Vec(_) | T::Sl(_))) { let (T::Vec(u) | T::Sl(u)) = p.t.clone() else { unreachable!() }; let how = match self.r.below(4) { 0 => "first()".into(), 1 => "last()".into(), 2 => { let i = self.with(true, |g| g.expr(&T::I("usize"), 0)); format!("get({i})") } _ => { let (q, n) = self.param(&T::Ref(bx(T::Ref(u.clone()))), false); let b = self.closed(|g| g.cond(d.min(1))); self.done(n); format!("iter(){DOT}.find(|{q}| {b})") } }; return Some((format!("{}{DOT}.{how}", p.recv), T::Ref(u))); },
                4 => if let Some(p) = self.place(|_, t| matches!(t, T::Map(..))) { let T::Map(k, v) = p.t.clone() else { unreachable!() }; if self.vars.iter().all(|v| v.t != T::Out) || !stay { let k = self.with(true, |g| g.make(&k)); return Some((format!("{}.get(&{k})", p.recv), T::Ref(v))); } },
                5 | 6 => { let mut v: Vec<T> = self.w.by_ret.keys().filter(|t| matches!(t, T::Opt(u) if !matches!(**u, T::Ref(_) | T::Str))).cloned().collect(); if v.is_empty() { continue; } v.sort_by_cached_key(|t| format!("{t:?}")); let t = v.swap_remove(self.r.below(v.len())); if let Some(e) = self.call(&t, d + 1, stay) { let T::Opt(u) = t else { unreachable!() }; return Some((e, *u)); } }
                _ => if let Some(p) = self.place(|_, t| matches!(t, T::Str | T::Stat)) { return Some(match self.r.below(3) { 0 => (format!("{}.chars().next()", p.recv), T::Char), 1 => (format!("{}.strip_prefix({})", p.recv, self.make(&T::Char)), T::Str), _ => (format!("{}.find({})", p.recv, self.make(&T::Char)), T::I("usize")) }); },
            }
        }
        None
    }
    /// `t` out of an option: `unwrap_or`, `map_or`, `unwrap`.
    fn of_opt(&mut self, t: &T, d: usize) -> Option<String> {
        if self.r.pct(45) {
            let (o, u) = self.any_opt(d - 1, false)?;
            let (p, n) = self.param(&u, false);
            let e = self.closed(|g| g.with(false, |g| g.expr(t, d - 1)));
            self.done(n);
            let v = self.with(false, |g| g.make(t));
            return Some(format!("{o}{DOT}.map_or({v}, |{p}| {e})"));
        }
        let o = self.with(false, |g| g.opt_expr(t, d));
        let o = atom(&o);
        Some(match self.r.below(4) { 0 => format!("{o}{DOT}.unwrap_or_else(|| {})", self.closed(|g| g.lit(t))), 1 if self.w.default(t) => format!("{o}{DOT}.unwrap_or_default()"), _ => format!("{o}{DOT}.unwrap_or({})", self.lit(t)) })
    }
    /// `f(..)?` with whatever type it has.
    fn question(&mut self) -> Option<(String, T)> {
        let ret = self.ret.clone();
        let mut v: Vec<T> = self.w.by_ret.keys().filter(|t| match (t, &ret) { (T::Res(_, x), T::Res(_, e)) => x == e || self.w.from.contains(&(*x, *e)), (T::Opt(_), T::Opt(_)) => true, _ => false }).cloned().collect();
        v.sort_by_cached_key(|t| format!("{t:?}"));
        for _ in 0..3 {
            if v.is_empty() { return None; }
            let t = v[self.r.below(v.len())].clone();
            if let Some(e) = self.call(&t, 1, true) { let (T::Res(u, _) | T::Opt(u)) = t else { unreachable!() }; return Some((format!("{e}?"), *u)); }
        }
        None
    }
    /// `..?`
    fn try_expr(&mut self, t: &T, d: usize) -> Option<String> {
        if matches!(t, T::Ref(_) | T::Str | T::Sl(_) | T::Has(_) | T::Out | T::Unit | T::Opt(_) | T::Res(..)) { return None; }
        match self.ret.clone() {
            T::Opt(_) => { let e = self.with(false, |g| g.opt_expr(t, d - 1)); if e.starts_with("Some(") { return None; } Some(format!("{}{DOT}?", atom(&e)).replace(&format!("{DOT}?"), "?")) }
            T::Res(_, e) => {
                let mut es: Vec<usize> = self.w.from.iter().filter(|x| x.1 == e).map(|x| x.0).collect();
                es.sort(); es.push(e);
                for _ in 0..2 { let x = es[self.r.below(es.len())]; if let Some(c) = self.call(&T::Res(bx(t.clone()), x), d, false) { return Some(format!("{c}?")); } }
                if let (T::I(s), true) = (t, self.r.pct(50)) { if let Some(p) = self.place(|_, t| matches!(t, T::Str | T::Stat | T::String)) { let x = self.with(true, |g| g.make_adt(e, 0)); return Some(format!("{}{DOT}.parse::<{s}>(){DOT}.map_err(|_| {x})?", p.recv)); } }
                let o = self.with(false, |g| g.opt_expr(t, d - 1));
                if o.starts_with("Some(") { return None; }
                let x = self.with(true, |g| g.make_adt(e, 0));
                Some(format!("{}{DOT}.{}?", atom(&o), if self.r.pct(50) { format!("ok_or({x})") } else { format!("ok_or_else(|| {x})") }))
            }
            _ => None,
        }
    }
}
impl P {
    /// Before a dot methods look through references by themselves.
    fn recv_or_val(&self) -> String { self.recv.clone() }
}

// ---- statements
impl G<'_> {
    fn new_var(&mut self, s: &str, t: T, set: bool) { if matches!(t, T::Ref(_) | T::Str | T::Sl(_)) || matches!(&t, T::Opt(u) | T::Vec(u) if matches!(**u, T::Ref(_) | T::Str)) { self.frozen += 1; } self.vars.push(V { s: s.into(), t, set, own: true, off: false, small: false }); }
    fn block(&mut self, n: usize, ind: usize, out: &mut String, end: impl FnOnce(&mut Self, &mut String)) {
        let (k, f) = (self.vars.len(), self.frozen);
        self.stmts(n, ind, out);
        end(self, out);
        self.vars.truncate(k); self.frozen = f;
    }
    /// A place that may be changed: a local or what is behind `&mut self`.
    fn target(&mut self, f: impl Fn(&World, &T) -> bool) -> Option<P> {
        let all = self.places();
        let v: Vec<&P> = all.iter().filter(|p| self.vars[p.root].set && f(self.w, &p.t) && !p.val.contains("**") && !(p.val == "*self") && (self.frozen == 0 || !p.val.contains(['.', '*']) && is_int(&p.t))
            // Not through `Rc`.
            && !self.through_rc(p)).collect();
        self.some(&v).cloned()
    }
    fn through_rc(&self, p: &P) -> bool { fn has(w: &World, t: &T, d: usize) -> bool { match t { T::Rc(_) => true, T::Ref(u) | T::Bx(u) => has(w, u, d), T::Tup(a, b) => has(w, a, d) || has(w, b, d), T::Adt(a) if d > 0 => match &w.adts[*a].kind { Kind::Struct(fs) => fs.iter().any(|f| has(w, &f.1, d - 1)), Kind::New(t) => has(w, t, d - 1), _ => false }, _ => false } } (p.val.contains('*') || p.val.matches('.').count() > 1 || matches!(self.vars[p.root].t, T::Rc(_)) && p.val.contains('.')) && has(self.w, &self.vars[p.root].t, 2) }
    /// About `n` lines of statements.
    pub fn stmts(&mut self, n: usize, ind: usize, out: &mut String) {
        let mut left = n as i64;
        while left > 0 { let at = out.len(); self.stmt(left as usize, ind, out); left -= lines(&out[at..]).max(1) as i64; }
    }
    fn leave_value(&mut self) -> String {
        match self.ret.clone() { T::Unit => "return;".into(), T::Res(_, e) if self.r.pct(75) => { let x = self.with(true, |g| g.make_adt(e, 1)); if self.r.pct(50) { format!("return Err({x});") } else { format!("return Err({x});") } } t => { let e = self.with(true, |g| { let l = std::mem::replace(&mut g.leave, false); let e = g.expr(&t, 0); g.leave = l; e }); format!("return {e};") } }
    }
    fn stmt(&mut self, left: usize, ind: usize, out: &mut String) {
        let deep = ind > 5;
        let w = |x: bool, n: f64| if x { n } else { 0.0 };
        let (big, muts) = (left > 2 && !deep, self.vars.iter().any(|v| v.set && !v.off));
        let inner = |g: &mut Self| 1 + g.r.zipf(left.min(14));
        match self.r.weighted(&[6.0, w(muts, 11.0), w(big, 8.0), w(big, 7.0), w(big && left > 4, 6.0), w(big, 3.5), w(self.leave, 2.0), w(self.leave && matches!(self.ret, T::Res(..)), 3.0), w(self.vars.iter().any(|v| v.t == T::Out && !v.off), 12.0), 0.8, w(muts, 11.0), 0.5, w(big, 0.6), 1.6, 1.0, w(big, 9.0), w(self.leave && matches!(self.ret, T::Res(..) | T::Opt(_)), 40.0), if big && self.w.later.vec { 6.0 } else { 0.0 }]) {
            0 => {
                let t = self.w.some_type(self.r, 1);
                let set = self.r.pct(14);
                let known = self.r.pct(8) || matches!(t, T::Dyn(_));
                let d = 1 + self.r.pct(45) as usize;
                let e = self.with(known, |g| g.expr(&t, d));
                let ann = if known { format!(": {}", self.w.text(&t)) } else { String::new() };
                if let (T::Tup(a, b), false, true) = (&t, known, self.r.pct(70)) { let (x, y) = (self.local(), self.local()); line(&format!("let ({x}, {y}) = {e};"), ind, out); self.new_var(&x, (**a).clone(), false); self.new_var(&y, (**b).clone(), false); return; }
                let x = self.local();
                line(&format!("let {}{x}{ann} = {e};", if set { "mut " } else { "" }), ind, out);
                self.new_var(&x, t, set);
            }
            1 => {
                let Some(p) = self.target(|_, t| !matches!(t, T::Has(_) | T::Out | T::Dyn(_) | T::Sl(_) | T::Ref(_) | T::Str)) else { return };
                let t = p.t.clone();
                if is_int(&t) && self.r.pct(50) { let e = self.with(false, |g| g.expr(&t, 1)); if self.vars[p.root].small { line(&format!("{} += 1;", p.val), ind, out) } else { line(&format!("{} {} {};", p.val, self.r.pick(&["^=", "|=", "&="]), e), ind, out) } return; }
                if let T::Adt(a) = t { let ops = self.w.adts[a].ops.clone(); if let Some(o) = ops.iter().find(|o| o.len() == 2) { let e = self.with(true, |g| g.expr(&t, 1)); line(&format!("{} {o} {e};", p.val), ind, out); return; } }
                if self.vars[p.root].small { return; }
                let e = self.with(true, |g| g.expr(&t, 1));
                line(&format!("{} = {e};", p.val), ind, out);
            }
            2 => {
                let c = self.cond(1);
                line(&format!("if {} {{", head(&c)), ind, out);
                if self.leave && self.r.pct(45) { let v = self.leave_value(); line(&v, ind + 1, out); line("}", ind, out); return; }
                let n = inner(self);
                self.block(n, ind + 1, out, |_, _| {});
                if self.r.pct(30) {
                    if self.r.pct(25) { let c = self.cond(1); line(&format!("}} else if {} {{", head(&c)), ind, out); } else { line("} else {", ind, out); }
                    let n = 1 + self.r.zipf(left.min(5));
                    self.block(n, ind + 1, out, |_, _| {});
                }
                line("}", ind, out);
            }
            3 => {
                let stay = self.r.pct(16) && self.leave;
                let Some((o, t)) = self.any_opt(1, true) else { return };
                let (k, f) = (self.vars.len(), self.frozen);
                if matches!(t, T::Ref(_) | T::Str) { self.frozen += 1; }
                if stay {
                    let x = self.local();
                    // What is bound is not there in the `else`.
                    let v = self.leave_value();
                    if o.contains("self") || !matches!(t, T::Ref(_)) || !o.contains('(') || true { line(&format!("let Some({x}) = {o} else {{"), ind, out); line(&v, ind + 1, out); line("};", ind, out); self.new_var(&x, t, false); }
                    return;
                }
                let p = self.pattern(&t, true);
                // A chain of conditions needs edition 2024.
                line(&format!("if let Some({p}) = {o} {{"), ind, out);
                let n = inner(self);
                self.block(n, ind + 1, out, |_, _| {});
                self.vars.truncate(k); self.frozen = f;
                if self.r.pct(20) { line("} else {", ind, out); self.block(1, ind + 1, out, |_, _| {}); }
                line("}", ind, out);
            }
            4 => {
                let n = inner(self).min(6);
                let Some((h, arms)) = self.arms(1, |g, o| { let mut s = String::new(); let k = 1 + g.r.zipf(n); g.block(k, 0, &mut s, |_, _| {}); o.push(s); }) else { return };
                line(&format!("match {h} {{"), ind, out);
                for (p, body) in arms { line(&format!("{p} => {{"), ind + 1, out); for l in body[0].lines() { if l.is_empty() { out.push('\n') } else { let _ = writeln!(out, "{}{l}", "    ".repeat(ind + 2)); } } line("}", ind + 1, out); }
                line("}", ind, out);
            }
            5 => {
                let k = self.vars.len();
                let (f, m) = (self.frozen, self.mult);
                let n = inner(self);
                let by_value = self.r.pct(38);
                let it = if by_value { self.place(|_, t| matches!(t, T::Vec(_) | T::Arr(..))).map(|p| { let (T::Vec(u) | T::Arr(u, _)) = &p.t else { unreachable!() }; It { s: format!("&{}", p.val), item: T::Ref(u.clone()), de: true, exact: true } }) } else if self.r.pct(28) { let n = self.r.range(2, 9); Some(It { s: format!("0..{n}usize"), item: T::I("usize"), de: true, exact: true }) } else { self.iter(1) };
                let Some(it) = it else { return };
                self.frozen += 1; self.mult *= 6;
                let p = self.pattern(&it.item, true);
                // What the iterator's closures have borrowed.
                let was: Vec<bool> = self.vars.iter().map(|v| v.off).collect();
                if it.s.contains('|') { for v in &mut self.vars { if v.set && it.s.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|w| w == v.s) { v.off = true; } } }
                if it.s.starts_with("0..") { self.vars.last_mut().unwrap().small = true; }
                line(&format!("for {p} in {} {{", head(&it.s)), ind, out);
                let l = self.leave; self.leave = l && self.r.pct(50);
                self.block(n, ind + 1, out, |g, out| if g.r.pct(8) { let c = g.cond(0); line(&format!("if {} {{", head(&c)), ind + 1, out); line(g.r.pick(&["break;", "continue;"]), ind + 2, out); line("}", ind + 1, out); });
                self.leave = l;
                self.vars.truncate(k); self.frozen = f; self.mult = m;
                for (v, o) in self.vars.iter_mut().zip(was) { v.off = o; }
                line("}", ind, out);
            }
            6 => { let c = self.cond(1); line(&format!("if {} {{", head(&c)), ind, out); let v = self.leave_value(); line(&v, ind + 1, out); line("}", ind, out); }
            7 => { let T::Res(_, e) = self.ret else { return }; let c = self.cond(1); let x = self.with(true, |g| g.make_adt(e, 0)); let c = if c.starts_with('!') { format!("({c})") } else { c }; line(&format!("ensure!({PAREN}{},{SEP}{x}{END});", head(&c)).replace(".into()", ""), ind, out); }
            8 if self.r.pct(70) => { let n = self.r.below(4); let (f, a) = self.message(n); let q = if self.r.pct(75) { "write" } else { "writeln" }; line(&format!("let _ = {q}!({PAREN}out,{SEP}{f}{a}{END});"), ind, out) }
            8 => { let s = self.text(); let v: Vec<String> = (0..self.r.below(4)).filter_map(|_| { let p = self.place(|_, t| !matches!(t, T::Out | T::Has(_)))?; let v = &self.vars[p.root]; if v.set && p.val == v.s { None } else { Some(p.val) } }).collect(); if v.is_empty() || self.r.pct(20) { line(&format!("out.text({s});"), ind, out) } else { line(&format!("trace!({PAREN}out,{SEP}{s},{SEP}{}{END});", v.join(&format!(",{SEP}"))), ind, out) } }
            9 => { let x = self.local(); let t = T::I(self.r.pick(&["usize", "u32"])); line(&format!("let mut {x} = 0{};", if let T::I(s) = t { s } else { "" }), ind, out); self.vars.push(V { s: x, t, set: true, own: true, off: false, small: true }); }
            10 => {
                // Methods that change something.
                if self.frozen > 0 { return; }
                let mine: Vec<usize> = self.w.by_ret.values().flatten().copied().filter(|&f| self.w.fns[f].recv == Recv::Mut).collect();
                if !mine.is_empty() && self.r.pct(35) {
                    let all = self.places();
                    let mut v: Vec<(P, usize)> = vec![];
                    for p in &all { if let T::Adt(a) = p.t { if self.vars[p.root].set && !self.through_rc(p) { for &f in &mine { if self.w.fns[f].adt == Some(a) { v.push((p.clone(), f)); } } } } }
                    v.sort_by_key(|x| x.1);
                    if !v.is_empty() {
                        let (p, f) = v.swap_remove(self.r.below(v.len()));
                        let x = self.w.fns[f].clone();
                        if self.afford(x.cost) && (!x.params.contains(&T::Out)) {
                            self.cost += x.cost * self.mult; self.w.fns[f].called = true;
                            self.vars[p.root].off = true;
                            let a = self.all(&x.params, 1);
                            self.vars[p.root].off = false;
                            let c = format!("{}.{}{}", p.recv, x.name, args(&a));
                            let q = matches!((&x.ret, &self.ret), (T::Res(_, a), T::Res(_, b)) if a == b) && self.leave;
                            if x.ret == T::Unit || q && self.r.pct(40) { line(&format!("{c}{};", if q { "?" } else { "" }), ind, out); }
                            else { let y = self.local(); line(&format!("let {y} = {c}{};", if q { "?" } else { "" }), ind, out); let t = match x.ret { T::Res(t, _) if q => *t, t => t }; self.new_var(&y, t, false); }
                            return;
                        }
                    }
                }
                let Some(p) = self.target(|_, t| matches!(t, T::Vec(_) | T::String | T::Opt(_) | T::Map(..))) else { return };
                let s = &p.recv;
                match p.t.clone() {
                    T::Vec(u) => match self.r.below(8) { 0 => line(&format!("{s}.clear();"), ind, out), 1 => line(&format!("{s}.truncate({});", self.r.range(1, 9)), ind, out), 2 => line(&format!("{s}.reverse();"), ind, out), 3 if self.w.clone(&u) => { self.vars[p.root].off = true; let e = self.with(true, |g| g.expr(&T::Sl(u.clone()), 1)); self.vars[p.root].off = false; line(&format!("{s}.extend_from_slice({e});"), ind, out) } 4 => { let x = self.local(); line(&format!("while let Some({x}) = {s}.pop() {{"), ind, out); self.vars[p.root].off = true; let (k, m) = (self.vars.len(), self.mult); self.mult *= 6; self.var(&x, *u); self.block(1, ind + 1, out, |_, _| {}); self.vars.truncate(k); self.mult = m; self.vars[p.root].off = false; line("}", ind, out) } _ => { let e = self.with(true, |g| g.expr(&u, 1)); line(&format!("{s}.push({e});"), ind, out) } },
                    T::String => if self.r.pct(50) { let e = self.make(&T::Char); line(&format!("{s}.push({e});"), ind, out) } else { let e = self.text(); line(&format!("{s}.push_str({e});"), ind, out) },
                    T::Opt(u) => if self.r.pct(50) { let x = self.local(); line(&format!("let {x} = {s}.take();"), ind, out); self.new_var(&x, T::Opt(u), false); } else { let e = self.with(true, |g| g.expr(&u, 1)); line(&format!("{s} = Some({e});", s = p.val), ind, out) },
                    T::Map(k, v) => { let (a, b) = self.with(true, |g| (g.expr(&k, 0), g.expr(&v, 0))); if is_int(&v) && self.r.pct(60) { line(&format!("*{s}.entry({a}).or_insert(0) ^= {b};"), ind, out) } else { line(&format!("{s}.insert({a}, {b});"), ind, out) } }
                    _ => {}
                }
            }
            11 => {
                // A closure with a name, which may only see what does not change.
                let t = self.w.int(self.r); let (x, y) = (self.local(), self.local());
                let u = self.w.int(self.r);
                let was: Vec<bool> = self.vars.iter().map(|v| v.off).collect();
                for v in &mut self.vars { if v.set || !matches!(v.t, T::I(_) | T::Bool | T::Char | T::Stat | T::F64) { v.off = true; } }
                self.var(&y, u.clone());
                let e = self.closed(|g| { let c = std::mem::replace(&mut g.cheap, true); let e = g.with(false, |g| g.expr(&t, 1)); g.cheap = c; e });
                self.vars.pop();
                for (v, o) in self.vars.iter_mut().zip(was) { v.off = o; }
                line(&format!("let {x} = |{y}: {}| {e};", self.w.text(&u)), ind, out);
                let (z, a) = (self.local(), self.with(true, |g| g.expr(&u, 1)));
                line(&format!("let {z} = {x}({a}).max({x}({}));", self.lit(&u)), ind, out);
                self.new_var(&z, t, false);
            }
            13 => {
                let Some(p) = self.place(|_, t| matches!(t, T::Vec(_) | T::Sl(_) | T::Str | T::Stat | T::String | T::Map(..))) else { return };
                let n = self.r.pick(&["1 << 20", "100_000", "usize::MAX", "u32::MAX as usize"]);
                let m = self.r.pick(&["debug_assert", "assert", "debug_assert"]);
                if self.r.pct(35) { let (f, a) = self.message(1); line(&format!("{m}!({PAREN}{}.len() < {n},{SEP}{f}{a}{END});", p.recv), ind, out) } else if self.r.pct(30) { line(&format!("{m}_ne!({}.len(), {n});", p.recv), ind, out) } else { line(&format!("{m}!({}.len() < {n});", p.recv), ind, out) }
            }
            14 => {
                let Some(p) = self.place(|_, t| matches!(t, T::Vec(_) | T::Sl(_) | T::Str | T::Stat | T::String | T::Map(..))) else { return };
                let (f, a) = self.message(1);
                line(&format!("if {}.len() > {} {{", p.recv, self.r.pick(&["1 << 24", "99_999_999"])), ind, out);
                line(&format!("{}!({PAREN}{f}{a}{END});", self.r.pick(&["panic", "unreachable", "panic", "unimplemented"])), ind + 1, out);
                line("}", ind, out);
            }
            15 => {
                // An index or an `unwrap` that cannot fail.
                let Some(p) = self.place(|w, t| matches!(t, T::Vec(u) | T::Sl(u) if w.copy(u))) else { return };
                let (T::Vec(u) | T::Sl(u)) = p.t.clone() else { unreachable!() };
                line(&format!("if !{}.is_empty() {{", p.recv), ind, out);
                let (k, f) = (self.vars.len(), self.frozen);
                self.frozen += 1;
                let at = self.place_of(&T::I("usize")).map(|p| p.val);
                let x = self.local();
                let v = &p.recv;
                let e = match (self.r.below(6), at) { (0 | 1, _) => format!("{v}[0]"), (2, Some(i)) => format!("{v}[{i} % {v}.len()]"), (3, _) => format!("{v}[{v}.len() - 1]"), (4, _) => format!("*{v}.last().unwrap()"), _ => format!("*{v}{DOT}.first(){DOT}.expect(\"not empty\")") };
                line(&format!("let {x} = {e};"), ind + 1, out);
                self.var(&x, *u);
                let n = inner(self);
                self.block(n, ind + 1, out, |_, _| {});
                self.vars.truncate(k); self.frozen = f;
                line("}", ind, out);
            }
            17 => {
                // A vector that is filled here and then changed.
                let Some(p) = self.place(|w, t| matches!(t, T::Vec(u) | T::Sl(u) if w.clone(u) && !matches!(**u, T::Ref(_) | T::Str))) else { return };
                let (T::Vec(u) | T::Sl(u)) = p.t.clone() else { unreachable!() };
                let (x, y) = (self.local(), self.local());
                let (copy, v) = (self.w.copy(&u), p.recv.clone());
                line(&format!("let mut {x} = {};", if self.r.pct(35) { format!("Vec::with_capacity({v}.len())") } else { "Vec::new()".into() }), ind, out);
                line(&format!("for {y} in {v}.iter() {{"), ind, out);
                let one = if copy { format!("*{y}") } else { format!("{y}.clone()") };
                if self.r.pct(50) { let c = self.cond(0); line(&format!("if {} {{", head(&c)), ind + 1, out); line(&format!("{x}.push({one});"), ind + 2, out); line("}", ind + 1, out); } else { line(&format!("{x}.push({one});"), ind + 1, out); }
                line("}", ind, out);
                for _ in 0..1 + self.r.below(3) {
                    let e = match self.r.below(9) {
                        0 => format!("{x}.truncate({});", self.r.range(4, 64)), 1 => format!("{x}.extend_from_slice(&{v}[..{v}.len() / {}]);", self.r.range(2, 8)), 2 => format!("{x}.reverse();"), 3 => format!("{x}.extend({v}.iter().take({}).cloned());", self.r.range(1, 9)),
                        4 => format!("if let Some({y}) = {x}.pop() {{\n{0}    {x}.insert(0, {y});\n{0}}}", "    ".repeat(ind)), 5 => format!("if {x}.len() > {} {{\n{1}    {x}.remove(0);\n{1}}}", self.r.range(1, 5), "    ".repeat(ind)),
                        6 if self.w.ord(&u) => format!("{x}.sort();"), 7 if self.w.eq(&u) => format!("{x}.dedup();"), _ => format!("{x}.retain(|{y}| {});", { let c = self.closed(|g| g.with(false, |g| g.cond(0))); c }),
                    };
                    line(&e, ind, out);
                }
                self.new_var(&x, T::Vec(u), true);
            }
            16 => {
                let Some((e, t)) = self.question() else { return };
                if t == T::Unit { line(&format!("{e};"), ind, out); return; }
                let x = self.local();
                line(&format!("let {x} = {e};"), ind, out);
                self.new_var(&x, t, false);
            }
            _ => {
                let (x, n) = (self.local(), inner(self));
                line(&format!("let mut {x} = {}usize;", self.r.range(2, 9)), ind, out);
                line(&format!("while {x} > 0 {{"), ind, out);
                line(&format!("{x} -= 1;"), ind + 1, out);
                let m = self.mult; self.mult *= 6;
                self.var(&x, T::I("usize"));
                self.vars.last_mut().unwrap().small = true;
                self.block(n, ind + 1, out, |_, _| {});
                self.vars.pop(); self.mult = m;
                line("}", ind, out);
            }
        }
    }
    /// The head of a `match` and its patterns, with what `body` makes for each.
    fn arms(&mut self, d: usize, mut body: impl FnMut(&mut Self, &mut Vec<String>)) -> Option<(String, Vec<(String, Vec<String>)>)> {
        let mut arms = vec![];
        let p = self.place(|w, t| match t { T::Adt(a) => matches!(w.adts[*a].kind, Kind::Enum(_)), T::I(_) | T::Char | T::Str | T::Stat | T::Opt(_) | T::Vec(_) | T::Sl(_) => true, _ => false })?;
        let p = if self.r.pct(60) { self.place(|w, t| matches!(t, T::Adt(a) if matches!(w.adts[*a].kind, Kind::Enum(_)))).unwrap_or(p) } else { p };
        let (k, f) = (self.vars.len(), self.frozen);
        let mut arm = |g: &mut Self, pat: String, arms: &mut Vec<(String, Vec<String>)>| { let mut v = vec![]; body(g, &mut v); g.vars.truncate(k); g.frozen = f; arms.push((pat, v)); };
        // By value if it can be copied, else behind a reference, which the head or `ref` makes.
        let copy = self.w.copy(&p.t);
        let by_ref = !copy && self.r.pct(22);
        let h = if copy || by_ref { p.val.clone() } else if p.val[1..] == self.vars[p.root].s && !self.vars[p.root].set && p.val.starts_with('*') && matches!(self.vars[p.root].t, T::Ref(_)) { p.val[1..].to_string() } else { format!("&{}", p.val) };
        let wrap = |t: &T| if copy { t.clone() } else { T::Ref(bx(t.clone())) };
        let r = if by_ref { "ref " } else { "" };
        match p.t.clone() {
            T::Adt(a) => {
                let Kind::Enum(vs) = &self.w.adts[a].kind else { unreachable!() };
                let vs = vs.clone();
                let n = if self.me == Some(a) && self.r.pct(60) { "Self".into() } else { self.w.adt(a) };
                let all = vs.len() < 4 || self.r.pct(35);
                let mut i = 0;
                while i < vs.len() {
                    if !all && self.r.pct(45) { i += 1; continue; }
                    let (v, p) = &vs[i];
                    if !copy { self.frozen += 1; }
                    let mut pat = match p {
                        Payload::Unit => format!("{n}::{v}"),
                        Payload::Tuple(ts) => { let xs: Vec<String> = ts.iter().map(|t| if self.r.pct(12) { "_".into() } else { let x = self.local(); self.var(&x, wrap(t)); format!("{r}{x}") }).collect(); format!("{n}::{v}({})", xs.join(", ")) }
                        Payload::Fields(fs) => { let mut xs: Vec<String> = vec![]; for (f, t) in fs { if self.r.pct(25) { continue; } if self.used.insert(f.clone()) { self.var(f, wrap(t)); xs.push(format!("{r}{f}")); } else { let x = self.local(); self.var(&x, wrap(t)); xs.push(format!("{f}: {r}{x}")); } } if xs.len() < fs.len() { xs.push("..".into()); } format!("{n}::{v} {{ {} }}", xs.join(", ")) }
                    };
                    if matches!(p, Payload::Unit) { while i + 1 < vs.len() && matches!(vs[i + 1].1, Payload::Unit) && self.r.pct(25) { i += 1; pat += &format!(" | {n}::{}", vs[i].0); } }
                    else if self.r.pct(6) { let c = self.cond(0); let c = format!("{pat} if {}", head(&c)); arm(self, c, &mut arms); if all { self.frozen += !copy as usize; let q = match p { Payload::Tuple(_) => format!("{n}::{v}(..)"), _ => format!("{n}::{v} {{ .. }}") }; arm(self, q, &mut arms); } i += 1; continue; }
                    arm(self, pat, &mut arms);
                    i += 1;
                }
                if !all { arm(self, "_".into(), &mut arms); }
            }
            T::I(s) => {
                let mut from = 0;
                for _ in 0..1 + self.r.zipf(5) { let to = from + self.r.below(9); let pat = if to == from { from.to_string() } else if self.r.pct(12) { format!("{from}..={to}") } else if to == from + 1 { format!("{from} | {to}") } else { to.to_string() }; from = to + 1; if from > 120 { break; } arm(self, pat, &mut arms); }
                if self.r.pct(40) { let x = self.local(); self.var(&x, T::I(s)); if self.r.pct(40) { let c = format!("{x} if {x} > {}", self.r.range(30, 90)); arm(self, c, &mut arms); arm(self, "_".into(), &mut arms) } else { arm(self, x, &mut arms) } } else { arm(self, "_".into(), &mut arms) }
            }
            T::Char => { for pat in ["'0'..='9'", "'a'..='f' | 'A'..='F'", "'_' | '-'", "' ' | '\\t' | '\\n'", "'('", "'\\''"] { if self.r.pct(45) { arm(self, pat.into(), &mut arms) } } if self.r.pct(50) { let x = self.local(); self.var(&x, T::Char); arm(self, format!("{x} if {x}.is_ascii_uppercase()"), &mut arms) } arm(self, "_".into(), &mut arms) }
            T::Str | T::Stat => { let mut had = HashSet::new(); for _ in 0..1 + self.r.zipf(7) { let s = self.w.word(self.r); if had.insert(s) { arm(self, format!("\"{s}\""), &mut arms) } } arm(self, "_".into(), &mut arms) }
            T::Opt(u) => { let u = *u; if !copy { self.frozen += 1; } let x = self.local(); self.var(&x, wrap(&u)); if is_int(&u) && copy && self.r.pct(30) { arm(self, format!("Some({x} @ 1..=9)"), &mut arms); arm(self, "Some(_)".into(), &mut arms); } else { arm(self, format!("Some({r}{x})"), &mut arms); } arm(self, "None".into(), &mut arms) }
            T::Vec(u) | T::Sl(u) => {
                let e = T::Ref(u.clone());
                arm(self, "[]".into(), &mut arms);
                if self.r.pct(50) { self.frozen += 1; let x = self.local(); self.var(&x, e.clone()); arm(self, format!("[{x}]"), &mut arms); }
                self.frozen += 1; let (x, y) = (self.local(), self.local()); self.var(&x, e.clone());
                if self.r.pct(50) { self.var(&y, e); arm(self, format!("[{x}, .., {y}]"), &mut arms); if !arms.iter().any(|a| a.0.len() > 2 && !a.0.contains(',')) { arm(self, "[_]".into(), &mut arms) } } else { self.var(&y, T::Sl(u)); arm(self, format!("[{x}, {y} @ ..]"), &mut arms); }
                return Some((format!("{}[..]", p.recv).pipe_ref(), arms));
            }
            _ => unreachable!(),
        }
        let _ = d;
        Some((h, arms))
    }
    /// The value at the end, as a `match` now and then.
    pub fn tail(&mut self, ind: usize, out: &mut String) {
        let t = self.ret.clone();
        if t == T::Unit { return; }
        self.known = true;
        if self.r.pct(13) && !matches!(t, T::Iter(_)) {
            if let Some((h, arms)) = self.arms(1, |g, o| { let e = g.expr(&t, 1); o.push(e); }) {
                let v: Vec<String> = arms.into_iter().map(|(p, e)| format!("{p} => {},", e[0])).collect();
                line(&format!("match {h} {{{BLOCK}{}{END}}}", v.join(&SEP.to_string())), ind, out);
                return;
            }
        }
        // A local can be moved.
        if self.r.pct(35) { let v: Vec<String> = self.vars.iter().filter(|v| v.own && !v.off && v.t == t).map(|v| v.s.clone()).collect(); if let Some(x) = v.last() { line(x, ind, out); return; }
            if let T::Res(u, _) = &t { let v: Vec<String> = self.vars.iter().filter(|v| v.own && !v.off && v.t == **u).map(|v| v.s.clone()).collect(); if let Some(x) = v.last() { line(&format!("Ok({x})"), ind, out); return; } } }
        let e = self.expr(&t, 2);
        line(&e, ind, out);
    }
}
trait Pipe { fn pipe_ref(self) -> String; }
impl Pipe for String { fn pipe_ref(self) -> String { format!("&{self}").replace("&self", "&self") } }

// ---- fns
fn doc(r: &mut Rng, pct: usize, ind: usize, out: &mut String) {
    if r.pct(pct) { for _ in 0..1 + r.below(3) { let n = r.range(4, 13) as usize; let _ = writeln!(out, "{}/// {}.", "    ".repeat(ind), names::sentence(r, n)); } }
}
fn result_type(g: &mut G, recv: Recv) -> T {
    let own = matches!(g.me, Some(_));
    match g.r.weighted(&[if g.w.mods[g.w.m].err.is_some() { 27.0 } else { 0.0 }, 8.0, if recv == Recv::Mut { 25.0 } else { 0.0 }, 9.0, if own && recv != Recv::Mut { 8.0 } else { 0.0 }, 42.0]) {
        0 => { let e = g.w.mods[g.w.m].err.unwrap(); let t = if g.r.pct(25) { T::Unit } else { plain(g) }; T::Res(bx(t), e) }
        1 => T::Opt(bx(plain(g))), 2 => T::Unit, 3 => T::Bool, 4 => T::Adt(g.me.unwrap()), _ => plain(g),
    }
}
fn plain(g: &mut G) -> T { g.w.some_type(g.r, 1) }
/// `fn name(..) -> .. { .. }` in the impl of `me`, or alone.
fn function(w: &mut World, r: &mut Rng, me: Option<usize>, ind: usize) -> String {
    let m = w.m;
    let mut g = G::new(w, r);
    g.me = me;
    let copy = me.is_some_and(|a| g.w.adts[a].copy);
    let recv = if me.is_none() { Recv::None } else { [Recv::Ref, Recv::Mut, Recv::Own, Recv::None][g.r.weighted(&[52.0, 22.0, if copy { 8.0 } else { 0.0 }, 16.0])] };
    let mut size = (g.r.quantile(SIZE) as usize).saturating_sub(3);
    let name = match me { Some(a) => { let mut t = std::mem::take(&mut g.w.adts[a].taken); let mut s = if g.r.pct(45) { g.w.word(g.r).to_string() } else { names::fn_name(g.r) }; while !t.insert(s.clone()) || s == "new" || s == "digest" || s == "to_text" { s = names::fn_name(g.r) + &g.r.below(99).to_string(); } g.w.adts[a].taken = t; s } None => g.w.fresh_fn(g.r) };
    let mut ret = result_type(&mut g, recv);
    let mut params = vec![];
    let (mut ps, mut generics, mut wheres) = (vec![], vec![], vec![]);
    match recv { Recv::None => {} Recv::Ref => { ps.push("&self".into()); g.var("self", T::Ref(bx(T::Adt(me.unwrap())))); } Recv::Mut => { ps.push("&mut self".to_string()); g.var("self", T::Ref(bx(T::Adt(me.unwrap())))); g.vars[0].set = true; } Recv::Own => { ps.push("self".into()); g.var("self", T::Adt(me.unwrap())); } }
    let n = g.r.weighted(&if recv == Recv::None { [6.0, 40.0, 32.0, 15.0, 7.0] } else { [46.0, 32.0, 14.0, 6.0, 2.0] });
    for _ in 0..n {
        let x = g.local();
        let t = match g.r.weighted(&[60.0, 10.0, 12.0, 8.0, 6.0]) {
            0 => { let t = g.w.some_type(g.r, 1); if g.w.copy(&t) || g.r.pct(20) { t } else { match t { T::Vec(u) => T::Sl(u), T::String => T::Str, T::Dyn(_) => T::I("u32"), t => T::Ref(bx(t)) } } }
            1 => T::Str, 2 => T::I("usize"), 3 => T::Sl(bx(g.w.some_type(g.r, 0))),
            _ => { let v = g.w.boxable(); if v.is_empty() { T::I("u32") } else { T::Has(v[g.r.below(v.len())]) } }
        };
        let text = if let T::Has(tr) = t {
            let tr = g.w.tr(tr);
            match g.r.below(3) { 0 => format!("&dyn {tr}"), 1 => format!("&impl {tr}"), _ => { let p = ["T", "U", "V", "W", "X"][generics.len()]; if g.r.pct(35) { generics.push(p.to_string()); wheres.push(format!("{p}: {tr}")) } else { generics.push(format!("{p}: {tr}")) } format!("&{p}") } }
        } else { g.w.text(&t) };
        ps.push(format!("{x}: {text}"));
        g.vars.push(V { s: x, t: t.clone(), set: false, own: !matches!(t, T::Has(_)), off: false, small: false });
        params.push(t);
    }
    let writes = ret == T::Unit && recv != Recv::Mut || g.r.pct(6);
    if writes { ps.push("out: &mut Out".into()); g.var("out", T::Out); params.push(T::Out); }
    g.ret = ret.clone();
    let mut body = String::new();
    // What gives a part of `self`.
    let part = if recv == Recv::Ref && size <= 3 && g.r.pct(45) { g.vars.truncate(1); g.place(|w, t| !matches!(t, T::Has(_) | T::Adt(_) | T::Unit) || matches!(t, T::Adt(a) if w.adts[*a].m != usize::MAX)).filter(|p| p.recv != "self") } else { None };
    if let Some(p) = part {
        ps.truncate(1); params.clear(); generics.clear(); wheres.clear();
        let e = match &p.t { t if g.w.copy(t) => { ret = t.clone(); p.val.clone() } T::String => { ret = T::Str; format!("{}.as_str()", p.recv) } T::Vec(u) if g.r.pct(40) => { ret = T::Opt(bx(T::Ref(u.clone()))); format!("{}.{}()", p.recv, g.r.pick(&["first", "last"])) } T::Vec(u) => { ret = T::Sl(u.clone()); format!("&{}", p.val) } T::Opt(u) => { ret = T::Opt(bx(T::Ref(u.clone()))); format!("{}.as_ref()", p.recv) } t => { ret = T::Ref(bx(t.clone())); format!("&{}", p.val) } };
        line(&e, ind + 1, &mut body);
    } else {
        g.leave = matches!(ret, T::Res(..) | T::Opt(_)) || size > 6;
        if ret == T::Unit { size = size.max(1); }
        g.stmts(size, ind + 1, &mut body);
        if let T::Res(u, _) = &ret { if **u == T::Unit { line("Ok(())", ind + 1, &mut body); } else { g.tail(ind + 1, &mut body); } } else { g.tail(ind + 1, &mut body); }
    }
    let cost = g.cost + lines(&body) as u64;
    let text = g.w.text(&ret);
    let mut out = String::new();
    doc(g.r, 22, ind, &mut out);
    let pad = "    ".repeat(ind);
    if g.r.pct(12) { let _ = writeln!(out, "{pad}#[inline]"); }
    if g.r.pct(1) { let _ = writeln!(out, "{pad}#[must_use]"); }
    if g.r.pct(1) { let _ = writeln!(out, "{pad}#[allow(clippy::too_many_arguments)]"); }
    let vis = if g.r.pct(20) { "pub(crate) " } else { "pub " };
    let mut sig = format!("{vis}fn {name}{}({PAREN}{}{END}){}", if generics.is_empty() { String::new() } else { format!("<{}>", generics.join(", ")) }, ps.join(&format!(",{SEP}")), if ret == T::Unit { String::new() } else { format!(" -> {text}") });
    if wheres.is_empty() { sig += " {"; }
    line(&sig, ind, &mut out);
    if !wheres.is_empty() { let _ = writeln!(out, "{pad}where\n{pad}    {},\n{pad}{{", wheres.join(&format!(",\n{pad}    "))); }
    out += &body;
    let _ = writeln!(out, "{pad}}}");
    // A reference to a part of a value made on the way would not live long enough, so such a fn is only for places.
    g.w.add_fn(F { name, m, adt: me, recv, params, ret, cost, called: false });
    out
}
pub fn free_fn(w: &mut World, r: &mut Rng) -> String { function(w, r, None, 0) }
/// An impl of a type: its own fns, or a trait of the program.
pub fn methods(w: &mut World, r: &mut Rng, a: usize) -> String {
    let free: Vec<usize> = w.seen_traits.iter().copied().filter(|t| !w.adts[a].traits.contains(t)).collect();
    if !free.is_empty() && r.pct(30) { let t = free[free.len() - 1 - r.zipf(free.len())]; return trait_impl(w, r, a, t); }
    let name = w.adt(a);
    let n = [1, 1, 2, 3, 6, 11, 30][r.weighted(&[25.0, 20.0, 15.0, 15.0, 15.0, 7.0, 3.0])];
    let v: Vec<String> = (0..n).map(|_| function(w, r, Some(a), 1)).collect();
    format!("impl {name} {{\n{}}}\n", v.join("\n"))
}
pub fn trait_item(w: &mut World, r: &mut Rng) -> String {
    let name = w.fresh_type(r);
    let digest = r.pct(85);
    let mut out = String::new();
    doc(r, 50, 0, &mut out);
    let _ = writeln!(out, "pub trait {name}{} {{", if digest { ": Digest" } else { "" });
    let mut taken = HashSet::new();
    let mut ms = vec![];
    for i in 0..1 + r.zipf(9) {
        let f = { let mut s = names::fn_name(r); while !taken.insert(s.clone()) { s = names::fn_name(r); } format!("{s}_{}", name.to_lowercase().chars().take(5).collect::<String>()) };
        let ret = match r.below(6) { 0 | 1 => w.int(r), 2 => T::Bool, 3 => T::Stat, 4 => T::Opt(bx(T::I("u32"))), _ => T::String };
        let params: Vec<T> = (0..r.weighted(&[50.0, 35.0, 15.0])).map(|_| match r.below(3) { 0 => T::Str, _ => w.int(r) }).collect();
        let mut g = G::new(w, r);
        g.cheap = true; g.ret = ret.clone();
        let ps: Vec<String> = params.iter().map(|t| { let x = g.local(); g.var(&x, t.clone()); let t = g.w.text(t); format!("{x}: {t}") }).collect();
        let t = g.w.text(&ret);
        let _ = write!(out, "{}    fn {f}(&self{}{}) -> {t}", if i > 0 { "\n" } else { "" }, if ps.is_empty() { "" } else { ", " }, ps.join(", "));
        if g.r.pct(35) { out += " {\n"; let n = g.r.below(4); g.stmts(n, 2, &mut out); g.tail(2, &mut out); out += "    }\n"; ms.push((f, params, ret, true)); } else { out += ";\n"; ms.push((f, params, ret, false)); }
    }
    out += "}\n";
    let i = w.traits.len();
    let m = w.m;
    w.traits.push(Tr { name, m, methods: ms.iter().map(|m| (m.0.clone(), m.1.clone(), m.2.clone())).collect(), impls: vec![], digest, cost: 60 });
    w.mods[m].traits.push(i);
    w.seen_traits.push(i);
    w.provided.insert(i, ms.iter().map(|m| m.3).collect());
    // Some types have it at once.
    let ts: Vec<usize> = w.mods[m].adts.clone();
    for _ in 0..r.range(1, 3) { let a = ts[r.below(ts.len())]; if !w.adts[a].traits.contains(&i) { out.push('\n'); out += &trait_impl(w, r, a, i); } }
    out
}
fn trait_impl(w: &mut World, r: &mut Rng, a: usize, t: usize) -> String {
    let (tn, an) = (w.tr(t), w.adt(a));
    let mut out = format!("impl {tn} for {an} {{\n");
    let ms = w.traits[t].methods.clone();
    let prov = w.provided[&t].clone();
    let mut first = true;
    for (i, (f, params, ret)) in ms.iter().enumerate() {
        if prov[i] && r.pct(75) { continue; }
        let mut g = G::new(w, r);
        g.cheap = true; g.me = Some(a); g.ret = ret.clone();
        g.var("self", T::Ref(bx(T::Adt(a))));
        let ps: Vec<String> = params.iter().map(|t| { let x = g.local(); g.var(&x, t.clone()); let t = g.w.text(t); format!("{x}: {t}") }).collect();
        let t = g.w.text(ret);
        let _ = writeln!(out, "{}    fn {f}(&self{}{}) -> {t} {{", if first { "" } else { "\n" }, if ps.is_empty() { "" } else { ", " }, ps.join(", "));
        first = false;
        let n = (g.r.quantile(SIZE) as usize).min(24).saturating_sub(3);
        g.stmts(n, 2, &mut out); g.tail(2, &mut out); out += "    }\n";
    }
    out += "}\n";
    w.adts[a].traits.push(t);
    w.traits[t].impls.push(a);
    out
}

// ---- types
pub fn error_type(w: &mut World, r: &mut Rng) -> String {
    let a = make_type(w, r, true, true);
    let m = w.m;
    let id = *w.mods[m].adts.last().unwrap();
    w.mods[m].err = Some(id);
    let mut out = a;
    // From the errors of others.
    let others = w.reach_err();
    let vs = match &w.adts[id].kind { Kind::Enum(v) => v.clone(), _ => unreachable!() };
    for (v, p) in &vs { if let Payload::Tuple(t) = p { if let [T::Adt(e)] = t[..] { if others.contains(&e) && !w.from.contains(&(e, id)) { let (n, en) = (w.adt(id), w.adt(e)); let _ = write!(out, "\nimpl From<{en}> for {n} {{\n    fn from(error: {en}) -> Self {{\n        {n}::{v}(error)\n    }}\n}}\n"); w.from.insert((e, id)); } } } }
    out
}
pub fn adt(w: &mut World, r: &mut Rng, e: bool) -> String { make_type(w, r, e, false) }

fn make_type(w: &mut World, r: &mut Rng, is_enum: bool, error: bool) -> String {
    let name = w.fresh_type(r);
    let mut out = String::new();
    let mut taken = HashSet::new();
    let kind = if is_enum {
        let n = if error { 3 + r.zipf(12) } else { r.quantile(&[(0.0, 2.0), (0.25, 2.0), (0.5, 3.0), (0.75, 5.0), (0.9, 10.0), (0.95, 16.0), (0.99, 39.0), (1.0, 90.0)]) as usize };
        let mut vs = vec![];
        let from = if error { w.reach_err() } else { vec![] };
        for e in from.iter().take(2) { let v = names::camel(names::NOUNS[r.below(names::NOUNS.len())]); if taken.insert(v.clone()) { vs.push((v, Payload::Tuple(vec![T::Adt(*e)]))); } }
        while vs.len() < n {
            let mut v = names::type_name(r); if r.pct(60) { v = names::camel(w.word(r)); }
            if v == "Self" || !taken.insert(v.clone()) { v = format!("{v}{}", taken.len()); taken.insert(v.clone()); }
            let p = match r.weighted(&if error { [60.0, 30.0, 10.0] } else { [51.0, 35.0, 14.0] }) { 0 => Payload::Unit, 1 => Payload::Tuple((0..1 + r.pct(25) as usize).map(|_| field(w, r, error)).collect()), _ => { let mut t = HashSet::new(); Payload::Fields((0..1 + r.below(3)).map(|_| (w.word_not(r, &mut t), field(w, r, error))).collect()) } };
            vs.push((v, p));
        }
        if error || !vs.iter().any(|v| matches!(v.1, Payload::Unit)) { let v = format!("{}{}", names::camel(names::ADJS[r.below(names::ADJS.len())]), vs.len()); vs.push((v, Payload::Unit)); }
        for v in &vs { taken.insert(v.0.clone()); }
        Kind::Enum(vs)
    } else if r.pct(14) { taken.insert("0".into()); Kind::New(if r.pct(60) { T::I(r.pick(&["u32", "u64", "usize", "u8", "u16"])) } else { field(w, r, false) }) } else {
        let n = r.quantile(&[(0.0, 1.0), (0.25, 1.5), (0.5, 2.0), (0.75, 3.5), (0.9, 6.0), (0.95, 9.0), (0.99, 19.0), (1.0, 37.0)]) as usize;
        Kind::Struct((0..n).map(|_| { let f = w.word_not(r, &mut taken); (f, field(w, r, false)) }).collect())
    };
    let ts: Vec<T> = match &kind { Kind::New(t) => vec![t.clone()], Kind::Struct(f) => f.iter().map(|f| f.1.clone()).collect(), Kind::Enum(v) => v.iter().flat_map(|v| match &v.1 { Payload::Unit => vec![], Payload::Tuple(t) => t.clone(), Payload::Fields(f) => f.iter().map(|f| f.1.clone()).collect() }).collect() };
    let small = matches!(kind, Kind::New(T::I(_)));
    let clone = ts.iter().all(|t| w.clone(t)) && (error || small || r.pct(62));
    let copy = clone && ts.iter().all(|t| w.copy(t)) && (small || r.pct(75));
    let eq = ts.iter().all(|t| w.eq(t)) && (small || r.pct(38));
    // Ours takes `a.b == c.b` for a move if the type is an enum without payloads that is not `Copy` (EXPERIMENTS 43).
    let units = matches!(&kind, Kind::Enum(vs) if vs.iter().all(|v| matches!(v.1, Payload::Unit)));
    let (clone, copy) = (clone || eq && units, copy || eq && units);
    let ord = eq && ts.iter().all(|t| w.ord(t)) && r.pct(45);
    let hash = eq && ts.iter().all(|t| w.hash(t)) && r.pct(if ord { 85 } else { 25 });
    let can = match &kind { Kind::Enum(_) => true, _ => ts.iter().all(|t| w.default(t)) };
    let (derived, by_hand) = (can && r.pct(12), !is_enum && r.pct(6));
    let debug = ts.iter().all(|t| w.debug(t)) && (error || r.pct(72));
    let display = error || r.pct(12);
    let mut ds: Vec<&str> = vec![];
    for (x, n) in [(debug, "Debug"), (clone, "Clone"), (copy, "Copy"), (eq, "PartialEq"), (eq, "Eq"), (ord, "PartialOrd"), (ord, "Ord"), (hash, "Hash"), (derived, "Default")] { if x { ds.push(n); } }
    doc(r, 40, 0, &mut out);
    if error && r.pct(40) { out += "#[non_exhaustive]\n"; }
    if !ds.is_empty() { let _ = writeln!(out, "#[derive({})]", ds.join(", ")); }
    let id = w.adts.len();
    match &kind {
        Kind::New(t) => { let t = w.text(t); let _ = writeln!(out, "pub struct {name}(pub {t});"); }
        Kind::Struct(fs) => { let _ = writeln!(out, "pub struct {name} {{"); for (f, t) in fs { doc(r, 14, 1, &mut out); let t = w.text(t); let _ = writeln!(out, "    pub {f}: {t},"); } out += "}\n"; }
        Kind::Enum(vs) => { let _ = writeln!(out, "pub enum {name} {{"); let mut d = derived; for (v, p) in vs { doc(r, 14, 1, &mut out); match p { Payload::Unit => { if d { out += "    #[default]\n"; d = false; } let _ = writeln!(out, "    {v},"); } Payload::Tuple(t) => { let t: Vec<String> = t.iter().map(|t| w.text(t)).collect(); let _ = writeln!(out, "    {v}({}),", t.join(", ")); } Payload::Fields(fs) => { let f: Vec<String> = fs.iter().map(|(f, t)| format!("{f}: {}", w.text(t))).collect(); if f.len() < 3 { let _ = writeln!(out, "    {v} {{ {} }},", f.join(", ")); } else { let _ = writeln!(out, "    {v} {{\n        {},\n    }},", f.join(",\n        ")); } } } } out += "}\n"; }
    }
    // What `Debug` or `Display` would do.
    let _ = writeln!(out, "\nimpl Digest for {name} {{\n    fn digest(&self, out: &mut Out) {{");
    match &kind {
        Kind::New(_) => { let _ = writeln!(out, "        self.0.digest(out);"); }
        Kind::Struct(fs) => { let mut s = format!("out.text(\"{name}\")"); for (f, _) in fs.iter().take(8) { let _ = write!(s, "{DOT}.field(\"{f}\", &self.{f})"); } line(&format!("{s}{DOT}.finish();"), 2, &mut out); }
        Kind::Enum(vs) => { out += "        match self {\n"; for (v, p) in vs { match p { Payload::Unit => { let _ = writeln!(out, "            {name}::{v} => out.text(\"{}\").finish(),", v.to_lowercase()); } Payload::Tuple(t) => { let x = ["first", "second"]; let _ = writeln!(out, "            {name}::{v}({}) => out.text(\"{}\"){}.finish(),", x[..t.len()].join(", "), v.to_lowercase(), x[..t.len()].iter().map(|x| format!(".put({x})")).collect::<String>()); } Payload::Fields(fs) => { let _ = writeln!(out, "            {name}::{v} {{ {} }} => {{", if fs.len() > 2 { format!("{}, ..", fs[0].0) } else { fs.iter().map(|f| f.0.clone()).collect::<Vec<_>>().join(", ") }); for (f, _) in fs.iter().take(if fs.len() > 2 { 1 } else { 2 }) { let _ = writeln!(out, "                out.field(\"{f}\", {f});"); } out += "            }\n"; } } } out += "        }\n"; }
    }
    out += "    }\n}\n";
    let rank = 1 + ts.iter().map(|t| w.rank(t)).max().unwrap_or(0);
    let mut x = Adt { name: name.clone(), rank, m: w.m, kind, copy, clone, eq, ord, default: false, debug, display, hash, new: None, ops: vec![], traits: vec![], taken };
    x.taken.insert("new".into());
    if let Kind::Struct(fs) = &x.kind { if r.pct(55) {
        // Some fields are parameters, the others start with something.
        let fs = fs.clone();
        let mut g = G::new(w, r);
        g.cheap = true;
        let (mut ps, mut ts, mut vs) = (vec![], vec![], vec![]);
        for (f, t) in &fs { if ps.len() < 4 && g.r.pct(60) { let s = g.w.text(t); ps.push(format!("{f}: {s}")); ts.push(t.clone()); vs.push(f.clone()); } else { let e = g.make(t); vs.push(format!("{f}: {e}")); } }
        let mut s = String::new();
        line(&format!("pub {}fn new({PAREN}{}{END}) -> Self {{", if g.r.pct(8) && vs.iter().all(|v| !v.contains('(') && !v.contains('[')) { "const " } else { "" }, ps.join(&format!(",{SEP}"))), 1, &mut s);
        line(&format!("Self {}", fields(&vs)), 2, &mut s);
        let _ = write!(out, "\nimpl {name} {{\n{s}    }}\n}}\n");
        x.new = Some(ts);
    } }
    let new = x.new.clone();
    x.default = derived || by_hand;
    w.add_adt(x);
    if by_hand && !derived {
        let e = { let a = &mut w.adts[id]; a.default = false; let mut g = G::new(w, r); g.cheap = true; let e = g.make_adt(id, 0); g.w.adts[id].default = true; e };
        out += &format!("\nimpl Default for {name} {{\n    fn default() -> Self {{\n");
        line(&e, 2, &mut out);
        out += "    }\n}\n";
    }
    let _ = new;
    if small && r.pct(35) { out += &items::operators(w, r, id); }
    else if small && r.pct(50) { let Kind::New(T::I(s)) = &w.adts[id].kind else { unreachable!() }; let s = *s; let _ = write!(out, "\nimpl From<{s}> for {name} {{\n    fn from(value: {s}) -> Self {{\n        {name}(value)\n    }}\n}}\n\nimpl From<{name}> for {s} {{\n    fn from(value: {name}) -> Self {{\n        value.0\n    }}\n}}\n"); }
    if display { out += &display_impl(w, r, id); }
    out
}
fn display_impl(w: &mut World, r: &mut Rng, id: usize) -> String {
    let name = w.adts[id].name.clone();
    let mut out = format!("\nimpl fmt::Display for {name} {{\n    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {{\n");
    let say = |r: &mut Rng| { let n = 1 + r.below(4); names::sentence(r, n).to_lowercase() };
    let how = |w: &World, t: &T| if w.display(t) { Some("{}") } else if w.debug(t) { Some("{:?}") } else { None };
    match &w.adts[id].kind {
        Kind::New(t) => { let _ = writeln!(out, "        {}", match how(w, t) { Some(h) => format!("write!(f, \"{} {h}\", self.0)", say(r)), None => format!("f.write_str(\"{}\")", say(r)) }); }
        Kind::Struct(fs) => { let (mut s, mut a) = (say(r), String::new()); for (n, t) in fs.iter().take(3) { if let Some(h) = how(w, t) { let _ = write!(s, " {h}"); let _ = write!(a, ", self.{n}"); } } let _ = writeln!(out, "        write!(f, \"{s}\"{a})"); }
        Kind::Enum(vs) => { out += "        match self {\n"; for (v, p) in vs { let s = say(r); let _ = match p {
            Payload::Unit => writeln!(out, "            {name}::{v} => f.write_str(\"{s}\"),"),
            Payload::Tuple(t) => match how(w, &t[0]) { Some(h) => writeln!(out, "            {name}::{v}(x{}) => write!(f, \"{s}: {h}\", x),", if t.len() > 1 { ", .." } else { "" }), None => writeln!(out, "            {name}::{v}(..) => write!(f, \"{s}\"),") },
            Payload::Fields(fs) => match how(w, &fs[0].1) { Some(h) => writeln!(out, "            {name}::{v} {{ {0}, .. }} => write!(f, \"{s} {1}\"),", fs[0].0, h.replace('{', &format!("{{{}", fs[0].0))), None => writeln!(out, "            {name}::{v} {{ .. }} => write!(f, \"{s}\"),") },
        }; } out += "        }\n"; }
    }
    out + "    }\n}\n"
}
fn field(w: &mut World, r: &mut Rng, error: bool) -> T { loop { let t = w.some_type(r, if error { 0 } else { 1 }); if (!error || w.clone(&t)) && w.rank(&t) < 5 { return t; } } }

/// Calls of all fns that nothing has called yet, and of some others.
pub fn checks(w: &mut World, r: &mut Rng) -> String {
    let m = w.m;
    let todo: Vec<usize> = w.mods[m].fns.iter().copied().filter(|&f| !w.fns[f].called || r.pct(12)).collect();
    let (mut out, mut calls) = (String::new(), String::new());
    for (i, fs) in todo.chunks(14).enumerate() {
        let mut g = G::new(w, r);
        g.var("seed", T::I("u64")); g.var("out", T::Out);
        let mut body = String::new();
        for _ in 0..2 { g.stmt(1, 1, &mut body); }
        for &f in fs {
            let x = g.w.fns[f].clone();
            g.cost = 0; g.w.fns[f].called = true;
            let mut mine = String::new();
            let at = match (x.adt, x.recv) {
                (None, _) => x.name.clone(), (Some(a), Recv::None) => format!("{}::{}", g.w.adt(a), x.name),
                (Some(a), k) => { let t = T::Adt(a); let set = k == Recv::Mut; let p = if set { None } else { g.place(|_, u| *u == t) }; let v = match p { Some(p) => p.recv, None => { let y = g.local(); let e = g.with(false, |g| g.make_adt(a, 1)); line(&format!("let {}{y} = {e};", if set { "mut " } else { "" }), 1, &mut body); mine = y.clone(); if !set { g.new_var(&y, t, false); } y } }; format!("{v}.{}", x.name) }
            };
            let a = g.all(&x.params, 1);
            let c = format!("{at}{}", args(&a));
            if x.recv == Recv::Mut && !mine.is_empty() && x.ret == T::Unit { g.new_var(&mine, T::Adt(x.adt.unwrap()), false); }
            if x.ret == T::Unit { line(&format!("{c};"), 1, &mut body); } else if let T::Iter(_) = x.ret { line(&format!("for item in {c}.take(20) {{"), 1, &mut body); line("out.put(&item);", 2, &mut body); line("}", 1, &mut body); } else if a.iter().any(|x| x.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|w| w == "out")) { let y = g.local(); line(&format!("let {y} = {c};"), 1, &mut body); line(&format!("out.put(&{y});"), 1, &mut body); } else { line(&format!("out.put(&{c});"), 1, &mut body); }
            if g.vars.len() > 12 { g.vars.drain(2..6); }
        }
        let _ = write!(out, "fn check_{i}(seed: u64, out: &mut Out) {{\n{body}}}\n\n");
        let _ = writeln!(calls, "    check_{i}(seed, out);");
    }
    out + &format!("pub fn check(seed: u64, out: &mut Out) {{\n{calls}}}\n")
}
