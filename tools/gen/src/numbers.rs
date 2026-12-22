//! Items about numbers: floats, 128-bit integers, the methods of integers, atomics. For the option `--numbers` of profile `real`
//! (rates: `extras.rs`), the profile `numbers`, which has nothing else, and `difftest --fuzz --numbers`.
//!
//! No result depends on the bits of a NaN, which rustc leaves open.
use crate::rng::Rng;
use crate::{emit, names};
use std::fmt::Write;

pub type S = &'static str;
pub const KINDS: usize = 6;
/// Of the kinds, so that the rates of `experiments/measure/numbers.py` come out: fns on floats, structs of floats, methods of integers, 128 bits, atomics, tables of floats.
pub const REAL: [f64; KINDS] = [1.7, 0.9, 5.0, 1.8, 3.6, 0.5];

/// `text` at the level of modules, and in it `fn name(params) -> ret`.
pub struct Item { pub text: String, pub name: String, pub params: Vec<S>, pub ret: S }

#[derive(Clone)]
struct V { name: String, t: S, set: bool }
struct G<'a> { r: &'a mut Rng, vars: Vec<V>, n: usize, ints: bool }

fn float(t: S) -> bool { t.starts_with('f') }
fn wide(t: S) -> bool { t.ends_with("128") }
/// `usize` may have 32.
fn bits(t: S) -> u32 { match &t[1..] { "8" => 8, "16" => 16, "32" => 32, "128" => 128, "64" => 64, _ => 32 } }

