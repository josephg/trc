//! Items that the typed generator does not make: iterators, containers, operators, macros and so on, as templates with random names, numbers and expressions.
//! Each makes a fn of numbers that uses it, so that others can call it.
use super::gen::G;
use super::*;

/// Of each kind per 1000 lines; the kinds in the order of `item`. From the rates of impls, macros, bounds and types in features.rs.
pub const RATES: [f64; 22] = [
    0.45, // an iterator: struct, impl Iterator, `impl Iterator` as a result
    0.20, // a container with a type and a constant as parameters: Index, IntoIterator, Extend, FromIterator
    0.90, // a trait with an associated type, a fn with `where I::Item: ..`
    0.55, // a scanner over text: `<'a>`, peek, next, loops, `Result`
    0.50, // macros that make items
    0.45, // small macros for expressions
    0.12, // Deref and DerefMut
    0.13, // Drop, Cell
    0.20, // FromStr, TryFrom, AsRef
    0.22, // PartialOrd, Ord, Hash by hand
    0.28, // const fn and what is computed with them
    0.55, // fns that take closures, `Box<dyn Fn>`, `impl Fn`
    0.012, // union
    0.10, // unsafe: raw pointers, repr(C)
    1.90, // floats, 128 bits, methods of integers, atomics (numbers.rs)
    5.00, // parts that `cfg` leaves out, and that it leaves in
    0.02, // associated types with parameters
    0.30, // `impl Trait` as argument
    0.15, // let chains are of edition 2024; here nested `if let`, labelled blocks, `while let` with a stack
    0.30, // async, only `--with async`
    0.10, // `Box<dyn Error>`, only `--with lib`
    0.18, // `Arc` around what several change, only `--with lib`
];

struct N { ty: String, ty2: String, f: String, f2: String, c: String, a: S, b: S, d: S, t: S, k: i64, n: i64, e: S }

fn add(w: &mut World, name: &str, params: Vec<T>, ret: T, cost: u64) { let m = w.m; w.add_fn(F { name: name.into(), m, adt: None, recv: Recv::None, params, ret, cost, called: false }); }
fn names3(w: &World, r: &mut Rng) -> (S, S, S) {
    // Not a name that a template has itself.
    let mut one = || loop { let s = w.word(r); if !include_str!("items.rs").split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|w| w == s) { return s; } };
    let a = one(); let mut b = one(); while b == a { b = one(); } let mut c = one(); while c == a || c == b { c = one(); } (a, b, c)
}
/// An expression for a type with the given variables.
fn expr(w: &mut World, r: &mut Rng, vars: &[(&str, T)], t: &T) -> String { let mut g = G::new(w, r); g.cheap = true; for (s, t) in vars { g.used.insert(s.to_string()); g.var(s, t.clone()); } let e = g.expr(t, 1); flat(&e) }
fn cond(w: &mut World, r: &mut Rng, vars: &[(&str, T)]) -> String { let mut g = G::new(w, r); g.cheap = true; for (s, t) in vars { g.used.insert(s.to_string()); g.var(s, t.clone()); } let e = g.cond(0); flat(&e) }
fn flat(e: &str) -> String { let mut s = String::new(); layout::line(e, 0, &mut s); let v: Vec<&str> = s.split('\n').map(|l| l.trim()).collect(); let mut o = String::new(); for l in v { if !o.is_empty() && !l.is_empty() && !l.starts_with(['.', ')', ']']) && !o.ends_with(['(', '[']) { o.push(' '); } o += l; } o }
fn fill(t: &str, n: &N) -> String {
    let (k, m) = (n.k.to_string(), n.n.to_string());
    let mut s = t.to_string();
    for (a, b) in [("TyA", n.ty.as_str()), ("TyB", &n.ty2), ("fn_a", &n.f), ("fn_b", &n.f2), ("CONST_A", &n.c), ("aa", n.a), ("bb", n.b), ("dd", n.d), ("tt", n.t), ("ee", n.e), ("99", &k), ("88", &m)] { s = replace_word(&s, a, b); }
    s
}
pub fn replace_word(s: &str, a: &str, b: &str) -> String {
    let (mut o, mut i) = (String::new(), 0);
    let w = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    while let Some(j) = s[i..].find(a) { let j = i + j; let e = j + a.len(); let ok = (j == 0 || !w(s.as_bytes()[j - 1])) && (e == s.len() || !w(s.as_bytes()[e])); o += &s[i..j]; o += if ok { b } else { a }; i = e; }
    o + &s[i..]
}

