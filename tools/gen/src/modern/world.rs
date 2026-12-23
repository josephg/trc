//! What the program has so far: types, fns, traits, and what a module can see of them.
use super::*;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum T {
    /// Integers.
    I(S),
    F64,
    Bool,
    Char,
    Unit,
    /// `&'static str`, which is what types hold.
    Stat,
    /// `&str` that lives as long as something here.
    Str,
    String,
    Adt(usize),
    Opt(Box<T>),
    Res(Box<T>, usize),
    Vec(Box<T>),
    Sl(Box<T>),
    Arr(Box<T>, usize),
    Ref(Box<T>),
    Tup(Box<T>, Box<T>),
    Bx(Box<T>),
    Rc(Box<T>),
    Map(Box<T>, Box<T>),
    /// `Box<dyn Trait>`.
    Dyn(usize),
    /// Something with the trait, behind a reference: `&dyn Trait`, `&T`, `&impl Trait`.
    Has(usize),
    /// `&mut Out`.
    Out,
    /// `impl Iterator<Item = ..>`, as a result.
    Iter(Box<T>),
}
pub fn bx(t: T) -> Box<T> { Box::new(t) }

pub enum Kind { Struct(Vec<(String, T)>), New(T), Enum(Vec<(String, Payload)>) }
#[derive(Clone)]
pub enum Payload { Unit, Tuple(Vec<T>), Fields(Vec<(String, T)>) }