impl G<'_> {
    fn name(&mut self) -> String {
        self.n += 1;
        let w = ["x", "y", "low", "high", "total", "ratio", "scale", "delta", "offset", "part", "step", "value", "left", "right", "limit", "error", "rest", "width"];
        let s = self.r.pick(&w);
        if self.vars.iter().any(|v| v.name == s) { format!("{s}{}", self.n) } else { s.into() }
    }
    fn add(&mut self, name: &str, t: S, set: bool) { self.vars.push(V { name: name.into(), t, set }); }
    fn var(&mut self, t: S) -> Option<String> {
        let v: Vec<_> = self.vars.iter().filter(|v| v.t == t).collect();
        if v.is_empty() { return None; }
        // Late ones first: most values are used soon after they are made.
        let i = v.len() - 1 - self.r.zipf(v.len());
        Some(v[i].name.clone())
    }
    fn lit(&mut self, t: S, typed: bool) -> String {
        let r = &mut self.r;
        let s = if float(t) {
            match r.weighted(&[40.0, 25.0, 12.0, 5.0, 3.0]) {
                0 => r.pick(&["0.0", "1.0", "0.5", "2.0", "100.0", "10.0", "0.25", "1.5", "3.0", "1e-3"]).into(),
                1 => format!("{}.{}", r.below(300), r.below(1000)),
                2 => format!("0.{:04}", r.below(10000)),
                3 => format!("{}e{}", r.range(1, 9), r.range(-12, 12)),
                _ => format!("{}.{}{}", r.below(10), r.next() % 1_000_000_000, r.next() % 10_000_000),
            }
        } else {
            let top = bits(t) - (t.as_bytes()[0] == b'i') as u32;
            match r.weighted(&[50.0, 20.0, 20.0, 10.0]) {
                0 => r.range(1, 17).to_string(),
                1 => r.range(18, 120).to_string(),
                2 => format!("0x{:x}", r.next() >> 1 >> (63 - top.min(63))),
                _ => match r.below(3) { 0 if top > 64 => format!("0x{:x}", (r.next() as u128) << 40 | 5), 0 | 1 => format!("{t}::MAX"), _ => format!("1 << {}", r.below(top as usize)) },
            }
        };
        if s.contains("<<") { return format!("(1{t} << {})", &s[5..]); }
        if typed && !s.contains(':') { format!("{s}{t}") } else { s }
    }
    /// What a method can be called on.
    fn recv(&mut self, t: S, d: i32) -> String {
        if d <= 0 || self.r.pct(70) {
            return match self.var(t) { Some(v) if self.r.pct(92) => v, _ => self.lit(t, true) };
        }
        let e = self.expr(t, d);
        // A literal alone has no type.
        if e.bytes().all(|c| c.is_ascii_hexdigit() || b".x-_".contains(&c)) { return self.lit(t, true); }
        format!("({e})")
    }
    fn cond(&mut self, d: i32) -> String {
        let ts: Vec<S> = self.vars.iter().map(|v| v.t).collect();
        let t = self.r.pick(&ts);
        let (a, b) = (self.recv(t, d - 1), self.recv(t, d - 1));
        if float(t) && self.r.pct(12) { return format!("{a}.{}()", self.r.pick(&["is_nan", "is_finite", "is_infinite", "is_sign_negative"])); }
        let op = self.r.pick(&["<", ">", "<", ">", "<=", ">=", "==", "!="]);
        let s = format!("{a} {op} {b}");
        if self.r.pct(15) { format!("{s} && {}", self.cond(d - 1)) } else { s }
    }
    fn shift(&mut self, t: S) -> usize { self.r.below(bits(t) as usize) }
    /// Not to be used as an operand without brackets.
    fn expr(&mut self, t: S, d: i32) -> String {
        if d <= 0 {
            if self.r.pct(25) { if let Some(e) = self.cast(t) { return e; } }
            return match self.var(t) { Some(v) if self.r.pct(75) => v, _ => self.lit(t, false) };
        }
        if float(t) {
            return match self.r.weighted(&[26.0, 22.0, 9.0, 12.0, 14.0, 5.0, 3.0, 4.0, 2.0]) {
                0 => format!("{} * {}", self.recv(t, d - 1), self.recv(t, d - 1)),
                1 => format!("{} {} {} * {}", self.recv(t, d - 1), self.r.pick(&["+", "-"]), self.recv(t, d - 1), self.recv(t, 0)),
                2 => format!("{} / {}", self.recv(t, d - 1), self.recv(t, d - 1)),
                3 => format!("{} {} {}", self.recv(t, d - 1), self.r.pick(&["+", "-"]), self.recv(t, d - 1)),
                4 => format!("{}.{}()", self.recv(t, d - 1), self.r.pick(&["abs", "sqrt", "floor", "ceil", "round", "trunc", "fract", "signum", "recip"])),
                5 => format!("{}.{}({})", self.recv(t, d - 1), self.r.pick(&["max", "min", "copysign"]), self.lit(t, false)),
                6 => format!("-{}", self.recv(t, d - 1)),
                7 => format!("if {} {{ {} }} else {{ {} }}", self.cond(d - 1), self.expr(t, d - 1), self.expr(t, d - 1)),
                _ => format!("{} % {}", self.recv(t, d - 1), self.recv(t, 0)),
            };
        }
        let (r, k) = (self.recv(t, d - 1), self.shift(t));
        match self.r.weighted(&[20.0, 8.0, 9.0, 4.0, 3.0, 4.0, 12.0, 8.0, 5.0, 4.0]) {
            0 => format!("{r}.{}({})", self.r.pick(&["wrapping_add", "wrapping_sub", "wrapping_mul", "wrapping_add", "wrapping_mul"]), self.expr(t, d - 1)),
            1 => format!("{r}.{}({})", self.r.pick(&["saturating_sub", "saturating_add", "saturating_sub", "saturating_mul"]), self.expr(t, d - 1)),
            2 => format!("{r}.{}({}).{}", self.r.pick(&["checked_add", "checked_sub", "checked_mul", "checked_div", "checked_rem"]), self.expr(t, d - 1), if self.r.pct(75) { format!("unwrap_or({})", self.lit(t, false)) } else { "unwrap_or_default()".into() }),
            3 => format!("{r}.{}({})", self.r.pick(&["rotate_left", "rotate_right"]), self.r.below(100)),
            4 => format!("{r}.{}()", self.r.pick(&["swap_bytes", "reverse_bits", "to_be", "to_le"])),
            5 => format!("{r}.{}() as {t}", self.r.pick(&["leading_zeros", "trailing_zeros", "count_ones", "count_zeros", "trailing_ones"])),
            6 => format!("{r} {} {}", self.r.pick(&["&", "|", "^"]), self.recv(t, d - 1)),
            7 => format!("{r} >> {k}"),
            8 => { let n = self.r.range(2, 90); format!("{r} {} {n}", self.r.pick(&["/", "%"])) }
            _ => format!("if {} {{ {r} }} else {{ {} }}", self.cond(d - 1), self.expr(t, d - 1)),
        }
    }
    /// From a variable of another type.
    fn cast(&mut self, t: S) -> Option<String> {
        let v: Vec<_> = self.vars.iter().filter(|v| v.t != t && (self.ints || float(v.t) == float(t) || !float(v.t))).cloned().collect();
        if v.is_empty() { return None; }
        let i = self.r.below(v.len());
        let (n, f) = (v[i].name.clone(), v[i].t);
        Some(if bits(f) == bits(t) && float(f) != float(t) && self.r.pct(20) && !f.ends_with("size") && !t.ends_with("size") && !wide(t) {
            if float(t) { format!("{t}::from_bits({n}{})", if f.starts_with('i') { format!(" as u{}", bits(t)) } else { String::new() }) }
            else { format!("(if {n}.is_nan() {{ 1 }} else {{ {n}.to_bits(){} }})", if t.starts_with('i') { format!(" as {t}") } else { String::new() }) }
        } else { format!("({n} as {t})") })
    }
    fn stmts(&mut self, n: usize, ts: &[S], ind: usize, out: &mut String) {
        let pad = "    ".repeat(ind);
        for _ in 0..n {
            let t = self.r.pick(ts);
            let d = 1 + self.r.pct(40) as i32;
            let set: Vec<V> = self.vars.iter().filter(|v| v.set).cloned().collect();
            match self.r.weighted(&[60.0, if set.is_empty() { 0.0 } else { 25.0 }, if set.is_empty() || ind > 2 { 0.0 } else { 12.0 }, if set.is_empty() || ind > 1 { 0.0 } else { 9.0 }]) {
                0 => {
                    let e = self.expr(t, d);
                    let (x, m) = (self.name(), self.r.pct(30));
                    // An own type wherever the value does not say it.
                    let ann = if self.r.pct(20) || e.starts_with("if ") || !e.contains(|c: char| c.is_ascii_lowercase()) { format!(": {t}") } else { String::new() };
                    let _ = writeln!(out, "{pad}let {}{x}{ann} = {e};", if m { "mut " } else { "" });
                    self.add(&x, t, m);
                }
                1 => {
                    let v = &set[self.r.below(set.len())];
                    let e = self.expr(v.t, d);
                    let op = if float(v.t) { self.r.pick(&["=", "+=", "-=", "*=", "/="]) } else { self.r.pick(&["=", "^=", "|=", "&="]) };
                    let _ = writeln!(out, "{pad}{} {op} {e};", v.name);
                }
                k => {
                    let i = self.vars.len();
                    if k == 2 { let _ = writeln!(out, "{pad}if {} {{", self.cond(1)); }
                    else { let x = self.name(); let _ = writeln!(out, "{pad}for {x} in 0..{}u32 {{", self.r.range(2, 9)); self.add(&x, "u32", false); }
                    let m = 1 + self.r.below(3);
                    self.stmts(m, ts, ind + 1, out);
                    let v = &set[self.r.below(set.len())];
                    let e = self.expr(v.t, 1);
                    let _ = writeln!(out, "{pad}    {} = {e};\n{pad}}}", v.name);
                    self.vars.truncate(i);
                }
            }
        }
    }
    fn func(&mut self, name: &str, head: &str, params: &[S], ret: S, ts: &[S], n: usize, out: &mut String) {
        let ps: Vec<String> = params.iter().map(|t| { let x = self.name(); self.add(&x, t, false); format!("{x}: {t}") }).collect();
        let _ = writeln!(out, "pub fn {name}({}) -> {ret} {{\n{head}", ps.join(", "));
        self.stmts(n, ts, 1, out);
        let e = self.expr(ret, 2);
        let _ = writeln!(out, "    {e}\n}}\n");
    }
}

