//! The `generics` profile: generic code whose number of instances is a parameter, and the same program with every
//! instance written out by hand.
//!
//! Each module is generated once, as text with markers where type parameters and names of generic items occur. The
//! generic form renders the items once with `<T, U>`; the hand-written form renders them once per type set, with
//! the types substituted and appended to the names. Generation never looks at the number of instances or uses, so
//! the items are byte-identical for every `--instances` and `--uses`.
//!
//! Items have parameters `<T>` or `<T, U>`. A module has a fixed random list of type sets; an item only refers to others
//! with its own parameters passed through (`T` as `T`, `U` as `U`), so that every fn has exactly as many instances
//! as there are type sets in use. Everything not called by another generic fn is called by `drive_N`, one per use.
//!
//! There are no bounds, so generic code can only move `T`, borrow it, or copy it through a raw pointer; a small model
//! of moves and borrows keeps the bodies acceptable to rustc.

use crate::names;
use crate::rng::Rng;
use std::collections::HashSet;

pub struct Cfg {
    pub seed: u64,
    /// Code lines of generic items, before any are repeated.
    pub lines: usize,
    /// Distinct type sets per generic item, 1..=MAX_INSTANCES.
    pub instances: usize,
    /// Uses of each item; use `i` has type set `i % instances`.
    pub uses: usize,
    pub handwritten: bool,
    /// Allow `(x as *const P<T, U>)`; see `shield`.
    pub paren_commas: bool,
}

pub const MAX_INSTANCES: usize = POOL.len();

/// Type arguments: (type, tag used in names).
const POOL: [(&str, &str); 16] = [
    ("u8", "u8"), ("i16", "i16"), ("u32", "u32"), ("i64", "i64"), ("bool", "bool"), ("char", "char"),
    ("&'static u32", "ref"), ("&'static str", "str"), ("&'static [u16]", "hws"), ("Tiny1", "tiny"), ("Duo2", "duo"),
    ("(u8, i64)", "tup"), ("Big5", "big"), ("[u32; 12]", "arr"), ("()", "nil"), ("Mode3", "mode"),
];

/// Construction and hashing of the type arguments. Emitted whole, whatever types are used.
const SUPPORT: &str = r#"
extern "C" {
    fn malloc(size: usize) -> *mut u8;
}

pub struct Tiny1(pub u8);

pub struct Duo2 {
    pub lo: u32,
    pub hi: u16,
}

pub struct Big5 {
    pub words: [u64; 3],
    pub delta: i64,
    pub flag: bool,
}

pub enum Mode3 {
    Idle,
    Step(u32),
    Jump { from: u16, to: u64 },
}

static CELLS: [u32; 4] = [11, 222, 3333, 44444];
static HALVES: [u16; 6] = [7, 77, 777, 7777, 17777, 27777];

/// Uninitialised memory; never freed.
pub fn grab(size: usize) -> *mut u8 {
    unsafe { malloc(size) }
}
pub fn mk_u8(s: u64) -> u8 {
    s as u8
}
pub fn mk_i16(s: u64) -> i16 {
    s as i16
}
pub fn mk_u32(s: u64) -> u32 {
    s as u32
}
pub fn mk_i64(s: u64) -> i64 {
    s as i64
}
pub fn mk_bool(s: u64) -> bool {
    s % 2 == 1
}
pub fn mk_char(s: u64) -> char {
    (b'a' + (s % 26) as u8) as char
}
pub fn mk_ref(s: u64) -> &'static u32 {
    &CELLS[(s % 4) as usize]
}
pub fn mk_str(s: u64) -> &'static str {
    match s % 4 {
        0 => "",
        1 => "one",
        2 => "twenty-two",
        _ => "three hundred",
    }
}
pub fn mk_hws(s: u64) -> &'static [u16] {
    &HALVES[(s % 6) as usize..]
}
pub fn mk_tiny(s: u64) -> Tiny1 {
    Tiny1(s as u8)
}
pub fn mk_duo(s: u64) -> Duo2 {
    Duo2 { lo: s as u32, hi: (s >> 7) as u16 }
}
pub fn mk_tup(s: u64) -> (u8, i64) {
    (s as u8, (s >> 3) as i64)
}
pub fn mk_big(s: u64) -> Big5 {
    Big5 { words: [s, s ^ 5, s >> 9], delta: s as i64, flag: s % 3 == 0 }
}
pub fn mk_arr(s: u64) -> [u32; 12] {
    let mut r = [s as u32; 12];
    r[(s % 12) as usize] = 9;
    r
}
pub fn mk_nil(_s: u64) {}
pub fn mk_mode(s: u64) -> Mode3 {
    match s % 3 {
        0 => Mode3::Idle,
        1 => Mode3::Step(s as u32),
        _ => Mode3::Jump { from: s as u16, to: s },
    }
}
pub fn dg_u8(v: &u8) -> u64 {
    *v as u64
}
pub fn dg_i16(v: &i16) -> u64 {
    *v as u64
}
pub fn dg_u32(v: &u32) -> u64 {
    *v as u64
}
pub fn dg_i64(v: &i64) -> u64 {
    *v as u64
}
pub fn dg_bool(v: &bool) -> u64 {
    *v as u64
}
pub fn dg_char(v: &char) -> u64 {
    *v as u64
}
pub fn dg_ref(v: &&'static u32) -> u64 {
    **v as u64
}
pub fn dg_str(v: &&'static str) -> u64 {
    let bytes = (*v).as_bytes();
    let mut acc = 1;
    for i in 0..bytes.len() {
        acc = mix(acc, bytes[i] as u64);
    }
    acc
}
pub fn dg_hws(v: &&'static [u16]) -> u64 {
    let mut acc = 2;
    for i in 0..(*v).len() {
        acc = mix(acc, (*v)[i] as u64);
    }
    acc
}
pub fn dg_tiny(v: &Tiny1) -> u64 {
    v.0 as u64
}
pub fn dg_duo(v: &Duo2) -> u64 {
    mix(v.lo as u64, v.hi as u64)
}
pub fn dg_tup(v: &(u8, i64)) -> u64 {
    mix(v.0 as u64, v.1 as u64)
}
pub fn dg_big(v: &Big5) -> u64 {
    mix(mix(mix(v.words[0], v.words[1]), mix(v.words[2], v.delta as u64)), v.flag as u64)
}
pub fn dg_arr(v: &[u32; 12]) -> u64 {
    let mut acc = 3;
    for i in 0..12 {
        acc = mix(acc, v[i] as u64);
    }
    acc
}
pub fn dg_nil(_v: &()) -> u64 {
    4
}
pub fn dg_mode(v: &Mode3) -> u64 {
    match v {
        Mode3::Idle => 5,
        Mode3::Step(n) => mix(6, *n as u64),
        Mode3::Jump { from, to } => mix(*from as u64, *to),
    }
}
"#;

// Markers. `D*`: list at a declaration or in a type; `P*`: turbofish; `I*`: arguments left to inference.
const T: &str = "\x01";
const U: &str = "\x02";
const D: [&str; 3] = ["", "\x03", "\x04"]; // by arity: <T> and <T, U>
const P: [&str; 3] = ["", "\x05", "\x06"];
const I: [&str; 3] = ["", "\x07", "\x08"];
const IMPL: [&str; 3] = ["", "\x0e", "\x0f"]; // after `impl`: nothing in the hand-written form
const DU: &str = "\x10"; // the same three for `<U>` of a method
const PU: &str = "\x11";
const IU: &str = "\x12";
const TAG_T: &str = "\x13";
const TAG_U: &str = "\x14";
const DOC: &str = "\x15"; // starts a comment line; only in the first copy

type Set = (usize, usize); // indices into POOL

#[derive(Clone, Copy)]
enum Mode {
    /// Generic items.
    Generic,
    /// Uses of generic items for a type set.
    Use(Set),
    /// Items and uses by hand; the flag keeps comments.
    Hand(Set, bool),
}