pub fn constant(w: &mut World, r: &mut Rng) -> String {
    let c = w.fresh_const(r);
    let (t, e) = match r.below(6) { 0 | 1 => ("usize", r.range(2, 4096).to_string()), 2 => ("u32", format!("{} << {}", r.range(1, 9), r.range(1, 12))), 3 => ("&str", format!("\"{}\"", names::sentence(r, 2).to_lowercase())), 4 => ("u64", format!("0x{:x}", r.next() >> 20)), _ => ("u8", format!("b'{}'", (b'a' + r.below(26) as u8) as char)) };
    // Based on another.
    let old: Vec<(String, T, usize)> = w.seen_consts.iter().filter(|c| c.1 == T::I("usize")).cloned().collect();
    let e = if t == "usize" && !old.is_empty() && r.pct(35) { let o = &old[r.below(old.len())]; w.uses(&o.0, o.2); format!("{} % {} + {}", o.0, r.range(20, 200), r.range(1, 9)) } else { e };
    w.add_const(&c, if t == "&str" { T::Stat } else { T::I(t) });
    format!("{}pub const {c}: {t} = {e};\n", if r.pct(30) { format!("/// {}.\n", names::sentence(r, 6)) } else { String::new() })
}
pub fn table(w: &mut World, r: &mut Rng) -> String {
    let c = w.fresh_const(r);
    if r.pct(35) { let mut taken = HashSet::new(); let n = r.range(3, 14); let v: Vec<String> = (0..n).map(|i| format!("    (\"{}\", {i})", w.word_not(r, &mut taken))).collect(); let f = w.fresh_fn(r); add(w, &f, vec![T::Str], T::Opt(bx(T::I("u32"))), 60); return format!("static {c}: &[(&str, u32)] = &[\n{},\n];\n\npub fn {f}(name: &str) -> Option<u32> {{\n    {c}.iter().find(|entry| entry.0 == name).map(|entry| entry.1)\n}}\n", v.join(",\n")); }
    let n = 1usize << r.range(3, 7);
    let mut s = format!("static {c}: [u16; {n}] = [");
    for i in 0..n { if i % 12 == 0 { s += "\n   "; } let _ = write!(s, " {},", r.below(4000)); }
    let f = w.fresh_fn(r);
    add(w, &f, vec![T::I("usize")], T::I("u16"), 6);
    let _ = write!(s, "\n];\n\npub fn {f}(index: usize) -> u16 {{\n    {c}[index % {c}.len()]\n}}\n");
    s
}
/// For a type around one integer.
pub fn operators(w: &mut World, r: &mut Rng, id: usize) -> String {
    let Kind::New(T::I(s)) = &w.adts[id].kind else { unreachable!() };
    let (s, n) = (*s, w.adts[id].name.clone());
    let all: [(S, S, S, S); 5] = [("Add", "add", "+", "wrapping_add"), ("Sub", "sub", "-", "wrapping_sub"), ("BitOr", "bitor", "|", ""), ("BitAnd", "bitand", "&", ""), ("Mul", "mul", "*", "wrapping_mul")];
    let mut o = String::new();
    let from = if r.pct(50) { 0 } else { 2 };
    for (t, f, op, m) in &all[from..from + 2 + r.below(2)] {
        let e = if m.is_empty() { format!("self.0 {op} other.0") } else { format!("self.0.{m}(other.0)") };
        let _ = write!(o, "\nimpl {t} for {n} {{\n    type Output = {n};\n\n    #[inline]\n    fn {f}(self, other: {n}) -> {n} {{\n        {n}({e})\n    }}\n}}\n");
        w.adts[id].ops.push(op);
    }
    let (t, f, op, e) = if from == 0 { ("AddAssign", "add_assign", "+=", "self.0 = self.0.wrapping_add(other.0);") } else { ("BitOrAssign", "bitor_assign", "|=", "self.0 |= other.0;") };
    let _ = write!(o, "\nimpl {t} for {n} {{\n    fn {f}(&mut self, other: {n}) {{\n        {e}\n    }}\n}}\n");
    w.adts[id].ops.push(op);
    let _ = s;
    if from == 2 { let _ = write!(o, "\nimpl Not for {n} {{\n    type Output = {n};\n\n    fn not(self) -> {n} {{\n        {n}(!self.0)\n    }}\n}}\n"); }
    o
}

