//! `macros CRATE_DIR..`: how a set of crates uses macros, by syntax alone, per 1000 code lines.
//! Same files and exclusions as `measure` (SPEC 13.1); nothing is expanded. A macro is *local* if the crate defines one of that
//! name. Calls written inside the arguments of other calls count as `nested`, those in bodies of `macro_rules!` not at all.
//! The size of expansions comes from rustc: `macrostats.py`. `PER=1` adds one line per crate.
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path as P, PathBuf};
use syn::{visit::{self, Visit}, *};

const ASSERT: &str = "assert assert_eq assert_ne debug_assert debug_assert_eq debug_assert_ne";
const PANIC: &str = "panic unreachable todo unimplemented";
const FORMAT: &str = "format write writeln print println eprint eprintln format_args trace debug info warn error log event span bail ensure anyhow polars_bail polars_ensure polars_err plan_err internal_err exec_err not_impl_err";
const OTHER_STD: &str = "cfg line column file module_path concat stringify env option_env include include_str include_bytes compile_error thread_local dbg addr_of addr_of_mut ready pin global_asm asm is_x86_feature_detected";
const SPECS: [&str; 15] = ["block", "expr", "expr_2021", "ident", "item", "lifetime", "literal", "meta", "pat", "pat_param", "path", "stmt", "tt", "ty", "vis"];