/// `fresh`: names for a fn (`false`) or a type (`true`) that the module does not have yet.
pub fn item(r: &mut Rng, kind: usize, fresh: &mut dyn FnMut(&mut Rng, bool) -> String) -> Item {
    let name = fresh(r, false);
    let mut text = String::new();
    let f = if r.pct(75) { "f64" } else { "f32" };
    let n = r.range(2, 7) as usize;
    let (params, ret): (Vec<S>, S);
    match kind {
        0 => {
            params = (0..r.range(1, 3)).map(|i| if i == 0 || r.pct(60) { f } else { r.pick(&["u32", "u64", "i32", "usize"]) }).collect();
            ret = f;
            G { r, vars: vec![], n: 0, ints: true }.func(&name, "", &params, ret, &[f, f, f, "f64", "i32"], n, &mut text);
        }
        1 => {
            let ty = fresh(r, true);
            let mut fs: Vec<(S, S)> = ["width", "height", "weight", "origin", "count", "gain"].iter().filter(|_| r.pct(60)).map(|&x| (x, if x == "count" { "u32" } else { f })).collect();
            if fs.len() < 2 { fs = vec![("width", f), ("height", f)]; }
            let _ = writeln!(text, "#[derive(Clone, Copy, PartialEq)]\npub struct {ty} {{");
            for x in &fs { let _ = writeln!(text, "    pub {}: {},", x.0, x.1); }
            let _ = writeln!(text, "}}\n\nimpl {ty} {{");
            let ps: Vec<String> = fs.iter().map(|x| format!("{}: {}", x.0, x.1)).collect();
            let _ = writeln!(text, "    pub fn new({}) -> {ty} {{\n        {ty} {{ {} }}\n    }}\n", ps.join(", "), fs.iter().map(|x| x.0).collect::<Vec<_>>().join(", "));
            let me = |set: bool| fs.iter().map(|x| V { name: format!("self.{}", x.0), t: x.1, set }).collect::<Vec<_>>();
            let mut g = G { r, vars: me(false), n: 0, ints: false };
            let e = g.expr(f, 2);
            let _ = writeln!(text, "    pub fn size(&self) -> {f} {{\n        {e}\n    }}\n\n    pub fn scale(&mut self, by: {f}) {{");
            g.vars = me(true); g.add("by", f, false);
            for x in &fs { if x.1 == f { let e = g.expr(f, 1); let _ = writeln!(text, "        self.{} = {e};", x.0); } }
            let _ = writeln!(text, "    }}\n}}\n");
            params = fs.iter().map(|x| x.1).collect();
            ret = f;
            let mut g = G { r, vars: vec![], n: 0, ints: false };
            let ps: Vec<String> = params.iter().map(|t| { let x = g.name(); g.add(&x, t, false); x }).collect();
            let sig: Vec<String> = ps.iter().zip(&params).map(|(x, t)| format!("{x}: {t}")).collect();
            let by = g.expr(f, 1);
            let _ = writeln!(text, "pub fn {name}({}) -> {f} {{\n    let first = {ty}::new({});\n    let mut shape = first;\n    shape.scale({by});\n    if shape == first {{\n        return {};\n    }}\n    shape.size() + first.size()\n}}\n", sig.join(", "), ps.join(", "), g.lit(f, false));
        }
        2 => {
            let t = r.pick(&["u32", "u64", "u64", "usize", "i32", "i64", "u16", "u8"]);
            params = vec![t; 1 + r.pct(60) as usize];
            ret = t;
            let mut g = G { r, vars: vec![], n: 0, ints: false };
            let bytes = g.r.pct(35);
            let mut head = String::new();
            if bytes {
                let (x, y) = (g.r.pick(&["le", "be", "ne"]), bits(t) / 8);
                if t.ends_with("size") { return item(r, 2, fresh); }
                let _ = write!(head, "    let mut bytes = {}.to_{x}_bytes();\n    bytes.swap(0, {});\n    let packed = {t}::from_{x}_bytes(bytes);", g.lit(t, true), y - 1);
                g.add("packed", t, false);
            }
            g.func(&name, &head, &params, ret, &[t, t, t, "u32"], n, &mut text);
        }
        3 => {
            let t = if r.pct(75) { "u128" } else { "i128" };
            params = vec!["u64"; 1 + r.pct(60) as usize];
            ret = "u64";
            let mut g = G { r, vars: vec![], n: 0, ints: false };
            let ps: Vec<String> = params.iter().map(|t| { let x = g.name(); g.add(&x, t, false); x }).collect();
            let (a, b) = (&ps[0], &ps[ps.len() - 1]);
            let (m, q, k) = (g.lit("u64", true), g.lit("u64", true), g.r.range(1, 63));
            let _ = writeln!(text, "pub fn {name}({}) -> u64 {{\n    let mut wide = ({a} as {t} & 0x7fff_ffff_ffff_ffff) * ({b} >> 1) as {t} + {m} as {t};\n    let quot = wide / ({q} >> 1 | 1) as {t};\n    wide ^= quot << {k};", ps.iter().map(|x| format!("{x}: u64")).collect::<Vec<_>>().join(", "));
            g.add("wide", t, true); g.add("quot", t, false);
            g.stmts(n / 2, &[t, t, "u64"], 1, &mut text);
            let _ = writeln!(text, "    (wide >> 64) as u64 ^ wide as u64\n}}\n");
        }
        4 => {
            let (a, t) = r.pick(&[("AtomicUsize", "usize"), ("AtomicUsize", "usize"), ("AtomicU64", "u64"), ("AtomicU32", "u32"), ("AtomicBool", "bool"), ("AtomicI64", "i64"), ("AtomicU8", "u8")]);
            let st = name.to_uppercase();
            let o = |r: &mut Rng| r.pick(&["Relaxed", "Relaxed", "SeqCst", "AcqRel", "Acquire", "Release"]);
            if t == "bool" {
                params = vec!["u32"]; ret = "u32";
                let _ = writeln!(text, "static {st}: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new({});\n\npub fn {name}(value: u32) -> u32 {{\n    use std::sync::atomic::Ordering;\n    if {st}.swap(value & 1 == 0, Ordering::{}) {{\n        return value / 2;\n    }}\n    {st}.store(value & 6 != 2, Ordering::{});\n    {st}.load(Ordering::{}) as u32\n}}\n", r.pct(50), o(r), r.pick(&["Relaxed", "Release", "SeqCst"]), r.pick(&["Relaxed", "Acquire", "SeqCst"]));
            } else {
                params = vec![t]; ret = t;
                let op = r.pick(&["fetch_add", "fetch_add", "fetch_add", "fetch_sub", "fetch_or", "fetch_and", "fetch_xor", "fetch_max", "fetch_min", "swap"]);
                let _ = write!(text, "static {st}: std::sync::atomic::{a} = std::sync::atomic::{a}::new({});\n\npub fn {name}(value: {t}) -> {t} {{\n    use std::sync::atomic::Ordering;\n", r.below(100));
                let (x, l) = (o(r), r.pick(&["Relaxed", "Acquire", "SeqCst"]));
                let _ = match r.below(3) {
                    0 => writeln!(text, "    {st}.{op}(value, Ordering::{x}) ^ value\n}}\n"),
                    1 => writeln!(text, "    let old = {st}.{op}(value, Ordering::{x});\n    if old > {st}.load(Ordering::{l}) {{\n        {st}.store(old / 2, Ordering::Release);\n    }}\n    old\n}}\n"),
                    _ => writeln!(text, "    let mut seen = {st}.load(Ordering::{l});\n    while let std::result::Result::Err(now) = {st}.compare_exchange(seen, seen / 2 + value / 2, Ordering::{x}, Ordering::Relaxed) {{\n        seen = now;\n    }}\n    seen\n}}\n"),
                };
            }
        }
        _ => {
            let st = name.to_uppercase();
            let n = r.range(3, 12) as usize;
            let mut g = G { r, vars: vec![], n: 0, ints: true };
            let vs: Vec<String> = (0..n).map(|_| { let l = g.lit(f, false); if g.r.pct(15) { format!("-{l}") } else { l } }).collect();
            let (bias, last) = (g.lit(f, false), g.lit(f, false));
            let _ = writeln!(text, "pub const {st}_BIAS: {f} = {bias} / 3.0 + {f}::EPSILON;\npub static {st}: [{f}; {n}] = [{}];\n\npub fn {name}(index: usize, value: {f}) -> {f} {{\n    let mut sum = {st}_BIAS;\n    for i in 0..{n} {{\n        sum += {st}[(i + index % {n}) % {n}] * value;\n    }}\n    match index {{\n        0 => sum,\n        1..=3 => sum * {last},\n        _ => sum - value,\n    }}\n}}\n", vs.join(", "));
            params = vec!["usize", f]; ret = f;
        }
    }
    Item { text: text.replace("{\n\n", "{\n"), name, params, ret }
}