pub struct Adt {
    pub name: String,
    pub m: usize,
    pub kind: Kind,
    pub copy: bool,
    pub clone: bool,
    pub eq: bool,
    pub ord: bool,
    pub default: bool,
    pub debug: bool,
    pub display: bool,
    /// Types in types in types.
    pub rank: usize,
    pub hash: bool,
    /// Parameters of `new`, if it has one.
    pub new: Option<Vec<T>>,
    /// Operators, `|` and the like, that take and give the type.
    pub ops: Vec<S>,
    pub traits: Vec<usize>,
    /// Names of methods and fields.
    pub taken: HashSet<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Recv { None, Ref, Mut, Own }

#[derive(Clone)]
pub struct F {
    pub name: String,
    pub m: usize,
    pub adt: Option<usize>,
    pub recv: Recv,
    pub params: Vec<T>,
    pub ret: T,
    pub cost: u64,
    pub called: bool,
}
pub struct Tr { pub name: String, pub m: usize, pub methods: Vec<(String, Vec<T>, T)>, pub impls: Vec<usize>, pub digest: bool, pub cost: u64 }

#[derive(Default)]
pub struct Mod {
    pub path: String,
    pub near: Vec<usize>,
    pub adts: Vec<usize>,
    pub fns: Vec<usize>,
    pub traits: Vec<usize>,
    /// Constants with their types.
    pub consts: Vec<(String, T)>,
    pub err: Option<usize>,
    /// Names of other modules that the text uses, with the module.
    pub uses: BTreeMap<String, usize>,
}

pub struct World {
    pub later: Later,
    pub vocab: Vec<S>,
    pub adts: Vec<Adt>,
    pub fns: Vec<F>,
    pub traits: Vec<Tr>,
    /// Which of a trait's methods have a body there.
    pub provided: HashMap<usize, Vec<bool>>,
    pub mods: Vec<Mod>,
    taken: HashSet<String>,
    /// `impl From<A> for B`, between types.
    pub from: HashSet<(usize, usize)>,
    /// Of the module being made.
    pub m: usize,
    pub by_ret: HashMap<T, Vec<usize>>,
    pub seen_adts: Vec<usize>,
    pub seen_traits: Vec<usize>,
    pub seen_consts: Vec<(String, T, usize)>,
}

impl World {
    pub fn new(cfg: &Cfg, r: &mut Rng) -> World {
        World { later: cfg.later, vocab: names::vocabulary(r, 400 + cfg.lines / 60), adts: vec![], fns: vec![], traits: vec![], provided: HashMap::new(), mods: vec![], taken: ["ToText", "BTreeMap", "Write", "Debug", "Display", "Ordering", "PhantomData", "Hasher", "Iterator", "FromStr", "Add", "Sub", "Vec", "String", "Box", "Option", "Result", "Digest", "Out", "Entry", "Rc", "Cell", "Range", "Index", "Hash", "Deref"].iter().map(|s| s.to_string()).collect(), from: HashSet::new(), m: 0,
            by_ret: HashMap::new(), seen_adts: vec![], seen_traits: vec![], seen_consts: vec![] }
    }
    /// A name nothing else in the program has.
    pub fn fresh(&mut self, r: &mut Rng, make: fn(&mut Rng) -> String) -> String {
        for i in 0.. { let s = make(r); let s = if i > 3 { format!("{s}{}", r.range(2, 99999)) } else { s }; if self.taken.insert(s.clone()) { return s; } }
        unreachable!()
    }
    pub fn fresh_type(&mut self, r: &mut Rng) -> String { self.fresh(r, names::type_name) }
    pub fn fresh_fn(&mut self, r: &mut Rng) -> String { self.fresh(r, names::fn_name) }
    pub fn fresh_const(&mut self, r: &mut Rng) -> String { self.fresh(r, names::const_name) }
    pub fn fresh_mod(&mut self, r: &mut Rng, taken: &mut HashSet<String>) -> String {
        for i in 0.. { let s = names::mod_name(r); let s = if i > 2 { format!("{s}{}", r.range(2, 999)) } else { s };
            if !["alloc", "digest", "main", "fmt", "time", "std"].contains(&&*s) && taken.insert(s.clone()) { return s; } }
        unreachable!()
    }
    pub fn word(&self, r: &mut Rng) -> S { let n = self.vocab.len(); self.vocab[r.zipf(n)] }
    /// A word that is not in `taken` yet.
    pub fn word_not(&self, r: &mut Rng, taken: &mut HashSet<String>) -> String {
        for i in 0.. { let s = self.word(r); let s = if i > 5 { format!("{s}{}", r.range(2, 999)) } else { s.to_string() }; if taken.insert(s.clone()) { return s; } }
        unreachable!()
    }
    pub fn enter(&mut self, m: usize) {
        self.m = m;
        self.by_ret.clear(); self.seen_adts.clear(); self.seen_traits.clear(); self.seen_consts.clear();
        for n in self.mods[m].near.clone() {
            for f in self.mods[n].fns.clone() { self.see_fn(f); }
            self.seen_adts.extend(self.mods[n].adts.clone());
            self.seen_traits.extend(self.mods[n].traits.clone());
            for (c, t) in self.mods[n].consts.clone() { self.seen_consts.push((c, t, n)); }
        }
    }
    fn see_fn(&mut self, f: usize) { self.by_ret.entry(self.fns[f].ret.clone()).or_default().push(f); }
    pub fn add_fn(&mut self, f: F) { let i = self.fns.len(); self.mods[self.m].fns.push(i); self.fns.push(f); self.see_fn(i); }
    pub fn add_adt(&mut self, a: Adt) -> usize { let i = self.adts.len(); self.mods[self.m].adts.push(i); self.seen_adts.push(i); self.adts.push(a); i }
    pub fn add_const(&mut self, name: &str, t: T) { let m = self.m; self.mods[m].consts.push((name.into(), t.clone())); self.seen_consts.push((name.into(), t, m)); }
    /// Error types within reach.
    pub fn reach_err(&self) -> Vec<usize> { let mut v: Vec<usize> = self.mods[self.m].near.iter().filter_map(|&n| self.mods[n].err).collect(); v.sort(); v.dedup(); v }
    pub fn uses(&mut self, name: &str, home: usize) { if home != self.m { let m = self.m; self.mods[m].uses.insert(name.into(), home); } }
    /// The name of a type, noted as used here.
    pub fn adt(&mut self, a: usize) -> String { let (n, m) = (self.adts[a].name.clone(), self.adts[a].m); self.uses(&n, m); n }
    pub fn tr(&mut self, a: usize) -> String { let (n, m) = (self.traits[a].name.clone(), self.traits[a].m); self.uses(&n, m); n }