fn render(s: &str, mode: Mode, out: &mut String) {
    let (t, u, tt, tu) = match mode {
        Mode::Generic => ("T", "U", "", ""),
        Mode::Use((a, b)) | Mode::Hand((a, b), _) => (POOL[a].0, POOL[b].0, POOL[a].1, POOL[b].1),
    };
    let hand = matches!(mode, Mode::Hand(..));
    let mut skip = false;
    for c in s.chars() {
        if skip {
            skip = c != '\n';
            continue;
        }
        // (text before the arguments, which arguments: bit 0 T, bit 1 U)
        let (open, which) = match c {
            '\x01' => { out.push_str(t); continue; }
            '\x02' => { out.push_str(u); continue; }
            '\x13' => { out.push_str(tt); continue; }
            '\x14' => { out.push_str(tu); continue; }
            '\x15' => { skip = matches!(mode, Mode::Hand(_, false)); continue; }
            '\x0e' | '\x0f' if hand => continue,
            '\x03' | '\x0e' => ("<", 1),
            '\x04' | '\x0f' => ("<", 3),
            '\x05' => ("::<", 1),
            '\x06' => ("::<", 3),
            '\x07' => ("", 1),
            '\x08' => ("", 3),
            '\x10' => ("<", 2),
            '\x11' => ("::<", 2),
            '\x12' => ("", 2),
            c => { out.push(c); continue; }
        };
        if hand {
            for (bit, tag) in [(1, tt), (2, tu)] {
                if which & bit != 0 {
                    out.push('_');
                    out.push_str(tag);
                }
            }
        } else if !open.is_empty() {
            out.push_str(open);
            out.push_str(match which { 1 => t, 2 => u, _ => "" });
            if which == 3 {
                out.push_str(&format!("{t}, {u}"));
            }
            out.push('>');
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
enum Ty {
    Unit, U64, U32, Usize, Bool, T, U,
    Adt(usize),
    Arr(Box<Ty>, usize),
    Ref(Box<Ty>),
    Mut(Box<Ty>),
    /// `*mut` to so many initialised elements.
    Ptr(Box<Ty>, usize),
}
fn rf(t: &Ty) -> Ty {
    Ty::Ref(Box::new(t.clone()))
}
fn mt(t: &Ty) -> Ty {
    Ty::Mut(Box::new(t.clone()))
}

struct Field {
    name: String,
    ty: Ty,
}
#[derive(PartialEq, Clone, Copy)]
enum Shape { Unit, Tuple, Named }
struct Variant {
    name: String,
    shape: Shape,
    fields: Vec<Field>,
}
#[derive(PartialEq, Clone, Copy)]
enum Kind { Struct, Enum, Buf }
struct Adt {
    name: String,
    arity: usize,
    kind: Kind,
    variants: Vec<Variant>,
    /// Values of type T or U inside.
    weight: usize,
    /// Its `make` and `key`; `pick` follows `key`, once per parameter.
    make: usize,
    key: usize,
}

#[derive(PartialEq, Clone, Copy)]
enum Recv { None, Ref, Mut, Val }
struct Func {
    name: String,
    /// Type parameters in scope, including those of the impl.
    arity: usize,
    adt: Option<usize>,
    recv: Recv,
    params: Vec<(String, Ty)>,
    ret: Ty,
    cost: u64,
    called: bool,
    text: String,
}

#[derive(Clone)]
struct Local {
    name: String,
    ty: Ty,
    depth: usize,
    mutable: bool,
    moved: bool,
    /// Kept to the end of the body, so that there always is a `T` to copy.
    anchor: bool,
}

/// Dynamic cost allowed per fn; bounds the run time of the program.
const MAX_COST: u64 = 1500;

struct Module {
    rng: Rng,
    adts: Vec<Adt>,
    fns: Vec<Func>,
    dup: usize,
    lines: usize,
    used: HashSet<String>,
    // The fn being generated.
    arity: usize,
    ret: Ty,
    locals: Vec<Local>,
    names: HashSet<String>,
    /// Locals borrowed for now, and locals not to be touched at all.
    frozen: Vec<usize>,
    locked: Vec<usize>,
    /// Borrows below this index last to the end of the block, others to the end of the statement.
    held: usize,
    depth: usize,
    mult: u64,
    cost: u64,
    out: String,
}

/// Is this built from literals and operators only?
fn constant(e: &str) -> bool {
    e.split(|c: char| !c.is_alphanumeric()).all(|w| w.is_empty() || w.starts_with(|c: char| c.is_ascii_digit()))
}

/// Rewrites `(e)` as `({ e })` where a comma of a generic argument list is directly inside the parentheses, as in
/// `(p as *const Pair<T, U>).read()`. `core` takes such an expression for a tuple
/// (tests/known_failures/paren_generic_comma.rs). Both forms get the braces, so that they stay comparable.
fn shield(s: &str) -> String {
    // Open brackets: (grouping parenthesis, position in `out`, comma seen, two arguments seen).
    let mut open: Vec<(bool, usize, bool, bool)> = vec![];
    let mut out = String::with_capacity(s.len() + s.len() / 50);
    let mut prev = '\n';
    for c in s.chars() {
        match c {
            '(' | '[' | '{' => open.push((c == '(' && !(prev.is_alphanumeric() || prev == '_' || prev < ' ' && prev != '\n'), out.len(), false, false)),
            ',' => if let Some(o) = open.last_mut() { o.2 = true; },
            '\x04' | '\x06' => if let Some(o) = open.last_mut() { o.3 = true; },
            ')' | ']' | '}' => if let Some((true, at, false, true)) = open.pop() {
                out.insert_str(at + 1, "{ ");
                out.push_str(" }");
            },
            _ => {}
        }
        out.push(c);
        prev = c;
    }
    out
}

fn code_lines(s: &str) -> usize {
    s.lines().filter(|l| !l.is_empty() && !l.contains(DOC)).count()
}
/// Gives a bare literal a suffix, where nothing else fixes its type.
fn typed(e: String, suffix: &str) -> String {
    if e.starts_with(|c: char| c.is_ascii_digit()) && e.chars().all(|c| c.is_ascii_hexdigit() || c == 'x') {
        e + suffix
    } else {
        e
    }
}

impl Module {
    fn new(seed: u64, i: usize) -> Module {
        let used = POOL.iter().map(|p| p.0.to_string()).collect();
        Module {
            rng: Rng::stream(seed, 5000 + i as u64), adts: vec![], fns: vec![], dup: 0, lines: 0, used, arity: 1, ret: Ty::Unit,
            locals: vec![], names: HashSet::new(), frozen: vec![], locked: vec![], held: 0, depth: 0, mult: 1, cost: 0,
            out: String::new(),
        }
    }

    // ---- names and types

    fn fresh(&mut self, f: impl Fn(&mut Rng) -> String) -> String {
        loop {
            let s = f(&mut self.rng);
            if self.used.insert(s.clone()) {
                return s;
            }
        }
    }
    fn local_name(&mut self) -> String {
        let base = self.rng.pick(names::NOUNS);
        let mut s = base.to_string();
        let mut n = 2;
        while !self.names.insert(s.clone()) {
            s = format!("{base}{n}");
            n += 1;
        }
        s
    }
    fn ty(&self, t: &Ty) -> String {
        match t {
            Ty::Unit => "()".into(),
            Ty::U64 => "u64".into(),
            Ty::U32 => "u32".into(),
            Ty::Usize => "usize".into(),
            Ty::Bool => "bool".into(),
            Ty::T => T.into(),
            Ty::U => U.into(),
            Ty::Adt(a) => format!("{}{}", self.adts[*a].name, D[self.adts[*a].arity]),
            Ty::Arr(t, n) => format!("[{}; {n}]", self.ty(t)),
            Ty::Ref(t) => format!("&{}", self.ty(t)),
            Ty::Mut(t) => format!("&mut {}", self.ty(t)),
            Ty::Ptr(t, _) => format!("*mut {}", self.ty(t)),
        }
    }
    fn small(&mut self) -> i64 {
        self.rng.range(1, 60)
    }
    fn doc(&mut self, ind: &str) -> String {
        if !self.rng.pct(45) {
            return String::new();
        }
        let mut s = String::new();
        for _ in 0..self.rng.range(1, 4) {
            let k = self.rng.range(4, 9) as usize;
            s += &format!("{DOC}{ind}/// {}.\n", names::sentence(&mut self.rng, k));
        }
        s
    }

    // ---- statements' plumbing

    fn line(&mut self, s: &str) {
        let ind = "    ".repeat(self.depth + 1);
        for l in s.lines() {
            self.out.push_str(&ind);
            self.out.push_str(l);
            self.out.push('\n');
        }
    }
    fn declare(&mut self, name: String, ty: Ty, mutable: bool) {
        self.locals.push(Local { name, ty, depth: self.depth, mutable, moved: false, anchor: false });
    }
    /// Runs `f` one block deeper; locals and borrows made inside end with it.
    fn nested<R>(&mut self, mult: u64, f: impl FnOnce(&mut Module) -> R) -> R {
        let (l, h, m) = (self.locals.len(), self.held, self.mult);
        let fr = self.frozen.len();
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

    // ---- places

    /// Places of type `want`: (text, local). A place that is a dereferenced reference starts with `*`.
    fn places(&self, want: &Ty, mutable: bool) -> Vec<(String, usize)> {
        let mut r = vec![];
        for (i, l) in self.locals.iter().enumerate() {
            if l.moved || self.locked.contains(&i) || (mutable && (self.frozen.contains(&i) || l.anchor)) {
                continue;
            }
            let (inner, deref) = match &l.ty {
                Ty::Ref(t) if !mutable => (&**t, true),
                Ty::Mut(t) => (&**t, true),
                Ty::Ref(_) => continue,
                t if mutable && !l.mutable => { let _ = t; continue; }
                t => (t, false),
            };
            if inner == want {
                r.push((format!("{}{}", if deref { "*" } else { "" }, l.name), i));
            }
            self.fields(&l.name, inner, want, i, 2, &mut r);
        }
        r
    }
    fn fields(&self, base: &str, t: &Ty, want: &Ty, root: usize, depth: usize, r: &mut Vec<(String, usize)>) {
        let Ty::Adt(a) = t else { return };
        if depth == 0 || self.adts[*a].kind != Kind::Struct {
            return;
        }
        for f in &self.adts[*a].variants[0].fields {
            let p = format!("{base}.{}", f.name);
            match &f.ty {
                t if t == want => r.push((p, root)),
                Ty::Arr(t, n) if **t == *want => r.extend((0..*n).map(|i| (format!("{p}[{i}]"), root))),
                t => self.fields(&p, t, want, root, depth - 1, r),
            }
        }
    }
    fn place(&mut self, want: &Ty, mutable: bool) -> Option<(String, usize)> {
        let mut v = self.places(want, mutable);
        if v.is_empty() {
            return None;
        }
        // Recent locals are more likely.
        let i = v.len() - 1 - self.rng.zipf(v.len());
        Some(v.swap_remove(i))
    }

    // ---- expressions

    fn copy_of(&mut self, place: &str, t: &Ty) -> String {
        let r = match place.strip_prefix('*') {
            Some(p) => format!("&*{p}"),
            None => format!("&{place}"),
        };
        if *t == Ty::T && !self.fns.is_empty() && self.rng.pct(60) {
            self.cost += 2 * self.mult;
            self.fns[self.dup].called = true;
            return format!("{}{}({r})", self.fns[self.dup].name, I[1]);
        }
        format!("unsafe {{ ({r} as *const {}).read() }}", self.ty(t))
    }

    /// Any value of the type.
    fn val(&mut self, t: &Ty, d: usize) -> String {
        match t {
            Ty::U64 => self.u64e(d),
            Ty::U32 => match (self.rng.below(3), self.place(&Ty::U32, false)) {
                (0 | 1, Some(p)) => p.0,
                (_, _) if d > 0 => format!("({} >> {}) as u32", typed(self.u64e(d - 1), "u64"), self.rng.range(1, 40)),
                _ => self.small().to_string(),
            },
            Ty::Usize => match (self.rng.below(3), self.place(&Ty::Usize, false)) {
                (0, Some(p)) => p.0,
                (1, _) if d > 0 => format!("({} % {}) as usize", typed(self.u64e(d - 1), "u64"), self.rng.range(2, 9)),
                _ => self.rng.range(0, 7).to_string(),
            },
            Ty::Bool => self.boole(d),
            Ty::T | Ty::U | Ty::Adt(_) => self.owned(t, d),
            Ty::Ref(x) => match self.place(x, false) {
                Some((p, root)) => {
                    let by_ref = matches!(&self.locals[root].ty, Ty::Ref(_));
                    self.frozen.push(root);
                    match p.strip_prefix('*') {
                        Some(p) if by_ref => p.to_string(),
                        Some(p) => format!("&*{p}"),
                        None => format!("&{p}"),
                    }
                }
                None => format!("&{}", self.owned(x, d)),
            },
            Ty::Mut(x) => match self.place(x, true) {
                Some((p, root)) => {
                    self.locked.push(root);
                    match p.strip_prefix('*') {
                        Some(p) => p.to_string(),
                        None => format!("&mut {p}"),
                    }
                }
                None => {
                    let e = self.owned(x, d);
                    // A local that was not declared `mut` has to be moved out first.
                    if self.locals.iter().any(|l| l.name == e) { format!("&mut {{ {e} }}") } else { format!("&mut {e}") }
                }
            },
            Ty::Unit | Ty::Arr(..) | Ty::Ptr(..) => unreachable!(),
        }
    }

    fn owned(&mut self, t: &Ty, d: usize) -> String {
        for _ in 0..4 {
            match self.rng.below(10) {
                0..=2 => {
                    let i = (0..self.locals.len()).rev().find(|i| {
                        let l = &self.locals[*i];
                        l.ty == *t && l.depth == self.depth && !l.moved && !l.anchor && !self.frozen.contains(i) && !self.locked.contains(i)
                    });
                    if let Some(i) = i {
                        self.locals[i].moved = true;
                        return self.locals[i].name.clone();
                    }
                }
                3..=4 => {
                    if let Some((p, _)) = self.place(t, false) {
                        return self.copy_of(&p, t);
                    }
                }
                5 => {
                    let l = self.locals.iter().find_map(|l| match &l.ty {
                        Ty::Ptr(x, n) if **x == *t => Some((l.name.clone(), *n)),
                        _ => None,
                    });
                    if let Some((p, n)) = l {
                        return match self.rng.below(n) {
                            0 => format!("unsafe {{ {p}.read() }}"),
                            i => format!("unsafe {{ {p}.add({i}).read() }}"),
                        };
                    }
                }
                6..=8 if d > 0 => {
                    if let Some(s) = self.call_for(t, d) {
                        return s;
                    }
                }
                9 if d > 0 => {
                    if let Ty::Adt(a) = t {
                        if self.adts[*a].kind != Kind::Buf {
                            return self.literal(*a, d);
                        }
                    }
                }
                _ => {}
            }
        }
        match t {
            Ty::Adt(a) => {
                let f = self.adts[*a].make;
                self.call(f, 0)
            }
            _ => {
                let (p, _) = self.place(t, false).expect("no value of parameter type");
                self.copy_of(&p, t)
            }
        }
    }

    /// Struct or variant literal.
    fn literal(&mut self, a: usize, d: usize) -> String {
        let v = self.rng.below(self.adts[a].variants.len());
        let (arity, is_enum) = (self.adts[a].arity, self.adts[a].kind == Kind::Enum);
        let var = &self.adts[a].variants[v];
        let (shape, vname) = (var.shape, var.name.clone());
        let fs: Vec<(String, Ty)> = var.fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect();
        let vals: Vec<String> = fs.iter().map(|(_, t)| match t {
            Ty::Arr(x, n) => format!("[{}]", (0..*n).map(|_| self.val(x, 0)).collect::<Vec<_>>().join(", ")),
            t => self.val(t, d - 1),
        }).collect();
        // Parameters that the fields do not fix have to be given.
        let name = format!("{}{}", self.adts[a].name, if is_enum { P[arity] } else { I[arity] });
        let path = if is_enum { format!("{name}::{vname}") } else { name };
        match shape {
            Shape::Unit => path,
            Shape::Tuple => format!("{path}({})", vals.join(", ")),
            Shape::Named => {
                let f: Vec<String> = fs.iter().zip(vals).map(|((n, _), v)| if *n == v { v } else { format!("{n}: {v}") }).collect();
                format!("{path} {{ {} }}", f.join(", "))
            }
        }
    }

    fn u64e(&mut self, d: usize) -> String {
        loop {
            match self.rng.below(if d == 0 { 8 } else { 20 }) {
                0 => return if self.rng.pct(50) { self.small().to_string() } else { format!("{:#x}", self.rng.below(1 << 32)) },
                1..=5 => if let Some(p) = self.place(&Ty::U64, false) { return p.0; },
                6 => {
                    let t = self.rng.pick(&[0, 1, 2]);
                    let t = [Ty::U32, Ty::Usize, Ty::Bool][t].clone();
                    if let Some(p) = self.place(&t, false) { return format!("({} as u64)", p.0); }
                }
                7 if d == 0 => return self.small().to_string(),
                7..=8 => return format!("({})", self.binary(d - 1)),
                9..=10 => {
                    let (a, b) = (self.u64e(d - 1), self.u64e(d - 1));
                    return format!("mix({a}, {b})");
                }
                11..=12 => {
                    let a = typed(self.u64e(d - 1), "u64");
                    let a = if a.starts_with('*') { format!("({a})") } else { a };
                    let m = self.rng.pick(&["wrapping_add", "wrapping_mul", "wrapping_sub"]);
                    return format!("{a}.{m}({})", self.u64e(d - 1));
                }
                _ => if let Some(s) = self.call_for(&Ty::U64, d) { return s; },
            }
        }
    }
    /// A binary operation without parentheses.
    fn binary(&mut self, d: usize) -> String {
        let a = typed(self.u64e(d), "u64");
        match self.rng.below(6) {
            0 => format!("{a} >> {}", self.rng.range(1, 40)),
            1 => format!("{a} % {}", self.rng.range(2, 1000)),
            2 => format!("{a} & {:#x}", self.rng.range(1, 0xffff)),
            3 => format!("{a} | {}", self.u64e(d)),
            _ => format!("{a} ^ {}", self.u64e(d)),
        }
    }
    fn boole(&mut self, d: usize) -> String {
        match self.rng.below(8) {
            0..=1 => if let Some(p) = self.place(&Ty::Bool, false) { return if self.rng.pct(30) { format!("!{}", p.0) } else { p.0 }; },
            2 if d > 0 => if let Some(s) = self.call_for(&Ty::Bool, d) { return s; },
            3 if d > 0 => {
                let a = self.boole(d - 1);
                // The right operand may not be evaluated, so it must not move anything.
                let b = self.nested(1, |m| m.boole(d - 1));
                return format!("({a} {} {b})", self.rng.pick(&["&&", "||"]));
            }
            _ => {}
        }
        let a = typed(self.u64e(d.saturating_sub(1)), "u64");
        // Code under a constant condition might never be instantiated.
        let a = if constant(&a) { format!("hide({a})") } else { a };
        match self.rng.below(3) {
            0 => format!("{} % {} == {}", a, self.rng.range(2, 6), self.rng.range(0, 1)),
            _ => format!("{a} {} {}", self.rng.pick(&["<", ">", "!=", "<=", ">="]), self.u64e(0)),
        }
    }

    /// Calls some fn with the given result type, preferably one that nothing calls yet.
    fn call_for(&mut self, ret: &Ty, d: usize) -> Option<String> {
        let ok = |m: &Module, i: usize| {
            let f = &m.fns[i];
            f.ret == *ret && f.arity <= m.arity && i != m.dup && m.cost + f.cost * m.mult <= MAX_COST
        };
        let all: Vec<usize> = (0..self.fns.len()).filter(|&i| ok(self, i)).collect();
        let new: Vec<usize> = all.iter().copied().filter(|&i| !self.fns[i].called).collect();
        let from = if !new.is_empty() && self.rng.pct(75) { new } else { all };
        if from.is_empty() {
            return None;
        }
        let f = self.rng.pick(&from);
        Some(self.call(f, d - 1))
    }

    fn call(&mut self, i: usize, d: usize) -> String {
        self.cost += self.fns[i].cost * self.mult;
        self.fns[i].called = true;
        let (fr, lk) = (self.frozen.len(), self.locked.len());
        let (adt, rk) = (self.fns[i].adt, self.fns[i].recv);
        let params: Vec<Ty> = self.fns[i].params.iter().map(|p| p.1.clone()).collect();
        let recv = match (adt, rk) {
            (Some(a), Recv::Ref | Recv::Mut) => {
                let p = self.place(&Ty::Adt(a), rk == Recv::Mut);
                Some(match p {
                    Some((p, root)) => {
                        if rk == Recv::Mut { self.locked.push(root) } else { self.frozen.push(root) }
                        p.trim_start_matches('*').to_string()
                    }
                    None => {
                        let f = self.adts[a].make;
                        self.call(f, 0)
                    }
                })
            }
            (Some(a), Recv::Val) => {
                let s = self.owned(&Ty::Adt(a), d);
                Some(if s.starts_with("unsafe") { format!("({s})") } else { s })
            }
            _ => None,
        };
        let args: Vec<String> = params.iter().map(|t| self.val(t, d)).collect();
        self.frozen.truncate(fr);
        self.locked.truncate(lk);
        let inferred = self.rng.pct(75);
        self.call_text(i, recv, &args.join(", "), inferred)
    }
    /// Spells a call; type arguments are given if they could not be inferred.
    fn call_text(&self, i: usize, recv: Option<String>, args: &str, inferred: bool) -> String {
        let f = &self.fns[i];
        let fixed = |p: Ty| f.params.iter().any(|(_, t)| self.mentions(t, &p));
        let own_u = f.adt.is_some_and(|a| self.adts[a].arity < f.arity);
        match (f.adt, recv) {
            (Some(_), Some(r)) => {
                let g = if !own_u { "" } else if inferred && fixed(Ty::U) { IU } else { PU };
                format!("{r}.{}{g}({args})", f.name)
            }
            (Some(a), None) => format!("{}{}::{}({args})", self.adts[a].name, P[f.arity], f.name),
            _ => {
                let inferred = inferred && fixed(Ty::T) && (f.arity == 1 || fixed(Ty::U));
                format!("{}{}({args})", f.name, if inferred { I[f.arity] } else { P[f.arity] })
            }
        }
    }
    fn mentions(&self, t: &Ty, p: &Ty) -> bool {
        match t {
            Ty::Adt(a) => *p == Ty::T || self.adts[*a].arity == 2,
            Ty::Arr(t, _) | Ty::Ref(t) | Ty::Mut(t) | Ty::Ptr(t, _) => self.mentions(t, p),
            t => t == p,
        }
    }

    // ---- statements

    fn stmt(&mut self, budget: usize) {
        self.cost += self.mult;
        let d = 1 + self.rng.below(2);
        match self.rng.below(100) {
            0..=19 => {
                let e = if self.rng.pct(40) { self.binary(d) } else { self.u64e(d) };
                let m = self.rng.pct(50);
                self.let_(Ty::U64, e, m);
            }
            20..=25 => {
                let t = if self.rng.pct(50) { Ty::Bool } else { Ty::U32 };
                let e = self.val(&t, d);
                self.let_(t, e, false);
            }
            26..=43 => {
                let t = self.param_type(true);
                let e = self.owned(&t, d);
                let m = self.rng.pct(50);
                self.let_(t, e, m);
            }
            44..=47 => {
                let t = self.param_type(true);
                if let Some((p, root)) = self.place(&t, false) {
                    if !p.starts_with('*') {
                        self.frozen.push(root);
                        self.held = self.frozen.len();
                        self.let_(rf(&t), format!("&{p}"), false);
                    }
                }
            }
            48..=57 => {
                // Assignment. The value comes first, since it may move or borrow.
                let t = match self.rng.below(5) { 0 | 1 => Ty::U64, 2 => Ty::Bool, _ => self.param_type(true) };
                if self.places(&t, true).is_empty() {
                    return self.stmt(budget);
                }
                let e = self.val(&t, d);
                if let Some((p, _)) = self.place(&t, true) {
                    match t {
                        Ty::U64 if self.rng.pct(50) => self.line(&format!("{p} ^= {e};")),
                        _ => self.line(&format!("{p} = {e};")),
                    }
                } else {
                    self.line(&format!("let _ = {e};"));
                }
            }
            58..=67 => {
                if let Some(e) = self.call_for(&Ty::Unit, d + 1) {
                    self.line(&format!("{e};"));
                }
            }
            68..=77 if budget >= 3 => {
                let c = self.boole(1);
                self.line(&format!("if {c} {{"));
                let two = budget >= 5 && self.rng.pct(40);
                let b = if two { (budget - 3) / 2 } else { budget - 2 };
                self.block(b, 1, true);
                if two {
                    self.line("} else {");
                    self.block(b, 1, false);
                }
                self.line("}");
            }
            78..=82 if budget >= 3 && self.mult == 1 => {
                let n = self.rng.range(2, 4);
                let i = self.local_name();
                self.line(&format!("for {i} in 0..{n}usize {{"));
                self.nested(n as u64, |m| {
                    m.declare(i, Ty::Usize, false);
                    m.depth -= 1; // `block` goes one deeper
                    m.block(budget - 2, 1, false);
                    m.depth += 1;
                });
                self.line("}");
            }
            83..=93 if budget >= 4 => self.matching(budget),
            94..=99 if budget >= 5 => {
                let t = self.param_type(false);
                let n = self.rng.range(1, 3) as usize;
                let vals: Vec<String> = (0..n).map(|_| self.owned(&t, 1)).collect();
                let p = self.local_name();
                let ty = self.ty(&t);
                self.line(&format!("let {p} = grab({n} * core::mem::size_of::<{ty}>()) as *mut {ty};\nunsafe {{"));
                for (i, v) in vals.iter().enumerate() {
                    self.line(&if i == 0 { format!("    {p}.write({v});") } else { format!("    {p}.add({i}).write({v});") });
                }
                self.line("}");
                self.declare(p, Ty::Ptr(Box::new(t), n), false);
            }
            _ => return self.stmt(budget),
        }
    }
    fn let_(&mut self, t: Ty, e: String, mutable: bool) {
        let n = self.local_name();
        let e = match t { Ty::U64 => typed(e, "u64"), Ty::U32 => typed(e, "u32"), _ => e };
        self.line(&format!("let {}{n} = {e};", if mutable { "mut " } else { "" }));
        self.declare(n, t, mutable);
    }
    /// `T`, `U` or a type built from them.
    fn param_type(&mut self, adts: bool) -> Ty {
        let v: Vec<usize> = (0..self.adts.len()).filter(|&a| self.adts[a].arity <= self.arity).collect();
        if adts && !v.is_empty() && self.rng.pct(50) {
            return Ty::Adt(self.rng.pick(&v));
        }
        if self.arity == 2 && self.rng.pct(50) { Ty::U } else { Ty::T }
    }

    fn block(&mut self, budget: usize, mult: u64, may_return: bool) {
        self.nested(mult, |m| {
            let from = m.out.len();
            m.stmts(budget.max(1));
            if may_return && m.mult == 1 && m.rng.pct(30) {
                let e = m.result();
                m.line(&if e.is_empty() { "return;".to_string() } else { format!("return {e};") });
            } else if m.out.len() == from {
                m.line("grab(1);");
            }
        });
    }
    fn stmts(&mut self, budget: usize) {
        let from = self.out.len();
        for _ in 0..budget * 3 {
            let n = self.out[from..].matches('\n').count();
            if n >= budget {
                break;
            }
            self.stmt(budget - n);
            self.frozen.truncate(self.held);
            self.locked.truncate(0);
        }
    }

    /// `match` or `if let` on a borrowed enum.
    fn matching(&mut self, budget: usize) {
        let enums: Vec<usize> = (0..self.adts.len()).filter(|&a| self.adts[a].kind == Kind::Enum && self.adts[a].arity <= self.arity).collect();
        let mutable = self.rng.pct(25);
        let mut at = None;
        for a in enums {
            if let Some(p) = self.place(&Ty::Adt(a), mutable) {
                at = Some((a, p));
            }
        }
        let Some((a, (p, root))) = at else { return self.stmt(budget) };
        self.frozen.push(root);
        // A mutable borrow makes the local itself unusable, in every nested statement: hide it as if moved.
        let was = std::mem::replace(&mut self.locals[root].moved, mutable);
        let held = std::mem::replace(&mut self.held, self.frozen.len());
        let head = match (p.strip_prefix('*'), mutable) {
            (Some(p), true) => format!("&mut *{p}"),
            (Some(p), false) => format!("&*{p}"),
            (None, true) => format!("&mut {p}"),
            (None, false) => format!("&{p}"),
        };
        let nv = self.adts[a].variants.len();
        if !mutable && self.rng.pct(45) {
            // As a value.
            let n = self.local_name();
            self.line(&format!("let {n} = match {head} {{"));
            let shown = if nv > 6 { 4 } else { nv };
            for v in 0..shown {
                self.nested(1, |m| {
                    let pat = m.pattern(a, v, false);
                    let e = typed(m.u64e(1), "u64");
                    m.line(&format!("{pat} => {e},"));
                });
            }
            if shown < nv {
                let c = self.small();
                self.line(&format!("    _ => {c},"));
            }
            self.line("};");
            self.locals[root].moved = was;
            self.held = held;
            return self.declare(n, Ty::U64, false);
        }
        if self.rng.pct(50) {
            let v = self.rng.below(nv);
            self.nested(1, |m| {
                m.depth -= 1;
                let pat = m.pattern(a, v, mutable);
                m.line(&format!("if let {pat} = {head} {{"));
                m.block(budget - 2, 1, true);
                m.line("}");
                m.depth += 1;
            });
        } else {
            self.line(&format!("match {head} {{"));
            let shown = nv.min(((budget - 2) / 3).max(1));
            for v in 0..shown {
                self.nested(1, |m| {
                    let pat = m.pattern(a, v, mutable);
                    m.line(&format!("{pat} => {{"));
                    m.block((budget - 2) / shown - 1, 1, true);
                    m.line("}");
                });
            }
            if shown < nv {
                self.line("    _ => {}");
            }
            self.line("}");
        }
        self.locals[root].moved = was;
        self.held = held;
    }
    /// Pattern for a variant of a borrowed enum; declares its bindings.
    fn pattern(&mut self, a: usize, v: usize, mutable: bool) -> String {
        let var = &self.adts[a].variants[v];
        let path = format!("{}{}::{}", self.adts[a].name, I[self.adts[a].arity], var.name);
        let (shape, fs): (Shape, Vec<(String, Ty)>) = (var.shape, var.fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect());
        let mut b = vec![];
        for (n, t) in fs {
            if self.rng.pct(20) {
                b.push(if shape == Shape::Named { format!("{n}: _") } else { "_".into() });
                continue;
            }
            let l = self.local_name();
            b.push(if shape == Shape::Named { format!("{n}: {l}") } else { l.clone() });
            self.declare(l, if mutable { mt(&t) } else { rf(&t) }, false);
        }
        match shape {
            Shape::Unit => path,
            Shape::Tuple => format!("{path}({})", b.join(", ")),
            Shape::Named => format!("{path} {{ {} }}", b.join(", ")),
        }
    }

    /// The value returned from the current fn.
    fn result(&mut self) -> String {
        let t = self.ret.clone();
        match t {
            Ty::Unit => String::new(),
            t => self.val(&t, 2),
        }
    }

    // ---- items

    /// Starts a fn: clears the state and declares its parameters.
    fn begin(&mut self, arity: usize, adt: Option<usize>, recv: Recv, params: &[(String, Ty)], ret: &Ty) {
        self.arity = arity;
        self.ret = ret.clone();
        self.locals.clear();
        self.names.clear();
        self.frozen.clear();
        self.locked.clear();
        (self.held, self.depth, self.mult, self.cost) = (0, 0, 1, 2);
        self.out.clear();
        if let Some(a) = adt {
            let t = Ty::Adt(a);
            match recv {
                Recv::None => {}
                Recv::Ref => self.declare("self".into(), rf(&t), false),
                Recv::Mut => self.declare("self".into(), mt(&t), false),
                Recv::Val => self.declare("self".into(), t, false),
            }
        }
        let (mut t, mut u) = (false, false);
        for (n, ty) in params {
            self.names.insert(n.clone());
            self.declare(n.clone(), ty.clone(), false);
            // The first parameter that can supply values of T (or U) must stay.
            for (p, seen) in [(Ty::T, &mut t), (Ty::U, &mut u)] {
                if !*seen && (*ty == p || *ty == rf(&p)) {
                    *seen = true;
                    self.locals.last_mut().unwrap().anchor = true;
                }
            }
        }
    }
    /// Ends the fn whose body is in `out`.
    fn finish(&mut self, name: String, arity: usize, adt: Option<usize>, recv: Recv, params: Vec<(String, Ty)>, ret: Ty) -> usize {
        let ind = if adt.is_some() { "    " } else { "" };
        let mut ps: Vec<String> = match recv {
            Recv::None => vec![],
            Recv::Ref => vec!["&self".into()],
            Recv::Mut => vec!["&mut self".into()],
            Recv::Val => vec!["self".into()],
        };
        ps.extend(params.iter().map(|(n, t)| format!("{n}: {}", self.ty(t))));
        let g = match adt {
            None => D[arity],
            Some(a) if self.adts[a].arity < arity => DU,
            _ => "",
        };
        let mut s = self.doc(ind);
        s += &format!("{ind}pub fn {name}{g}({})", ps.join(", "));
        if ret != Ty::Unit {
            s += &format!(" -> {}", self.ty(&ret));
        }
        s += " {\n";
        for l in self.out.lines() {
            s += &format!("{ind}{l}\n");
        }
        s += &format!("{ind}}}\n");
        self.lines += code_lines(&s);
        self.fns.push(Func { name, arity, adt, recv, params, ret, cost: self.cost, called: false, text: s });
        self.fns.len() - 1
    }
    /// A fn whose body is given.
    fn fixed(&mut self, name: &str, arity: usize, adt: Option<usize>, recv: Recv, params: &[(&str, Ty)], ret: Ty, cost: u64, body: &str) -> usize {
        let p: Vec<(String, Ty)> = params.iter().map(|(n, t)| (n.to_string(), t.clone())).collect();
        self.out = body.lines().map(|l| format!("    {l}\n")).collect();
        self.cost = cost;
        self.finish(name.to_string(), arity, adt, recv, p, ret)
    }

    fn adt(&mut self, arity: usize, kind: Kind) {
        let id = self.adts.len();
        let name = self.fresh(names::type_name);
        let nv = if kind == Kind::Enum { self.rng.quantile(&[(0.0, 2.0), (0.4, 3.0), (0.75, 4.5), (1.0, 10.0)]) as usize } else { 1 };
        let mut variants = vec![];
        let mut vnames = HashSet::new();
        let mut weight = 0;
        // Variants that must mention T and U.
        let (vt, vu) = (self.rng.below(nv), self.rng.below(nv));
        for v in 0..nv {
            let shape = match kind {
                Kind::Enum => match self.rng.below(100) { 0..=39 if v != vt && !(arity == 2 && v == vu) => Shape::Unit, 0..=79 => Shape::Tuple, _ => Shape::Named },
                _ => Shape::Named,
            };
            let mut tys = vec![];
            if v == vt { tys.push(Ty::T); }
            if arity == 2 && v == vu { tys.push(Ty::U); }
            let extra = match (shape, kind) { (Shape::Unit, _) => 0, (_, Kind::Enum) => self.rng.below(3), _ => 1 + self.rng.zipf(6) };
            for _ in 0..extra.max((shape != Shape::Unit && tys.is_empty()) as usize) {
                tys.push(match self.rng.below(100) {
                    0..=29 => Ty::U64,
                    30..=41 => Ty::U32,
                    42..=49 => Ty::Bool,
                    50..=55 => Ty::Usize,
                    56..=71 => Ty::T,
                    72..=79 if arity == 2 => Ty::U,
                    72..=87 if kind != Kind::Enum => Ty::Arr(Box::new(if arity == 2 && self.rng.pct(40) { Ty::U } else { Ty::T }), self.rng.range(2, 3) as usize),
                    _ => {
                        let v: Vec<usize> = (0..id).filter(|&a| self.adts[a].arity <= arity && self.adts[a].weight + weight < 10).collect();
                        if v.is_empty() { Ty::U64 } else { Ty::Adt(self.rng.pick(&v)) }
                    }
                });
            }
            for i in (1..tys.len()).rev() {
                let j = self.rng.below(i + 1);
                tys.swap(i, j);
            }
            weight += tys.iter().map(|t| match t { Ty::T | Ty::U => 1, Ty::Arr(_, n) => *n, Ty::Adt(a) => self.adts[*a].weight, _ => 0 }).sum::<usize>();
            let mut seen = HashSet::new();
            let fields = tys.into_iter().map(|ty| {
                let name = loop {
                    let n = self.rng.pick(names::NOUNS).to_string();
                    if seen.insert(n.clone()) { break n; }
                };
                Field { name, ty }
            }).collect();
            let name = loop {
                let n = names::camel(self.rng.pick(names::NOUNS));
                if vnames.insert(n.clone()) { break n; }
            };
            variants.push(Variant { name, shape, fields });
        }
        self.adts.push(Adt { name, arity, kind, variants, weight, make: self.fns.len(), key: self.fns.len() + 1 });
        self.accessors(id);
    }

    /// `make`, `key` and `pick`: what the driver needs to build and hash values of the type.
    fn accessors(&mut self, a: usize) {
        let arity = self.adts[a].arity;
        let mut ps = vec![("n", Ty::U64), ("a", Ty::T)];
        if arity == 2 { ps.push(("b", Ty::U)); }
        let is_enum = self.adts[a].kind == Kind::Enum;
        let vs: Vec<(String, Shape, Vec<(String, Ty)>)> = self.adts[a].variants.iter()
            .map(|v| (v.name.clone(), v.shape, v.fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect())).collect();
        let nv = vs.len();
        self.cost = 4;
        // make
        let mut s = if is_enum { format!("match n % {nv} {{\n") } else { String::new() };
        let mut cost = 5;
        for (i, (vn, shape, fs)) in vs.iter().enumerate() {
            let vals: Vec<String> = fs.iter().map(|(_, t)| self.made(t, &mut cost)).collect();
            let ini = match shape {
                Shape::Unit => String::new(),
                Shape::Tuple => format!("({})", vals.join(", ")),
                Shape::Named if is_enum => format!(" {{ {} }}", fs.iter().zip(&vals).map(|(f, v)| format!("{}: {v}", f.0)).collect::<Vec<_>>().join(", ")),
                Shape::Named => format!(" {{\n{}}}", fs.iter().zip(&vals).map(|(f, v)| format!("    {}: {v},\n", f.0)).collect::<String>()),
            };
            s += &if !is_enum { format!("Self{ini}") } else if i + 1 < nv { format!("    {i} => Self::{vn}{ini},\n") } else { format!("    _ => Self::{vn}{ini},\n}}") };
        }
        self.fixed("make", arity, Some(a), Recv::None, &ps, Ty::Adt(a), cost, &s);
        // key
        let mut cost = 5;
        let mut s = if is_enum { "match self {\n".to_string() } else { String::new() };
        for (i, (vn, shape, fs)) in vs.iter().enumerate() {
            let mut e = format!("{}", 1 + i * 7);
            let mut binds = vec![];
            for (j, (n, t)) in fs.iter().enumerate() {
                let place = if is_enum { format!("v{j}") } else { format!("self.{n}") };
                let star = if is_enum { "*" } else { "" };
                let h = match t {
                    Ty::U64 => format!("{star}{place}"),
                    Ty::U32 | Ty::Bool | Ty::Usize => format!("{star}{place} as u64"),
                    Ty::Adt(b) => {
                        let k = self.adts[*b].key;
                        cost += self.fns[k].cost;
                        self.fns[k].called = true;
                        format!("{place}.key()")
                    }
                    _ => { binds.push("_".to_string()); continue; }
                };
                binds.push(format!("v{j}"));
                e = format!("mix({e}, {h})");
            }
            s += &if !is_enum { e } else { format!("    Self::{vn}{} => {e},\n", binding(*shape, fs, &binds)) };
        }
        if is_enum { s += "}"; }
        self.fixed("key", arity, Some(a), Recv::Ref, &[], Ty::U64, cost, &s);
        // pick
        for (p, name) in [(Ty::T, "pick"), (Ty::U, "pick_other")].into_iter().take(arity) {
            let mut cost = 5;
            let from = |m: &mut Module, place: String, t: &Ty, cost: &mut u64| -> Option<String> {
                match t {
                    t if *t == p => Some(m.copy_of(&place, t)),
                    Ty::Arr(t, n) if **t == p => {
                        let e = m.copy_of(&format!("{place}[(n % {n}) as usize]"), t);
                        Some(e)
                    }
                    Ty::Adt(b) if p == Ty::T || m.adts[*b].arity == 2 => {
                        let k = m.adts[*b].key + if p == Ty::T { 1 } else { 2 };
                        *cost += m.fns[k].cost;
                        m.fns[k].called = true;
                        Some(format!("{}.{name}(n >> 1, d)", place.trim_start_matches('*')))
                    }
                    _ => None,
                }
            };
            let mut s = String::new();
            if is_enum {
                s += "match self {\n";
                let mut all = true;
                for (vn, shape, fs) in &vs {
                    let mut binds = vec!["_".to_string(); fs.len()];
                    let mut e = None;
                    for (j, (_, t)) in fs.iter().enumerate() {
                        if e.is_none() {
                            e = from(self, format!("*v{j}"), t, &mut cost);
                            if e.is_some() { binds[j] = format!("v{j}"); }
                        }
                    }
                    match e {
                        Some(e) => s += &format!("    Self::{vn}{} => {e},\n", binding(*shape, fs, &binds)),
                        None => all = false,
                    }
                }
                s += if all { "}" } else { "    _ => d,\n}" };
            } else {
                let mut i = 0;
                for (n, t) in &vs[0].2 {
                    if let Some(e) = from(self, format!("self.{n}"), t, &mut cost) {
                        s += &format!("if n % 5 == {i} {{\n    return {e};\n}}\n");
                        i += 1;
                        if i == 4 { break; }
                    }
                }
                s += "d";
            }
            self.fixed(name, arity, Some(a), Recv::Ref, &[("n", Ty::U64), ("d", p.clone())], p.clone(), cost, &s);
        }
    }
    /// Field value in `make`, from `n: u64, a: T, b: U`.
    fn made(&mut self, t: &Ty, cost: &mut u64) -> String {
        let c = self.small();
        match t {
            Ty::U64 => format!("n ^ {c}"),
            Ty::U32 => format!("(n % {}) as u32", c + 1),
            Ty::Usize => format!("(n % {}) as usize", c + 1),
            Ty::Bool => format!("n % {} == 0", c % 5 + 2),
            Ty::T => self.copy_of("a", t),
            Ty::U => self.copy_of("b", t),
            Ty::Arr(t, n) => format!("[{}]", (0..*n).map(|_| self.made(t, cost)).collect::<Vec<_>>().join(", ")),
            Ty::Adt(x) => {
                let f = self.adts[*x].make;
                *cost += self.fns[f].cost;
                self.fns[f].called = true;
                let ar = self.adts[*x].arity;
                let a = self.made(&Ty::T, cost);
                let b = if ar == 2 { format!(", {}", self.made(&Ty::U, cost)) } else { String::new() };
                format!("{}{}::make(n >> {}, {a}{b})", self.adts[*x].name, P[ar], c % 3 + 1)
            }
            _ => unreachable!(),
        }
    }

    /// A growable array on raw memory, the typical generic container.
    fn buf(&mut self) {
        let id = self.adts.len();
        let name = format!("{}Buf", self.fresh(names::type_name));
        let me = Ty::Adt(id);
        let b = Some(id);
        let f0 = self.fns.len();
        self.adts.push(Adt { name: name.clone(), arity: 1, kind: Kind::Buf, variants: vec![], weight: 8, make: f0 + 5, key: f0 + 6 });
        self.fixed("with_capacity", 1, b, Recv::None, &[("cap", Ty::Usize)], me.clone(), 4,
            &format!("Self {{ ptr: grab(cap * core::mem::size_of::<{T}>()) as *mut {T}, len: 0, cap }}"));
        self.fixed("reserve_one", 1, b, Recv::Mut, &[], Ty::Unit, 12, &format!(
            "if self.len < self.cap {{\n    return;\n}}\nlet cap = self.cap * 2 + 1;\nlet ptr = grab(cap * core::mem::size_of::<{T}>()) as *mut {T};\n\
             for i in 0..self.len {{\n    unsafe {{\n        ptr.add(i).write(self.ptr.add(i).read());\n    }}\n}}\nself.ptr = ptr;\nself.cap = cap;"));
        self.fixed("push", 1, b, Recv::Mut, &[("value", Ty::T)], Ty::Unit, 16,
            "self.reserve_one();\nunsafe {\n    self.ptr.add(self.len).write(value);\n}\nself.len += 1;");
        self.fixed("swap_items", 1, b, Recv::Mut, &[("i", Ty::Usize), ("j", Ty::Usize)], Ty::Bool, 6,
            "if i >= self.len || j >= self.len {\n    return false;\n}\nunsafe {\n    let t = self.ptr.add(i).read();\n    \
             self.ptr.add(i).write(self.ptr.add(j).read());\n    self.ptr.add(j).write(t);\n}\ntrue");
        self.fixed("pop_or", 1, b, Recv::Mut, &[("d", Ty::T)], Ty::T, 5,
            "if self.len == 0 {\n    return d;\n}\nself.len -= 1;\nunsafe { self.ptr.add(self.len).read() }");
        let dup = self.fns[self.dup].name.clone();
        self.fixed("make", 1, b, Recv::None, &[("n", Ty::U64), ("a", Ty::T)], me, 60, &format!(
            "let mut r = Self::with_capacity(1);\nfor _ in 0..n % 3 {{\n    r.push({dup}{}(&a));\n}}\nr", I[1]));
        self.fixed("key", 1, b, Recv::Ref, &[], Ty::U64, 2, "self.len as u64");
        self.fixed("pick", 1, b, Recv::Ref, &[("n", Ty::U64), ("d", Ty::T)], Ty::T, 5,
            "let i = (n % 4) as usize;\nif i < self.len {\n    unsafe { self.ptr.add(i).read() }\n} else {\n    d\n}");
        for i in [0, 1, 2] { self.fns[f0 + i].called = true; }
        self.fns[self.dup].called = true;
        self.lines += 5;
    }

    fn function(&mut self) {
        let method = self.rng.pct(65);
        let adt = if method { Some(self.rng.below(self.adts.len())) } else { None };
        let mut arity = adt.map_or(1, |a| self.adts[a].arity);
        if arity == 1 && self.rng.pct(if method { 15 } else { 35 }) {
            arity = 2;
        }
        let recv = match (adt, self.rng.below(10)) { (None, _) => Recv::None, (_, 0..=5) => Recv::Ref, (_, 6..=8) => Recv::Mut, _ => Recv::Val };
        self.arity = arity;
        // One source each of T and U, then others.
        let mut tys = vec![if self.rng.pct(65) { Ty::T } else { rf(&Ty::T) }];
        if arity == 2 { tys.push(if self.rng.pct(65) { Ty::U } else { rf(&Ty::U) }); }
        for _ in 0..self.rng.zipf(4) {
            tys.push(match self.rng.below(100) {
                0..=39 => Ty::U64,
                40..=49 => Ty::U32,
                50..=59 => Ty::Bool,
                60..=69 => self.param_type(false),
                70..=84 => rf(&self.param_type(true)),
                85..=92 => mt(&self.param_type(true)),
                _ => self.param_type(true),
            });
        }
        let k = self.rng.below(tys.len());
        tys.rotate_left(k);
        let ret = match self.rng.below(100) {
            0..=39 => Ty::U64,
            40..=47 => Ty::Bool,
            48..=64 if recv == Recv::Mut || tys.iter().any(|t| matches!(t, Ty::Mut(_))) => Ty::Unit,
            48..=74 => self.param_type(false),
            _ => self.param_type(true),
        };
        self.names.clear();
        let params: Vec<(String, Ty)> = tys.into_iter().map(|t| (self.local_name(), t)).collect();
        self.begin(arity, adt, recv, &params, &ret);
        let lines = self.rng.quantile(&[(0.0, 3.0), (0.25, 3.0), (0.5, 6.0), (0.75, 11.0), (0.9, 24.0), (0.95, 38.0), (0.99, 88.0), (1.0, 150.0)]);
        // Three lines are the signature, the result and the brace.
        self.stmts((lines.round() as usize).saturating_sub(3).max((ret == Ty::Unit) as usize));
        // Often the kept parameter itself is returned, which is the one place where it can move.
        let own = self.locals.iter().find(|l| l.anchor && l.ty == ret).map(|l| l.name.clone());
        let r = match own {
            Some(n) if self.rng.pct(40) => n,
            _ => self.result(),
        };
        if !r.is_empty() { self.line(&r); }
        if self.out.is_empty() { self.line("grab(1);"); }
        let name = self.fresh(names::fn_name);
        self.finish(name, arity, adt, recv, params, ret);
    }

    fn generate(&mut self, budget: usize) {
        self.fixed("copy_out", 1, None, Recv::None, &[("x", rf(&Ty::T))], Ty::T, 2, &format!("unsafe {{ (x as *const {T}).read() }}"));
        self.adt(1, Kind::Enum);
        self.adt(1, Kind::Struct);
        self.buf();
        self.adt(2, Kind::Struct);
        for _ in 0..(budget / 150).min(4) {
            let arity = if self.rng.pct(60) { 1 } else { 2 };
            let kind = if self.rng.pct(65) { Kind::Struct } else { Kind::Enum };
            self.adt(arity, kind);
        }
        // Type declarations and impl headers count as well.
        self.lines += self.adts.iter().map(|a| code_lines(&self.declaration(a)) + 2).sum::<usize>();
        while self.lines < budget {
            self.function();
        }
    }

    fn declaration(&self, a: &Adt) -> String {
        let g = D[a.arity];
        if a.kind == Kind::Buf {
            return format!("pub struct {}{g} {{\n    ptr: *mut {T},\n    len: usize,\n    cap: usize,\n}}\n", a.name);
        }
        let mut s = format!("pub {} {}{g} {{\n", if a.kind == Kind::Enum { "enum" } else { "struct" }, a.name);
        for v in &a.variants {
            let fs = |vis: &str| v.fields.iter().map(|f| format!("{vis}{}: {}", f.name, self.ty(&f.ty))).collect::<Vec<_>>();
            s += &match (a.kind, v.shape) {
                (Kind::Enum, Shape::Unit) => format!("    {},\n", v.name),
                (Kind::Enum, Shape::Tuple) => format!("    {}({}),\n", v.name, v.fields.iter().map(|f| self.ty(&f.ty)).collect::<Vec<_>>().join(", ")),
                (Kind::Enum, Shape::Named) => format!("    {} {{ {} }},\n", v.name, fs("").join(", ")),
                _ => fs("    pub ").iter().map(|f| format!("{f},\n")).collect(),
            };
        }
        s + "}\n"
    }

    /// All generic items, with markers.
    fn items(&mut self) -> String {
        let mut s = String::new();
        let mut free: Vec<usize> = (0..self.fns.len()).filter(|&f| self.fns[f].adt.is_none()).collect();
        free.reverse();
        for a in 0..self.adts.len() {
            s += &self.doc("");
            s += &self.declaration(&self.adts[a]);
            let ar = self.adts[a].arity;
            s += &format!("\nimpl{} {}{} {{\n", IMPL[ar], self.adts[a].name, D[ar]);
            let fs: Vec<&str> = self.fns.iter().filter(|f| f.adt == Some(a)).map(|f| f.text.as_str()).collect();
            s += &fs.join("\n");
            s += "}\n\n";
            if self.rng.pct(50) {
                if let Some(f) = free.pop() { s += &format!("{}\n", self.fns[f].text); }
            }
        }
        while let Some(f) = free.pop() { s += &format!("{}\n", self.fns[f].text); }
        s
    }

    /// Body of `drive_N`, with markers: calls every fn that no other calls, and hashes what comes back.
    fn driver(&mut self) -> String {
        let mut s = String::new();
        let value = |m: &mut Module, t: &Ty| -> String {
            let c = m.small();
            match t {
                Ty::U64 => format!("s ^ {c}"),
                Ty::U32 => format!("(s % {}) as u32", c + 1),
                Ty::Usize => format!("(s % {}) as usize", c % 6 + 1),
                Ty::Bool => format!("s % {} == 0", c % 3 + 2),
                Ty::T => format!("mk_{TAG_T}(s ^ {c})"),
                Ty::U => format!("mk_{TAG_U}(s ^ {c})"),
                Ty::Adt(a) => {
                    let ar = m.adts[*a].arity;
                    let u = if ar == 2 { format!(", mk_{TAG_U}(s >> 1)") } else { String::new() };
                    format!("{}{}::make(s ^ {c}, mk_{TAG_T}(s >> 2){u})", m.adts[*a].name, P[ar])
                }
                _ => unreachable!(),
            }
        };
        let digest = |m: &Module, e: &str, t: &Ty, s: &mut String| {
            let mut add = |h: String| *s += &format!("    acc = mix(acc, {h});\n");
            match t {
                Ty::U64 => add(e.to_string()),
                Ty::T => add(format!("dg_{TAG_T}(&{e})")),
                Ty::U => add(format!("dg_{TAG_U}(&{e})")),
                Ty::Adt(a) => {
                    add(format!("{e}.key()"));
                    add(format!("dg_{TAG_T}(&{e}.pick(s, mk_{TAG_T}(acc)))"));
                    if m.adts[*a].arity == 2 { add(format!("dg_{TAG_U}(&{e}.pick_other(s, mk_{TAG_U}(acc)))")); }
                }
                _ => add(format!("{e} as u64")),
            }
        };
        let mut n = 0;
        for i in 0..self.fns.len() {
            if self.fns[i].called { continue; }
            let (adt, rk, ret) = (self.fns[i].adt, self.fns[i].recv, self.fns[i].ret.clone());
            let mut after = vec![];
            let recv = match (adt, rk) {
                (Some(a), Recv::Ref | Recv::Mut | Recv::Val) => {
                    let v = value(self, &Ty::Adt(a));
                    n += 1;
                    s += &format!("    let {}v{n} = {v};\n", if rk == Recv::Mut { "mut " } else { "" });
                    if rk == Recv::Mut { after.push((format!("v{n}"), Ty::Adt(a))); }
                    Some(format!("v{n}"))
                }
                _ => None,
            };
            let params: Vec<Ty> = self.fns[i].params.iter().map(|p| p.1.clone()).collect();
            let mut args = vec![];
            for t in &params {
                args.push(match t {
                    Ty::Ref(t) => format!("&{}", value(self, t)),
                    Ty::Mut(t) => {
                        let v = value(self, t);
                        n += 1;
                        s += &format!("    let mut v{n} = {v};\n");
                        after.push((format!("v{n}"), (**t).clone()));
                        format!("&mut v{n}")
                    }
                    t => value(self, t),
                });
            }
            let inferred = self.rng.pct(75);
            let c = self.call_text(i, recv, &args.join(", "), inferred);
            if ret == Ty::Unit {
                s += &format!("    {c};\n");
            } else {
                n += 1;
                s += &format!("    let v{n} = {c};\n");
                after.insert(0, (format!("v{n}"), ret));
            }
            for (e, t) in after { digest(self, &e, &t, &mut s); }
        }
        s
    }
}

fn binding(shape: Shape, fs: &[(String, Ty)], b: &[String]) -> String {
    match shape {
        Shape::Unit => String::new(),
        Shape::Tuple => format!("({})", b.join(", ")),
        Shape::Named => format!(" {{ {} }}", fs.iter().zip(b).map(|(f, b)| format!("{}: {b}", f.0)).collect::<Vec<_>>().join(", ")),
    }
}

fn permutation(rng: &mut Rng) -> Vec<usize> {
    let mut v: Vec<usize> = (0..POOL.len()).collect();
    for i in (1..v.len()).rev() {
        v.swap(i, rng.below(i + 1));
    }
    v
}

pub fn program(cfg: &Cfg) -> String {
    let k = cfg.instances;
    assert!((1..=MAX_INSTANCES).contains(&k) && cfg.uses >= k);
    let mut mods = String::new();
    let mut names = HashSet::new();
    let mut calls = String::new();
    let (mut lines, mut bodies, mut i) = (0, 0, 0);
    while lines < cfg.lines {
        let mut m = Module::new(cfg.seed, i);
        i += 1;
        let size = m.rng.range(400, 900) as usize;
        // A short remainder is added to the last module.
        let rest = cfg.lines - lines;
        m.generate(if rest < size + 250 { rest } else { size });
        lines += m.lines;
        bodies += m.fns.len();
        let name = loop {
            let n = names::mod_name(&mut m.rng);
            if names.insert(n.clone()) { break n; }
            let n = format!("{n}{i}");
            if names.insert(n.clone()) { break n; }
        };
        let (ts, us) = (permutation(&mut m.rng), permutation(&mut m.rng));
        let set = |j: usize| (ts[j % k], us[j % k]);
        let (mut items, mut driver) = (m.items(), m.driver());
        if !cfg.paren_commas { (items, driver) = (shield(&items), shield(&driver)); }
        mods += &format!("\nmod {name} {{\nuse super::*;\n\n");
        if cfg.handwritten {
            for j in 0..k { render(&items, Mode::Hand(set(j), j == 0), &mut mods); }
        } else {
            render(&items, Mode::Generic, &mut mods);
        }
        for j in 0..cfg.uses {
            mods += &format!("fn drive_{j}(s: u64) -> u64 {{\n    let mut acc = s;\n");
            render(&driver, if cfg.handwritten { Mode::Hand(set(j), false) } else { Mode::Use(set(j)) }, &mut mods);
            mods += "    acc\n}\n\n";
        }
        mods += "pub fn run_all(seed: u64) {\n    let mut acc = seed;\n";
        for j in 0..cfg.uses { mods += &format!("    acc = mix(acc, drive_{j}(acc));\n"); }
        mods += "    print_hex(acc);\n}\n}\n";
        calls += &format!("    {name}::run_all(seed);\n");
    }
    format!(
        "// Generated by minigen: seed {}, {} code lines, profile generics, {}.\n// {bodies} generic fns, {k} instances of each, {} uses.\n{}{SUPPORT}{mods}\nfn main() {{\n    let seed = hide(1);\n{calls}}}\n",
        cfg.seed, cfg.lines, if cfg.handwritten { "written out by hand" } else { "generic" }, cfg.uses, crate::emit::SUPPORT,
    )
}