pub fn item(w: &mut World, r: &mut Rng, k: usize) -> String {
    let (a, b, d) = names3(w, r);
    let n = N { ty: w.fresh_type(r), ty2: w.fresh_type(r), f: w.fresh_fn(r), f2: w.fresh_fn(r), c: w.fresh_const(r), a, b, d, t: r.pick(&["u32", "u32", "u64", "usize"]), e: r.pick(&["u8", "u16", "i32", "i64"]), k: r.range(3, 90), n: r.range(2, 9) };
    let t = T::I(n.t);
    let vars = [(a, t.clone()), (b, t.clone())];
    match k {
        0 => {
            let (c, e) = (cond(w, r, &[("item", t.clone())]), expr(w, r, &[("item", t.clone())], &t));
            add(w, &n.f, vec![T::Sl(bx(t.clone())), T::I("usize")], T::Vec(bx(t.clone())), 90);
            if n.t == "u32" || n.t == "usize" { add(w, &n.f2, vec![t.clone()], T::Iter(bx(t.clone())), 40); } else { add(w, &n.f2, vec![t.clone()], T::Iter(bx(t.clone())), 40); }
            fill(&format!("#[derive(Clone)]\npub struct TyA<'a> {{\n    aa: &'a [tt],\n    bb: usize,\n}}\n\nimpl<'a> Iterator for TyA<'a> {{\n    type Item = tt;\n\n    fn next(&mut self) -> Option<tt> {{\n        while let Some((&item, rest)) = self.aa.split_first() {{\n            self.aa = rest;\n            if {c} {{\n                self.bb += 1;\n                continue;\n            }}\n            return Some({e});\n        }}\n        None\n    }}\n\n    fn size_hint(&self) -> (usize, Option<usize>) {{\n        (0, Some(self.aa.len()))\n    }}\n}}\n\npub fn fn_a(aa: &[tt], dd: usize) -> Vec<tt> {{\n    let mut found: Vec<tt> = TyA {{ aa, bb: 0 }}.take(dd % 99 + 1).collect();\n    for (i, x) in (TyA {{ aa, bb: dd }}).enumerate().skip(1).take(4) {{\n        found.push(x ^ i as tt);\n    }}\n    found\n}}\n\npub fn fn_b(dd: tt) -> impl Iterator<Item = tt> {{\n    (0..88).map(move |x| dd.wrapping_mul(x + 99)).filter(|x| x % 3 != 1)\n}}\n"), &n)
        }
        1 => {
            add(w, &n.f, vec![t.clone(), T::I("usize")], T::I("u64"), 150);
            fill("/// At most `N` of them.\n#[derive(Clone)]\npub struct TyA<T, const N: usize> {\n    aa: [Option<T>; N],\n    bb: usize,\n}\n\nimpl<T: Copy, const N: usize> TyA<T, N> {\n    pub const fn new() -> Self {\n        TyA { aa: [None; N], bb: 0 }\n    }\n\n    pub fn push(&mut self, value: T) -> Result<(), T> {\n        if self.bb == N {\n            return Err(value);\n        }\n        self.aa[self.bb] = Some(value);\n        self.bb += 1;\n        Ok(())\n    }\n\n    pub fn iter(&self) -> impl Iterator<Item = &T> + '_ {\n        self.aa[..self.bb].iter().filter_map(|x| x.as_ref())\n    }\n}\n\nimpl<T: Copy, const N: usize> Index<usize> for TyA<T, N> {\n    type Output = T;\n\n    fn index(&self, at: usize) -> &T {\n        self.aa[at].as_ref().unwrap()\n    }\n}\n\nimpl<T: Copy, const N: usize> Extend<T> for TyA<T, N> {\n    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {\n        for x in iter {\n            if self.push(x).is_err() {\n                break;\n            }\n        }\n    }\n}\n\nimpl<T: Copy, const N: usize> FromIterator<T> for TyA<T, N> {\n    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {\n        let mut new = Self::new();\n        new.extend(iter);\n        new\n    }\n}\n\npub fn fn_a(dd: tt, count: usize) -> u64 {\n    let mut first: TyA<tt, 88> = (0..count % 12).map(|i| dd.wrapping_add(i as tt)).collect();\n    let second = [1u8, 2, 99].iter().copied().collect::<TyA<_, 4>>();\n    let _ = first.push(dd);\n    first[0] as u64 ^ second[1] as u64 ^ first.iter().map(|x| *x as u64 & 0xffff).sum::<u64>() ^ second.iter().count() as u64\n}\n", &n)
        }
        2 => {
            add(w, &n.f, vec![t.clone()], T::I("u64"), 120);
            fill("pub trait TyA {\n    type Item: Copy + PartialOrd;\n    const CONST_A: usize;\n\n    fn aa(&self, at: usize) -> Self::Item;\n\n    fn bb(&self) -> Self::Item {\n        let mut best = self.aa(0);\n        for i in 1..Self::CONST_A {\n            let x = self.aa(i);\n            if x > best {\n                best = x;\n            }\n        }\n        best\n    }\n}\n\npub struct TyB {\n    pub dd: tt,\n}\n\nimpl TyA for TyB {\n    type Item = tt;\n    const CONST_A: usize = 88;\n\n    fn aa(&self, at: usize) -> tt {\n        self.dd.rotate_left(at as u32)\n    }\n}\n\nimpl TyA for [ee; 3] {\n    type Item = ee;\n    const CONST_A: usize = 3;\n\n    fn aa(&self, at: usize) -> ee {\n        self[at % 3]\n    }\n}\n\nfn fn_b<S: TyA, I>(source: &S, others: I) -> u64\nwhere\n    I: IntoIterator,\n    I::Item: Into<S::Item>,\n    S::Item: TryInto<u64>,\n{\n    let mut best = source.bb();\n    for x in others {\n        let x = x.into();\n        if x > best {\n            best = x;\n        }\n    }\n    best.try_into().unwrap_or(99)\n}\n\npub fn fn_a(dd: tt) -> u64 {\n    let small = [1, 99 % 100, 3 as ee];\n    fn_b(&TyB { dd }, [5 as tt, dd / 2]) ^ fn_b(&small, Some(88 as ee))\n}\n", &n)
        }
        3 => {
            add(w, &n.f, vec![T::Str], T::Opt(bx(T::I("u32"))), 200);
            let sep = r.pick(&["b','", "b' '", "b'e'", "b';'"]);
            let extra = r.pick(&["", "            b'-' | b'+' => {\n                self.bb += 1;\n                Ok(TyB::Sign(byte == b'-'))\n            }\n", "            b'(' => {\n                self.bb += 1;\n                let inside = self.next()?;\n                self.expect(b')')?;\n                Ok(inside)\n            }\n"]);
            fill(&format!("#[derive(Clone, Copy, PartialEq)]\nenum TyB<'a> {{\n    Number(u32),\n    Word(&'a str),\n    Sign(bool),\n    Other(u8),\n    End,\n}}\n\npub struct TyA<'a> {{\n    aa: &'a str,\n    bb: usize,\n}}\n\nimpl<'a> TyA<'a> {{\n    pub fn new(aa: &'a str) -> Self {{\n        TyA {{ aa, bb: 0 }}\n    }}\n\n    fn peek(&self) -> Option<u8> {{\n        self.aa.as_bytes().get(self.bb).copied()\n    }}\n\n    fn expect(&mut self, byte: u8) -> Result<(), usize> {{\n        match self.peek() {{\n            Some(found) if found == byte => {{\n                self.bb += 1;\n                Ok(())\n            }}\n            _ => Err(self.bb),\n        }}\n    }}\n\n    fn run(&mut self, test: impl Fn(u8) -> bool) -> &'a str {{\n        let start = self.bb;\n        while self.peek().is_some_and(&test) {{\n            self.bb += 1;\n        }}\n        &self.aa[start..self.bb]\n    }}\n\n    fn next(&mut self) -> Result<TyB<'a>, usize> {{\n        self.run(|c| c.is_ascii_whitespace());\n        let Some(byte) = self.peek() else {{\n            return Ok(TyB::End);\n        }};\n        match byte {{\n            b'0'..=b'9' => {{\n                let digits = self.run(|c| c.is_ascii_digit());\n                digits.parse().map(TyB::Number).map_err(|_| self.bb)\n            }}\n            b'a'..=b'z' | b'A'..=b'Z' => Ok(TyB::Word(self.run(|c| c.is_ascii_alphanumeric()))),\n{extra}            {sep} => Err(self.bb),\n            _ => {{\n                self.bb += 1;\n                Ok(TyB::Other(byte))\n            }}\n        }}\n    }}\n}}\n\nfn fn_b(text: &str) -> Result<u32, usize> {{\n    let mut scanner = TyA::new(text);\n    let mut total = 99u32;\n    loop {{\n        total = match scanner.next()? {{\n            TyB::End => return Ok(total),\n            TyB::Number(n) => total.wrapping_add(n),\n            TyB::Word(word) => total.rotate_left(word.len() as u32),\n            TyB::Sign(minus) => total ^ minus as u32,\n            TyB::Other(byte) => total.wrapping_mul(byte as u32 | 1),\n        }};\n    }}\n}}\n\npub fn fn_a(text: &str) -> Option<u32> {{\n    fn_b(text).ok().or_else(|| fn_b(\"12 abc 99\").ok())\n}}\n"), &n).replace(&format!("            {sep} => Err(self.bb),\n"), if r.pct(50) { "" } else { "            b'!' => Err(self.bb),\n" })
        }
        4 => {
            let m = n.f.clone();
            let mut calls = String::new();
            let mut uses = String::new();
            for _ in 0..1 + r.zipf(6) { let (x, i) = (w.fresh_type(r), r.pick(&["u32", "usize", "u64", "u16"])); let c = r.range(1, 99); let _ = write!(calls, "\n{m}! {{\n    /// {}.\n    pub struct {x}({i}) = {c};\n}}\n", names::sentence(r, 5)); let _ = write!(uses, "        .wrapping_add({x}::new(seed as {i}).get() as u64)\n        .wrapping_add({x}::FIRST.get() as u64)\n"); }
            add(w, &n.f2, vec![T::I("u64")], T::I("u64"), 30);
            format!("macro_rules! {m} {{\n    ($(#[$meta:meta])* $vis:vis struct $name:ident($inner:ty) = $first:expr;) => {{\n        $(#[$meta])*\n        #[derive(Clone, Copy, PartialEq, Eq)]\n        $vis struct $name($inner);\n\n        impl $name {{\n            pub const FIRST: $name = $name($first);\n\n            #[inline]\n            pub fn new(index: $inner) -> Self {{\n                $name(index)\n            }}\n\n            #[inline]\n            pub fn get(self) -> $inner {{\n                self.0\n            }}\n        }}\n\n        impl From<$inner> for $name {{\n            fn from(index: $inner) -> Self {{\n                $name::new(index)\n            }}\n        }}\n    }};\n}}\n{calls}\npub fn {}(seed: u64) -> u64 {{\n    seed\n{}}}\n", n.f2, uses)
        }
        5 => {
            let m = n.f.clone();
            add(w, &n.f2, vec![t.clone(), t.clone()], t.clone(), 12);
            let (x, y) = (expr(w, r, &vars, &t), expr(w, r, &vars, &t));
            fill(&format!("macro_rules! {m} {{\n    ($x:expr) => {{\n        $x\n    }};\n    ($x:expr, $($rest:expr),+) => {{{{\n        let first = $x;\n        let rest = {m}!($($rest),+);\n        if first > rest {{ first }} else {{ rest }}\n    }}}};\n}}\n\npub fn fn_b(aa: tt, bb: tt) -> tt {{\n    let dd = {m}!(aa, bb, 99);\n    {m}!(dd, {x}, {y}) ^ {m}!(1, 88)\n}}\n"), &n)
        }
        6 => {
            add(w, &n.f, vec![t.clone()], t.clone(), 40);
            fill("pub struct TyA {\n    aa: Vec<tt>,\n    pub bb: bool,\n}\n\nimpl Deref for TyA {\n    type Target = [tt];\n\n    fn deref(&self) -> &[tt] {\n        &self.aa\n    }\n}\n\nimpl DerefMut for TyA {\n    fn deref_mut(&mut self) -> &mut [tt] {\n        self.bb = true;\n        &mut self.aa\n    }\n}\n\npub fn fn_a(dd: tt) -> tt {\n    let mut all = TyA { aa: vec![dd, 99, 88], bb: false };\n    if all.len() > 2 && !all.is_empty() {\n        all[1] = dd / 3;\n        all.swap(0, 2);\n    }\n    all.iter().fold(all.bb as tt, |sum, x| sum.wrapping_mul(7) ^ x)\n}\n", &n)
        }
        7 => {
            add(w, &n.f, vec![T::I("u32"), T::Bool], T::I("u32"), 30);
            fill("/// Counts what is open.\npub struct TyA<'a> {\n    aa: &'a Cell<u32>,\n    bb: u32,\n}\n\nimpl<'a> TyA<'a> {\n    pub fn new(aa: &'a Cell<u32>, bb: u32) -> Self {\n        aa.set(aa.get().wrapping_add(bb));\n        TyA { aa, bb }\n    }\n}\n\nimpl Drop for TyA<'_> {\n    fn drop(&mut self) {\n        self.aa.set(self.aa.get().rotate_left(3) ^ self.bb);\n    }\n}\n\npub fn fn_a(dd: u32, early: bool) -> u32 {\n    let open = Cell::new(99);\n    let outer = TyA::new(&open, dd);\n    {\n        let _inner = TyA::new(&open, 88);\n        if early {\n            return open.get();\n        }\n    }\n    drop(outer);\n    let list = [TyA::new(&open, 1), TyA::new(&open, 2)];\n    let last = list.into_iter().last();\n    open.get() ^ last.map_or(0, |guard| guard.bb)\n}\n", &n)
        }
        8 => {
            add(w, &n.f, vec![T::Str, T::I("i64")], T::I("u64"), 60);
            fill("#[derive(Clone, Copy, PartialEq, Eq)]\npub enum TyA {\n    Low = 1,\n    Mid = 88,\n    High = 99 + 88,\n}\n\npub struct TyB(i64);\n\nimpl TryFrom<i64> for TyA {\n    type Error = TyB;\n\n    fn try_from(value: i64) -> Result<Self, TyB> {\n        Ok(match value {\n            0 | 1 => TyA::Low,\n            2..=88 => TyA::Mid,\n            x if x > 88 => TyA::High,\n            _ => return Err(TyB(value)),\n        })\n    }\n}\n\nimpl FromStr for TyA {\n    type Err = TyB;\n\n    fn from_str(text: &str) -> Result<Self, TyB> {\n        match text {\n            \"low\" => Ok(TyA::Low),\n            \"mid\" | \"middle\" => Ok(TyA::Mid),\n            \"high\" => Ok(TyA::High),\n            _ => text.parse::<i64>().map_err(|_| TyB(-1)).and_then(TyA::try_from),\n        }\n    }\n}\n\nimpl AsRef<str> for TyA {\n    fn as_ref(&self) -> &str {\n        match self {\n            TyA::Low => \"low\",\n            TyA::Mid => \"mid\",\n            TyA::High => \"high\",\n        }\n    }\n}\n\npub fn fn_a(text: &str, value: i64) -> u64 {\n    let from: Result<TyA, _> = value.try_into();\n    let bb = from.map(|x| x as u64).unwrap_or_else(|error| error.0 as u64);\n    match TyA::from_str(text) {\n        Ok(x) => bb ^ x.as_ref().len() as u64,\n        Err(TyB(x)) => bb.wrapping_add(x as u64),\n    }\n}\n", &n)
        }
        9 => {
            add(w, &n.f, vec![t.clone(), t.clone()], T::I("u64"), 80);
            fill("#[derive(Clone, Copy, Eq)]\npub struct TyA {\n    aa: tt,\n    bb: ee,\n}\n\nimpl PartialEq for TyA {\n    fn eq(&self, other: &Self) -> bool {\n        self.aa == other.aa\n    }\n}\n\nimpl PartialOrd for TyA {\n    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {\n        Some(self.cmp(other))\n    }\n}\n\nimpl Ord for TyA {\n    fn cmp(&self, other: &Self) -> Ordering {\n        self.aa.cmp(&other.aa).reverse().then_with(|| self.bb.cmp(&other.bb))\n    }\n}\n\nimpl Hash for TyA {\n    fn hash<H: Hasher>(&self, state: &mut H) {\n        self.aa.hash(state);\n        state.write_u8(99);\n    }\n}\n\nstruct TyB(u64);\n\nimpl Hasher for TyB {\n    fn finish(&self) -> u64 {\n        self.0\n    }\n\n    fn write(&mut self, bytes: &[u8]) {\n        for byte in bytes {\n            self.0 = (self.0 ^ *byte as u64).wrapping_mul(0x100_0000_01b3);\n        }\n    }\n}\n\npub fn fn_a(aa: tt, dd: tt) -> u64 {\n    let (first, second) = (TyA { aa, bb: 1 }, TyA { aa: dd, bb: 88 });\n    let mut state = TyB(99);\n    first.max(second).hash(&mut state);\n    (Some(second), first < second).1.hash(&mut state);\n    match first.cmp(&second) {\n        Ordering::Less => state.finish(),\n        Ordering::Equal => 0,\n        Ordering::Greater => !state.finish(),\n    }\n}\n", &n)
        }
        10 => {
            w.add_const(&n.c, T::I("usize"));
            add(w, &n.f2, vec![T::I("usize")], T::I("u32"), 10);
            fill("const fn fn_a(mut value: u32, steps: usize) -> u32 {\n    let mut i = 0;\n    while i < steps {\n        value = if value % 2 == 0 { value / 2 } else { value.wrapping_mul(3) ^ 99 };\n        i += 1;\n    }\n    value\n}\n\nstatic TyA: [u32; 88] = {\n    let mut table = [0; 88];\n    let mut i = 0;\n    while i < table.len() {\n        table[i] = fn_a(i as u32 + 99, i);\n        i += 1;\n    }\n    table\n};\npub const CONST_A: usize = fn_a(99, 88) as usize % 1000 + 1;\n\npub fn fn_b(dd: usize) -> u32 {\n    TyA[dd % TyA.len()] ^ const { fn_a(88, 5) }\n}\n", &N { ty: n.c.clone() + "_TABLE", ..n })
        }
        11 => {
            let e = expr(w, r, &[(a, t.clone())], &t);
            add(w, &n.f, vec![t.clone(), T::Sl(bx(t.clone()))], t.clone(), 150);
            fill(&format!("pub fn fn_b<F>(items: &[tt], mut test: F) -> Option<tt>\nwhere\n    F: FnMut(&tt) -> bool,\n{{\n    for item in items {{\n        if test(item) {{\n            return Some(*item);\n        }}\n    }}\n    None\n}}\n\npub struct TyA {{\n    bb: Box<dyn Fn(tt) -> tt>,\n    dd: usize,\n}}\n\nfn TyB(by: tt) -> impl Fn(tt) -> tt {{\n    move |aa| aa.wrapping_mul(by | 1)\n}}\n\npub fn fn_a(dd: tt, items: &[tt]) -> tt {{\n    let steps = [TyA {{ bb: Box::new(TyB(99)), dd: 1 }}, TyA {{ bb: Box::new(move |aa| {e}), dd: 2 }}];\n    let mut seen = 0;\n    let found = fn_b(items, |x| {{\n        seen += 1;\n        *x > dd\n    }});\n    steps.iter().filter(|step| step.dd != 88).fold(found.unwrap_or(dd) ^ seen, |value, step| (step.bb)(value))\n}}\n"), &N { ty2: n.f2.clone() + "_by", ..n })
        }
        12 => {
            add(w, &n.f, vec![T::I("u32")], T::I("u32"), 12);
            fill("#[repr(C)]\n#[derive(Clone, Copy)]\npub union TyA {\n    aa: u32,\n    bb: [u8; 4],\n}\n\npub fn fn_a(dd: u32) -> u32 {\n    let mut bits = TyA { aa: dd };\n    unsafe {\n        bits.bb[3] ^= 99;\n        bits.aa.swap_bytes()\n    }\n}\n", &n)
        }
        13 => {
            add(w, &n.f, vec![T::Sl(bx(t.clone()))], T::I("u64"), 80);
            fill("#[repr(C)]\n#[derive(Clone, Copy)]\npub struct TyA {\n    aa: u8,\n    bb: tt,\n    dd: u16,\n}\n\n/// # Safety\n/// `from` must be valid for `len` reads.\npub unsafe fn fn_b(from: *const tt, len: usize) -> u64 {\n    let mut sum = 0u64;\n    let mut at = from;\n    let end = from.add(len);\n    while at < end {\n        sum = sum.rotate_left(5) ^ *at as u64;\n        at = at.add(1);\n    }\n    sum\n}\n\npub fn fn_a(items: &[tt]) -> u64 {\n    let mut value = TyA { aa: 99, bb: 88, dd: 3 };\n    let place = &mut value as *mut TyA;\n    // SAFETY: both point to what is there.\n    unsafe {\n        (*place).dd = items.len() as u16;\n        fn_b(items.as_ptr(), items.len()) ^ (*place).dd as u64 ^ mem::size_of::<TyA>() as u64\n    }\n}\n", &n)
        }
        14 => {
            let k = r.weighted(&numbers::REAL);
            let mut names = |r: &mut Rng, ty: bool| if ty { w.fresh_type(r) } else { w.fresh_fn(r) };
            let i = numbers::item(r, k, &mut names);
            let ps: Vec<T> = i.params.iter().map(|p| if p.starts_with('f') { T::F64 } else { T::I(p) }).collect();
            // As the generator knows neither all types nor f32, only some can be called from everywhere.
            let ok = |t: S| ["u8", "u16", "u32", "u64", "usize", "i32", "i64", "f64"].contains(&t);
            if i.params.iter().all(|p| ok(p)) && ok(i.ret) { add(w, &i.name, ps, if i.ret == "f64" { T::F64 } else { T::I(i.ret) }, 60); return i.text.trim_end().to_string() + "\n"; }
            let f = w.fresh_fn(r);
            add(w, &f, vec![T::I("u64")], T::I("u64"), 70);
            let args: Vec<String> = i.params.iter().map(|p| if p.starts_with('f') { format!("(seed >> 40) as {p} / 256.0") } else { format!("seed as {p}") }).collect();
            format!("{}\npub fn {f}(seed: u64) -> u64 {{\n    {}({}) as u64\n}}\n", i.text.trim_end(), i.name, args.join(", "))
        }
        15 => {
            let on = r.pct(50);
            let c = if on { r.pick(&["not(feature = \"serde\")", "not(target_pointer_width = \"16\")", "not(windows)", "all(not(feature = \"simd\"), not(miri))", "any(unix, windows)"]) } else { r.pick(&["feature = \"serde\"", "feature = \"std\"", "windows", "all(feature = \"simd\", target_arch = \"x86_64\")", "miri", "feature = \"tracing\""]) };
            let f = n.f.clone();
            let (x, y) = (expr(w, r, &vars, &t), cond(w, r, &vars));
            let body = fill(&format!("pub fn fn_a(aa: tt, bb: tt) -> tt {{\n    if {y} {{\n        return bb;\n    }}\n    {x}\n}}\n"), &n);
            match r.below(3) {
                0 if !on => fill(&format!("#[cfg({c})]\nimpl fn_a::Serialize for TyA {{\n    fn serialize<S: fn_a::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {{\n        serializer.serialize_tt(self.aa)\n    }}\n}}\n"), &n),
                1 if !on => { add(w, &f, vec![t.clone(), t.clone()], t.clone(), 15); format!("#[cfg({c})]\n{}\n#[cfg(not({c}))]\n{body}", fill("pub fn fn_a(aa: tt, bb: tt) -> tt {\n    bb::fn_b(aa) + bb\n}\n", &n)) }
                _ => { if on { add(w, &f, vec![t.clone(), t.clone()], t.clone(), 15); } format!("#[cfg({c})]\n{}{body}", if r.pct(40) { "#[cfg_attr(docsrs, doc(cfg(feature = \"std\")))]\n" } else { "" }) }
            }
        }
        16 => {
            add(w, &n.f, vec![T::Sl(bx(t.clone()))], T::I("u64"), 120);
            fill("pub trait TyA {\n    type Item<'a>\n    where\n        Self: 'a;\n\n    fn bb<'a>(&'a mut self) -> Option<Self::Item<'a>>;\n}\n\npub struct TyB {\n    aa: Vec<tt>,\n    dd: usize,\n}\n\nimpl TyA for TyB {\n    type Item<'a> = &'a mut [tt];\n\n    fn bb<'a>(&'a mut self) -> Option<&'a mut [tt]> {\n        let start = self.dd;\n        self.dd += 1;\n        self.aa.get_mut(start..start + 2)\n    }\n}\n\npub fn fn_a(items: &[tt]) -> u64 {\n    let mut windows = TyB { aa: Vec::from(items), dd: 0 };\n    let mut sum = 99u64;\n    while let Some(pair) = windows.bb() {\n        pair[1] ^= pair[0];\n        sum = sum.rotate_left(7) ^ pair[1] as u64;\n    }\n    sum\n}\n", &n)
        }
        17 => {
            add(w, &n.f, vec![T::Sl(bx(t.clone())), T::I("usize")], t.clone(), 120);
            fill("fn fn_b(items: impl IntoIterator<Item = tt>, start: impl Into<u64>) -> tt {\n    let mut last = start.into() as tt;\n    for item in items {\n        last = last.rotate_right(1) ^ item;\n    }\n    last\n}\n\npub fn fn_a(items: &[tt], dd: usize) -> tt {\n    fn_b(items.iter().copied().skip(dd % 88), 99u32) ^ fn_b(Some(88), true)\n}\n", &n)
        }
        18 => {
            add(w, &n.f, vec![T::Sl(bx(t.clone())), t.clone()], t.clone(), 200);
            fill("pub fn fn_a(items: &[tt], dd: tt) -> tt {\n    let mut stack = vec![items];\n    let mut best = dd;\n    'outer: while let Some(part) = stack.pop() {\n        if let [first, .., last] = part {\n            if let Some(sum) = first.checked_add(*last) {\n                best = best.max(sum);\n            }\n            let (left, right) = part.split_at(part.len() / 2);\n            for side in [left, right] {\n                if side.len() > 88 {\n                    stack.push(side);\n                } else if side.contains(&99) {\n                    break 'outer;\n                }\n            }\n        }\n    }\n    best\n}\n", &n)
        }
        20 | 21 if !w.later.lib => return String::new(),
        20 => {
            add(w, &n.f, vec![T::Str], T::String, 200);
            fill("#[derive(Debug)]\npub struct TyA {\n    aa: String,\n    bb: usize,\n}\n\nimpl fmt::Display for TyA {\n    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {\n        write!(f, \"{} at {}\", self.aa, self.bb)\n    }\n}\n\nimpl std::error::Error for TyA {}\n\nfn fn_b(text: &str) -> Result<u32, Box<dyn std::error::Error>> {\n    let (name, value) = text.split_once(' ').ok_or(\"no value\")?;\n    if name.len() > 5 {\n        return Err(Box::new(TyA { aa: name.to_owned(), bb: 99 }));\n    }\n    if value.len() > 88 {\n        return Err(format!(\"{name}: {value} is too long\").into());\n    }\n    let value: u32 = value.trim().parse()?;\n    Ok(value)\n}\n\npub fn fn_a(text: &str) -> String {\n    match fn_b(text) {\n        Ok(value) => value.to_string(),\n        Err(error) => match error.downcast_ref::<TyA>() {\n            Some(own) => own.aa.clone(),\n            None => error.to_string(),\n        },\n    }\n}\n", &n)
        }
        21 => {
            add(w, &n.f, vec![T::Str], T::String, 300);
            fill("#[derive(Debug, Default)]\nstruct TyB {\n    aa: std::cell::RefCell<Vec<String>>,\n    dd: std::cell::Cell<usize>,\n}\n\npub struct TyA {\n    inner: Rc<TyB>,\n    name: Rc<str>,\n}\n\nimpl TyA {\n    fn bb(&self, text: &str) {\n        self.inner.aa.borrow_mut().push(format!(\"{}.{text}\", self.name));\n        self.inner.dd.set(self.inner.dd.get() + text.len());\n    }\n}\n\npub fn fn_a(text: &str) -> String {\n    let first = TyA { inner: Rc::default(), name: Rc::from(\"aa\") };\n    let second = TyA { inner: Rc::clone(&first.inner), name: first.name.clone() };\n    for part in text.split(' ').filter(|part| !part.is_empty()) {\n        first.bb(part);\n    }\n    second.bb(\"99\");\n    let mut all = String::with_capacity(second.inner.dd.get());\n    for (i, line) in second.inner.aa.borrow().iter().enumerate() {\n        if i > 0 {\n            all.push_str(\", \");\n        }\n        all.push_str(line);\n    }\n    all\n}\n", &n)
        }
        // --with async
        _ => {
            if !w.later.asyn { return String::new(); }
            add(w, &n.f, vec![t.clone()], T::I("u64"), 60);
            fill("async fn fn_b(aa: tt) -> Result<u64, tt> {\n    if aa % 88 == 0 {\n        return Err(aa);\n    }\n    Ok(aa as u64 ^ 99)\n}\n\nasync fn TyA(bb: tt) -> Result<u64, tt> {\n    let first = fn_b(bb).await?;\n    let second = async { fn_b(bb / 2 | 1).await.unwrap_or(99) }.await;\n    Ok(first.rotate_left(9) ^ second)\n}\n\npub fn fn_a(dd: tt) -> u64 {\n    use std::future::Future;\n    use std::task::{Context, Poll, Waker};\n    let mut future = std::pin::pin!(TyA(dd));\n    let mut context = Context::from_waker(Waker::noop());\n    loop {\n        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {\n            return value.unwrap_or_else(|error| error as u64);\n        }\n    }\n}\n", &N { ty: n.f.clone() + "_all", ..n })
        }
    }
}