fn attrs(i: &Item) -> &[Attribute] {
    match i { Item::Mod(m) => &m.attrs, Item::Fn(m) => &m.attrs, Item::Impl(m) => &m.attrs, Item::Use(m) => &m.attrs, Item::Macro(m) => &m.attrs, Item::Struct(m) => &m.attrs, _ => &[] }
}
fn is_test(a: &[Attribute]) -> bool {
    a.iter().any(|a| { let t = a.to_token_stream().to_string(); t == "# [test]" || (t.starts_with("# [cfg") && t.contains("test")) })
}
fn strip(v: &mut Vec<Item>) {
    v.retain(|i| !is_test(attrs(i)));
    for i in v { if let Item::Mod(m) = i { if let Some((_, c)) = &mut m.content { strip(c) } } }
}
fn walk(p: &P, v: &mut Vec<PathBuf>) {
    let Ok(d) = std::fs::read_dir(p) else { return };
    for e in d {
        let p = e.unwrap().path();
        let n = p.file_name().unwrap().to_str().unwrap().to_string();
        if p.is_dir() {
            if !["unicode_tables", "tests", "benches", "examples", "target"].contains(&n.as_str()) { walk(&p, v) }
        } else if n.ends_with(".rs") && n != "tests.rs" { v.push(p) }
    }
}
/// Tokens as `measure` counts them (operators of several characters are one, delimiters two), and the lines they are on.
fn toks(ts: TokenStream, l: &mut HashSet<usize>) -> usize {
    let v: Vec<_> = ts.into_iter().collect();
    let (mut n, mut i) = (0, 0);
    while i < v.len() {
        match &v[i] {
            TokenTree::Punct(p) => {
                if p.as_char() == '#' {
                    let j = if matches!(v.get(i + 1), Some(TokenTree::Punct(q)) if q.as_char() == '!') { i + 2 } else { i + 1 };
                    if let Some(TokenTree::Group(g)) = v.get(j) { if g.stream().to_string().starts_with("doc =") { i = j + 1; continue } }
                }
                l.insert(p.span().start().line);
                n += 1;
                let mut s = String::from(p.as_char());
                if s == "'" { i += 2; continue }
                while let (TokenTree::Punct(a), Some(TokenTree::Punct(b))) = (&v[i], v.get(i + 1)) {
                    s.push(b.as_char());
                    let known = ["&&", "||", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "^=", "&=", "|=", "<<", ">>", "->", "=>", "::", "..", "<<=", ">>=", "...", "..="];
                    if a.spacing() != proc_macro2::Spacing::Joint || !known.contains(&s.as_str()) { break }
                    i += 1;
                }
            }
            TokenTree::Group(g) => {
                if g.delimiter() != Delimiter::None { n += 2; l.insert(g.span_open().start().line); l.insert(g.span_close().start().line); }
                n += toks(g.stream(), l);
            }
            t => { n += 1; for x in t.span().start().line..=t.span().end().line { l.insert(x); } }
        }
        i += 1;
    }
    n
}
#[derive(Default)]
struct C {
    c: BTreeMap<String, u64>,
    d: BTreeMap<String, Vec<u32>>,
    names: BTreeMap<String, u64>,
    local: HashMap<String, u32>,
    arg_lines: HashSet<usize>,
    def_lines: HashSet<usize>,
    in_fn: u32,
}
impl C {
    fn a(&mut self, k: &str, n: u64) { *self.c.entry(k.into()).or_default() += n }
    fn i(&mut self, k: &str) { self.a(k, 1) }
    fn p(&mut self, k: &str, n: usize) { self.d.entry(k.into()).or_default().push(n as u32) }
    fn class(&self, n: &str) -> &'static str {
        let is = |s: &str| s.split(' ').any(|x| x == n);
        if self.local.contains_key(n) { "local" } else if is(ASSERT) { "assert" } else if is(PANIC) { "panic" } else if is(FORMAT) { "format, log" }
        else if n == "vec" { "vec" } else if n == "matches" { "matches" } else if is(OTHER_STD) { "other std" } else { "foreign" }
    }
    fn call(&mut self, name: &str, args: TokenStream, d: Delimiter, pos: &str) {
        let k = self.class(name);
        if k == "local" { *self.local.get_mut(name).unwrap() += 1 }
        self.i("calls");
        self.i(&format!("class {k}"));
        self.i(&format!("pos {pos}"));
        self.i(&format!("{k} as {pos}"));
        self.i(match d { Delimiter::Brace => "delim {}", Delimiter::Bracket => "delim []", _ => "delim ()" });
        *self.names.entry(if k == "local" { "(local)".into() } else { name.into() }).or_default() += 1;
        let mut l = HashSet::new();
        let n = toks(args.clone(), &mut l);
        if pos != "nested" { self.a("tokens in arguments", n as u64); self.arg_lines.extend(l); }
        self.p("argument tokens", n);
        self.p(&format!("argument tokens, {k}"), n);
        self.p(&format!("argument tokens, as {pos}"), n);
        self.nested(args);
    }
    fn nested(&mut self, ts: TokenStream) {
        let v: Vec<_> = ts.into_iter().collect();
        let mut i = 0;
        while i < v.len() {
            if let (TokenTree::Ident(n), Some(TokenTree::Punct(p)), Some(TokenTree::Group(g))) = (&v[i], v.get(i + 1), v.get(i + 2)) {
                if p.as_char() == '!' && g.delimiter() != Delimiter::None { self.call(&n.to_string(), g.stream(), g.delimiter(), "nested"); i += 3; continue }
            }
            if let TokenTree::Group(g) = &v[i] { self.nested(g.stream()) }
            i += 1;
        }
    }
    fn mac(&mut self, m: &Macro, pos: &str) {
        let d = match m.delimiter { MacroDelimiter::Brace(_) => Delimiter::Brace, MacroDelimiter::Bracket(_) => Delimiter::Bracket, _ => Delimiter::Parenthesis };
        self.arg_lines.extend(m.path.segments.iter().map(|s| s.ident.span().start().line));
        self.call(&m.path.segments.last().unwrap().ident.to_string(), m.tokens.clone(), d, pos)
    }
    /// Variables and repetitions of a matcher, and how deep they are nested.
    fn matcher(&mut self, ts: TokenStream, depth: usize, out: &mut (usize, usize, usize)) {
        let v: Vec<_> = ts.into_iter().collect();
        for i in 0..v.len() {
            let dollar = i > 0 && matches!(&v[i - 1], TokenTree::Punct(p) if p.as_char() == '$');
            match &v[i] {
                TokenTree::Group(g) if dollar => { out.1 += 1; out.2 = out.2.max(depth + 1); self.matcher(g.stream(), depth + 1, out) }
                TokenTree::Group(g) => self.matcher(g.stream(), depth, out),
                TokenTree::Ident(_) if dollar => {
                    out.0 += 1;
                    if let Some(TokenTree::Ident(s)) = v.get(i + 2) { let s = s.to_string(); if SPECS.contains(&s.as_str()) { self.i(&format!("fragment {s}")) } }
                }
                _ => {}
            }
        }
    }
    fn definition(&mut self, m: &ItemMacro) {
        let name = m.ident.as_ref().unwrap().to_string();
        self.i("macro_rules");
        if self.in_fn > 0 { self.i("macro_rules in fns") }
        if m.attrs.iter().any(|a| a.path().is_ident("macro_export")) { self.i("macro_rules exported") }
        let mut l = HashSet::new();
        let n = toks(m.to_token_stream(), &mut l);
        self.a("tokens in definitions", n as u64);
        self.p("definition lines", l.len());
        self.p("definition tokens", n);
        self.def_lines.extend(l);
        let v: Vec<_> = m.mac.tokens.clone().into_iter().collect();
        let (mut arms, mut i) = (0, 0);
        let (mut rec, mut rep, mut items, mut calls) = (false, 0, false, false);
        while i < v.len() {
            // matcher => body ;
            if let (TokenTree::Group(a), Some(TokenTree::Group(b))) = (&v[i], v.get(i + 3)) {
                arms += 1;
                let mut o = (0, 0, 0);
                self.matcher(a.stream(), 0, &mut o);
                self.p("variables per arm", o.0);
                self.p("repetitions per arm", o.1);
                rep = rep.max(o.2);
                self.p("body tokens per arm", toks(b.stream(), &mut HashSet::new()));
                let s = format!(" {} ", b.stream());
                rec |= s.contains(&format!(" {name} !")) || s.contains(&format!(" {name}!"));
                calls |= s.contains("! (") || s.contains("! {") || s.contains("! [") || s.contains("!(");
                items |= ["impl", "fn", "struct", "enum", "mod", "const", "static", "trait", "type"].iter().any(|k| s.contains(&format!(" {k} ")));
                i += 4;
            }
            i += 1;
        }
        self.p("arms", arms);
        self.i(&format!("macro_rules, repetitions {} deep", rep));
        if rec { self.i("macro_rules, recursive") }
        if items { self.i("macro_rules, makes items") }
        if calls { self.i("macro_rules, body calls macros") }
    }
}
impl<'a> Visit<'a> for C {
    fn visit_attribute(&mut self, _: &'a Attribute) {}
    fn visit_item_macro(&mut self, m: &'a ItemMacro) { if m.ident.is_some() { self.definition(m) } else { self.mac(&m.mac, "item") } }
    fn visit_impl_item_macro(&mut self, m: &'a ImplItemMacro) { self.mac(&m.mac, "impl or trait item") }
    fn visit_trait_item_macro(&mut self, m: &'a TraitItemMacro) { self.mac(&m.mac, "impl or trait item") }
    fn visit_foreign_item_macro(&mut self, m: &'a ForeignItemMacro) { self.mac(&m.mac, "item") }
    fn visit_pat(&mut self, p: &'a Pat) { if let Pat::Macro(m) = p { self.mac(&m.mac, "pattern") } visit::visit_pat(self, p) }
    fn visit_type(&mut self, t: &'a Type) { if let Type::Macro(m) = t { self.mac(&m.mac, "type") } visit::visit_type(self, t) }
    fn visit_block(&mut self, b: &'a Block) {
        for (i, s) in b.stmts.iter().enumerate() {
            if let Stmt::Macro(m) = s {
                let tail = i + 1 == b.stmts.len() && m.semi_token.is_none();
                self.mac(&m.mac, if tail { "tail" } else { "statement" });
            }
        }
        visit::visit_block(self, b)
    }
    fn visit_expr(&mut self, e: &'a Expr) { if let Expr::Macro(m) = e { self.mac(&m.mac, "operand") } visit::visit_expr(self, e) }
    fn visit_item_fn(&mut self, f: &'a ItemFn) { self.in_fn += 1; visit::visit_item_fn(self, f); self.in_fn -= 1 }
    fn visit_impl_item_fn(&mut self, f: &'a ImplItemFn) { self.in_fn += 1; visit::visit_impl_item_fn(self, f); self.in_fn -= 1 }
}
struct Defs<'b>(&'b mut HashMap<String, u32>);
impl<'a> Visit<'a> for Defs<'_> {
    fn visit_item_macro(&mut self, m: &'a ItemMacro) { if let Some(n) = &m.ident { self.0.insert(n.to_string(), 0); } }
}
fn main() { std::thread::Builder::new().stack_size(1 << 30).spawn(run).unwrap().join().unwrap() }
fn run() {
    let per = std::env::var("PER").is_ok();
    let mut t = C::default();
    for d in std::env::args().skip(1) {
        let mut f = vec![];
        walk(&P::new(&d).join("src"), &mut f);
        let before = t.c.clone();
        let mut asts = vec![];
        for p in f {
            let Ok(src) = std::fs::read_to_string(&p) else { continue };
            let Ok(mut a) = parse_file(&src) else { t.i("parse_fail"); continue };
            if src.contains("@generated") { continue }
            strip(&mut a.items);
            if !a.items.is_empty() { asts.push(a) }
        }
        t.local.clear();
        for a in &asts { Defs(&mut t.local).visit_file(a) }
        for a in &asts {
            let mut l = HashSet::new();
            let n = toks(a.to_token_stream(), &mut l);
            t.a("code_lines", l.len() as u64);
            t.a("tokens", n as u64);
            t.arg_lines.clear();
            t.def_lines.clear();
            t.visit_file(a);
            let (x, y) = (t.arg_lines.len(), t.def_lines.len());
            t.a("lines of calls", x as u64);
            t.a("lines of definitions", y as u64);
        }
        for n in t.local.values().copied().collect::<Vec<_>>() { t.p("calls per local macro", n as usize) }
        if per {
            let g = |k: &str| (t.c.get(k).copied().unwrap_or(0) - before.get(k).copied().unwrap_or(0)) as f64;
            let k = g("code_lines") / 1000.0;
            println!("{:34} kloc {k:6.1} | per kloc: calls {:5.1} local {:5.1} item {:4.1} macro_rules {:4.2} | lines of calls {:4.1}% of definitions {:4.1}%", d.rsplit('/').next().unwrap(),
                g("calls") / k, g("class local") / k, g("pos item") / k, g("macro_rules") / k, g("lines of calls") / k / 10.0, g("lines of definitions") / k / 10.0);
        }
    }
    let k = t.c["code_lines"] as f64 / 1000.0;
    println!("{:44} {:>8} {:>9}", "", "count", "per kloc");
    for (n, c) in &t.c { println!("{n:44} {c:8} {:9.3}", *c as f64 / k) }
    println!("\n{:44} {:>7} {:>8}   p10 p25 p50 p75 p90 p95 p99 max", "", "n", "mean");
    for (n, v) in &mut t.d {
        v.sort();
        let q = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
        println!("{n:44} {:7} {:8.2}   {} {} {} {} {} {} {} {}", v.len(), v.iter().map(|&x| x as f64).sum::<f64>() / v.len() as f64, q(0.1), q(0.25), q(0.5), q(0.75), q(0.9), q(0.95), q(0.99), q(1.0));
    }
    let mut v: Vec<_> = t.names.iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("\nper kloc: {}", v.iter().take(45).map(|(n, c)| format!("{n} {:.2}", **c as f64 / k)).collect::<Vec<_>>().join(", "));
}