    pub fn copy(&self, t: &T) -> bool {
        match t { T::I(_) | T::F64 | T::Bool | T::Char | T::Unit | T::Stat | T::Str | T::Sl(_) | T::Ref(_) | T::Has(_) => true, T::Adt(a) => self.adts[*a].copy, T::Opt(t) | T::Arr(t, _) => self.copy(t), T::Tup(a, b) => self.copy(a) && self.copy(b), T::Res(t, e) => self.copy(t) && self.adts[*e].copy, _ => false }
    }
    pub fn clone(&self, t: &T) -> bool {
        match t { T::Adt(a) => self.adts[*a].clone, T::Opt(t) | T::Arr(t, _) | T::Vec(t) | T::Bx(t) => self.clone(t), T::Tup(a, b) | T::Map(a, b) => self.clone(a) && self.clone(b), T::Res(t, e) => self.clone(t) && self.adts[*e].clone, T::Dyn(_) | T::Out | T::Iter(_) => false, _ => true }
    }
    pub fn eq(&self, t: &T) -> bool {
        match t { T::Adt(a) => self.adts[*a].eq, T::Opt(t) | T::Arr(t, _) | T::Vec(t) | T::Bx(t) | T::Sl(t) | T::Ref(t) => self.eq(t), T::Tup(a, b) => self.eq(a) && self.eq(b), T::I(_) | T::Bool | T::Char | T::Stat | T::Str | T::String => true, _ => false }
    }
    pub fn rank(&self, t: &T) -> usize {
        match t { T::Adt(a) => self.adts[*a].rank, T::Opt(t) | T::Arr(t, _) | T::Vec(t) | T::Bx(t) | T::Rc(t) => self.rank(t), T::Tup(a, b) | T::Map(a, b) => self.rank(a).max(self.rank(b)), T::Dyn(_) => 1, _ => 0 }
    }
    pub fn hash(&self, t: &T) -> bool {
        match t { T::Adt(a) => self.adts[*a].hash, T::Opt(t) | T::Arr(t, _) => self.hash(t), T::Tup(a, b) => self.hash(a) && self.hash(b), T::I(_) | T::Bool | T::Char | T::Stat => true, _ => false }
    }
    pub fn ord(&self, t: &T) -> bool {
        match t { T::Adt(a) => self.adts[*a].ord, T::Opt(t) | T::Arr(t, _) | T::Vec(t) => self.ord(t), T::Tup(a, b) => self.ord(a) && self.ord(b), T::I(_) | T::Bool | T::Char | T::Stat | T::String => true, _ => false }
    }
    pub fn debug(&self, t: &T) -> bool {
        match t { T::Adt(a) => self.adts[*a].debug, T::Opt(t) | T::Arr(t, _) | T::Vec(t) | T::Bx(t) | T::Rc(t) | T::Sl(t) | T::Ref(t) => self.debug(t), T::Tup(a, b) | T::Map(a, b) => self.debug(a) && self.debug(b), T::Res(t, e) => self.debug(t) && self.adts[*e].debug, T::Dyn(_) | T::Has(_) | T::Out | T::Iter(_) => false, _ => true }
    }
    pub fn display(&self, t: &T) -> bool {
        match t { T::Adt(a) => self.adts[*a].display, T::Bx(t) | T::Ref(t) => self.display(t), T::I(_) | T::F64 | T::Bool | T::Char | T::Str | T::Stat | T::String => true, _ => false }
    }
    pub fn default(&self, t: &T) -> bool {
        match t { T::Adt(a) => self.adts[*a].default, T::Tup(a, b) => self.default(a) && self.default(b), T::Bx(t) => self.default(t), T::Arr(..) | T::Res(..) | T::Rc(_) | T::Dyn(_) | T::Has(_) | T::Ref(_) | T::Out | T::Iter(_) | T::Sl(_) => false, _ => true }
    }
    pub fn text(&mut self, t: &T) -> String {
        match t {
            T::I(s) => s.to_string(), T::F64 => "f64".into(), T::Bool => "bool".into(), T::Char => "char".into(), T::Unit => "()".into(), T::Stat => "&'static str".into(), T::Str => "&str".into(), T::String => "String".into(),
            T::Adt(a) => self.adt(*a), T::Opt(t) => format!("Option<{}>", self.text(t)), T::Res(t, e) => { let t = self.text(t); format!("Result<{t}, {}>", self.adt(*e)) } T::Vec(t) => format!("Vec<{}>", self.text(t)), T::Sl(t) => format!("&[{}]", self.text(t)),
            T::Arr(t, n) => format!("[{}; {n}]", self.text(t)), T::Ref(t) => format!("&{}", self.text(t)), T::Tup(a, b) => { let a = self.text(a); format!("({a}, {})", self.text(b)) } T::Bx(t) => format!("Box<{}>", self.text(t)), T::Rc(t) => format!("Rc<{}>", self.text(t)),
            T::Map(a, b) => { let a = self.text(a); format!("BTreeMap<{a}, {}>", self.text(b)) } T::Dyn(a) => format!("Box<dyn {}>", self.tr(*a)), T::Has(a) => format!("&dyn {}", self.tr(*a)), T::Out => "&mut Out".into(), T::Iter(t) => format!("impl Iterator<Item = {}>", self.text(t)),
        }
    }
    /// An integer type.
    pub fn int(&self, r: &mut Rng) -> T { T::I(["usize", "u32", "u64", "u8", "i32", "u16", "i64"][r.weighted(&[46.0, 28.0, 9.0, 8.0, 5.0, 2.0, 2.0])]) }
    /// Of a local, a parameter, a field.
    pub fn some_type(&self, r: &mut Rng, d: usize) -> T {
        match r.weighted(&[20.0, 7.0, 2.0, 1.2, 5.0, 3.0, if self.seen_adts.is_empty() { 0.0 } else { 28.0 }, if d == 0 { 0.0 } else { 9.0 }, if d == 0 { 0.0 } else { 9.0 }, if d == 0 { 0.0 } else { 1.2 }, if d == 0 { 0.0 } else { 1.5 }, if d == 0 { 0.0 } else { 1.2 }, if d == 0 { 0.0 } else if self.later.lib { 3.0 } else { 0.8 }, if d == 0 { 0.0 } else { 0.8 }, if d == 0 || self.boxable().is_empty() { 0.0 } else { 1.0 }]) {
            0 => self.int(r), 1 => T::Bool, 2 => T::Char, 3 => T::F64, 4 => T::Stat, 5 => T::String,
            6 => { let n = self.seen_adts.len(); T::Adt(self.seen_adts[n - 1 - r.zipf(n)]) }
            7 => T::Opt(bx(self.some_type(r, d - 1))), 8 => T::Vec(bx(self.some_type(r, d - 1))), 9 => T::Arr(bx(self.int(r)), r.range(2, 6) as usize),
            10 => T::Tup(bx(self.int(r)), bx(self.some_type(r, 0))), 11 => T::Bx(bx(self.some_type(r, 0))), 12 => T::Rc(bx(self.some_type(r, 0))), 13 => T::Map(bx(T::I("u32")), bx(self.some_type(r, 0))),
            _ => { let v = self.boxable(); T::Dyn(v[r.below(v.len())]) }
        }
    }
    /// Traits that some type has already.
    pub fn boxable(&self) -> Vec<usize> { self.seen_traits.iter().copied().filter(|&t| self.traits[t].digest && self.traits[t].impls.iter().any(|&a| self.sees(a))).collect() }
    pub fn sees(&self, a: usize) -> bool { let m = self.adts[a].m; m == self.m || self.mods[self.m].near.contains(&m) }
}