fn call(i: &Item, args: &[String]) -> String {
    let a: Vec<String> = i.params.iter().zip(args).map(|(t, a)| if *t == "u64" { a.clone() } else if float(t) { format!("({a} >> 40) as {t} / 256.0") } else if *t == "usize" { format!("({a} as u32) as usize") } else { format!("{a} as {t}") }).collect();
    let c = format!("{}({})", i.name, a.join(", "));
    if i.ret == "u64" { c } else { format!("{c} as u64") }
}

/// Fns only of these kinds, called from `check(seed)`, `weights` as `REAL`.
pub fn module(r: &mut Rng, lines: usize, weights: &[f64; KINDS], trace: bool) -> String {
    let (mut taken, mut n) = (std::collections::HashSet::<String>::new(), 0);
    let mut fresh = |r: &mut Rng, ty: bool| { let s = if ty { names::type_name(r) } else { names::fn_name(r) }; n += 1; let s = s.to_string(); if ["check", "print_hex", "mix", "hide", "stop", "putchar", "exit"].contains(&&*s) || !taken.insert(s.to_lowercase()) { format!("{s}{}{n}", if ty { "" } else { "_" }) } else { s } };
    let (mut out, mut body, mut have) = (String::new(), String::new(), 0);
    while have < lines {
        let k = r.weighted(weights);
        let i = item(r, k, &mut fresh);
        for _ in 0..1 + r.below(3) {
            let a: Vec<String> = i.params.iter().map(|_| match r.below(4) { 0 => "acc".into(), 1 => format!("seed.wrapping_mul({})", r.next() | 1), 2 => r.below(100).to_string(), _ => format!("(acc >> {})", r.range(1, 63)) }).map(|s: String| if s.bytes().all(|c| c.is_ascii_digit()) { s + "u64" } else { s }).collect();
            let _ = writeln!(body, "    acc = {}mix(acc, {});", if trace { "super::" } else { "" }, call(&i, &a));
            if trace && r.pct(20) { body += "    super::print_hex(acc);\n"; }
            have += 1;
        }
        have += i.text.lines().filter(|l| !l.trim().is_empty()).count();
        out += &i.text;
    }
    format!("{out}pub fn check(seed: u64) -> u64 {{\n    let mut acc = seed;\n{body}    acc\n}}\n")
}

/// Everything in modules of about 300 lines.
pub fn program(seed: u64, lines: usize) -> String {
    let mut r = Rng::stream(seed, 0x6e75);
    let mut out = format!("// Generated by minigen: --profile numbers --seed {seed} --lines {lines}\n{}", emit::SUPPORT);
    let k = (lines / 300).max(1);
    for i in 0..k { let _ = writeln!(out, "\npub mod part{i} {{\n{}}}", module(&mut r, lines / k, &REAL, true)); }
    out += "\nfn main() {\n    let seed = hide(1);\n";
    for i in 0..k { let _ = writeln!(out, "    print_hex(part{i}::check(seed));"); }
    out + "}\n"
}
