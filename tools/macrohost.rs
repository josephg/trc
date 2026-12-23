//! macrohost FILE | --list FILE : lets derust use macro crates that rustc compiled (`.so`, `.dylib`). For tests only: derust never needs it, and it works only with files made by the very rustc
//! that compiled it, as the interface inside is not stable. With `--list` it prints what macros there are, otherwise it answers calls as a macro crate with our `proc_macro` does.
//!     RUSTC_BOOTSTRAP=1 HOST_RUSTC="$(rustc -V)" rustc -O --edition 2021 tools/macrohost.rs -o macrohost; DERUST_MACRO_HOST=$PWD/macrohost derust ..
#![feature(proc_macro_internals, proc_macro_diagnostic)]
#![allow(internal_features)]
extern crate proc_macro;
#[path = "../core/src/lib/proc_macro.rs"]
#[allow(dead_code, unused_macros, unused_imports)]
mod ours;
use ours::{Run, TokenStream as Ts, TokenTree as Tt};
use proc_macro::bridge::{self, client::Client, server, DelimSpan, Diagnostic, ExpnGlobals, LitKind, TokenTree};
use std::ops::{Bound, Range};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Sp(u32);
impl From<ours::Span> for Sp { fn from(s: ours::Span) -> Sp { Sp(s.0) } }
impl Sp { fn o(self) -> ours::Span { ours::Span(self.0) } }
struct Host { saved: Vec<Sp> }
type Tree = TokenTree<Ts, Sp, u32>;
type Lit = bridge::Literal<Sp, u32>;

/// The kind of a literal, its text without quotes and the like, its suffix.
fn split(t: &str) -> (LitKind, &str, &str) {
    let b = t.as_bytes();
    let q = b.iter().position(|c| matches!(c, b'"' | b'\'')).filter(|i| b[..*i].iter().all(|c| c.is_ascii_alphabetic() || *c == b'#'));
    if let Some(q) = q {
        let n = b[..q].iter().filter(|c| **c == b'#').count();
        let raw = b[..q].contains(&b'r');
        let end = b.iter().rposition(|c| *c == b[q]).unwrap();
        let k = match (b[0], raw, b[q]) { (b'b', true, _) => LitKind::ByteStrRaw(n as u8), (b'b', _, b'"') => LitKind::ByteStr, (b'b', ..) => LitKind::Byte, (b'c', true, _) => LitKind::CStrRaw(n as u8), (b'c', ..) => LitKind::CStr, (_, true, _) => LitKind::StrRaw(n as u8), (_, _, b'"') => LitKind::Str, _ => LitKind::Char };
        return (k, &t[q + 1..end], &t[end + 1 + n..]);
    }
    let s = b.starts_with(b"-") as usize;
    let run = |mut i: usize, f: fn(&u8) -> bool| { while b.get(i).is_some_and(|c| *c == b'_' || f(c)) { i += 1; } i };
    let mut k = LitKind::Integer;
    let e = match b.get(s + 1).filter(|_| b[s] == b'0') {
        Some(b'x') => run(s + 2, u8::is_ascii_hexdigit), Some(b'b' | b'o') => run(s + 2, u8::is_ascii_digit),
        _ => {
            let mut e = run(s, u8::is_ascii_digit);
            if b.get(e) == Some(&b'.') { k = LitKind::Float; e = run(e + 1, u8::is_ascii_digit); }
            if matches!(b.get(e), Some(b'e' | b'E')) {
                let d = e + 1 + matches!(b.get(e + 1), Some(b'+' | b'-')) as usize;
                let x = run(d, u8::is_ascii_digit);
                if b[d..x].iter().any(u8::is_ascii_digit) { k = LitKind::Float; e = x; }
            }
            e
        }
    };
    (k, &t[..e], &t[e..])
}
fn lit(l: &ours::Literal) -> Lit { let t = ours::text(l.t); let (kind, s, x) = split(&t); Lit { kind, symbol: ours::number(s), suffix: (!x.is_empty()).then(|| ours::number(x)), span: l.s.into() } }
fn theirs(t: Tt) -> Tree {
    match t {
        Tt::Group(g) => { let (open, close) = (g.open.into(), g.close.into()); TokenTree::Group(bridge::Group { delimiter: match g.d { ours::Delimiter::Parenthesis => proc_macro::Delimiter::Parenthesis, ours::Delimiter::Brace => proc_macro::Delimiter::Brace, ours::Delimiter::Bracket => proc_macro::Delimiter::Bracket, ours::Delimiter::None => proc_macro::Delimiter::None }, stream: (!g.s.is_empty()).then_some(g.s), span: DelimSpan { open, close, entire: open } }) }
        Tt::Ident(i) => TokenTree::Ident(bridge::Ident { sym: i.t, is_raw: i.raw, span: i.s.into() }),
        Tt::Punct(p) => TokenTree::Punct(bridge::Punct { ch: p.as_char() as u8, joint: p.spacing() == ours::Spacing::Joint, span: p.span().into() }),
        Tt::Literal(l) => TokenTree::Literal(lit(&l)),
    }
}
fn back(t: Tree) -> Tt {
    match t {
        TokenTree::Group(g) => Tt::Group(ours::Group { d: match g.delimiter { proc_macro::Delimiter::Parenthesis => ours::Delimiter::Parenthesis, proc_macro::Delimiter::Brace => ours::Delimiter::Brace, proc_macro::Delimiter::Bracket => ours::Delimiter::Bracket, proc_macro::Delimiter::None => ours::Delimiter::None }, s: g.stream.unwrap_or_default(), open: g.span.open.o(), close: g.span.close.o() }),
        TokenTree::Ident(i) => Tt::Ident(ours::Ident { t: i.sym, raw: i.is_raw, s: i.span.o() }),
        TokenTree::Punct(p) => { let mut r = ours::Punct::new(p.ch as char, if p.joint { ours::Spacing::Joint } else { ours::Spacing::Alone }); r.set_span(p.span.o()); Tt::Punct(r) }
        TokenTree::Literal(l) => {
            let (s, x) = (ours::text(l.symbol), l.suffix.map(ours::text).unwrap_or_default());
            let raw = |p: &str, n: u8| { let h = "#".repeat(n as usize); format!("{p}r{h}\"{s}\"{h}{x}") };
            let t = match l.kind { LitKind::Byte => format!("b'{s}'{x}"), LitKind::Char => format!("'{s}'{x}"), LitKind::Str => format!("\"{s}\"{x}"), LitKind::ByteStr => format!("b\"{s}\"{x}"), LitKind::CStr => format!("c\"{s}\"{x}"),
                LitKind::StrRaw(n) => raw("", n), LitKind::ByteStrRaw(n) => raw("b", n), LitKind::CStrRaw(n) => raw("c", n), LitKind::Integer | LitKind::Float | LitKind::ErrWithGuar => format!("{s}{x}") };
            Tt::Literal(ours::Literal { t: ours::number(&t), s: l.span.o() })
        }
    }
}
impl server::Server for Host {
    type TokenStream = Ts; type Span = Sp; type Symbol = u32;
    fn globals(&mut self) -> ExpnGlobals<Sp> { ExpnGlobals { def_site: ours::Span::def_site().into(), call_site: ours::Span::call_site().into(), mixed_site: ours::Span::mixed_site().into() } }
    fn intern_symbol(t: &str) -> u32 { ours::number(t) }
    fn with_symbol_string(s: &u32, f: impl FnOnce(&str)) { f(&ours::text(*s)) }
    fn track_env_var(&mut self, _: &str, _: Option<&str>) {}
    fn track_path(&mut self, _: &str) {}
    fn literal_from_str(&mut self, s: &str) -> Result<Lit, String> { s.parse::<ours::Literal>().map(|l| lit(&l)).map_err(|e| e.to_string()) }
    fn emit_diagnostic(&mut self, d: Diagnostic<Sp>) { if matches!(d.level, proc_macro::Level::Error) { panic!("{}", d.message) } eprintln!("{}", d.message); }
    fn ts_drop(&mut self, _: Ts) {}
    fn ts_clone(&mut self, s: &Ts) -> Ts { s.clone() }
    fn ts_is_empty(&mut self, s: &Ts) -> bool { s.is_empty() }
    fn ts_expand_expr(&mut self, _: &Ts) -> Result<Ts, ()> { Err(()) }
    fn ts_from_str(&mut self, s: &str) -> Result<Ts, String> { s.parse::<Ts>().map_err(|e| e.to_string()) }
    fn ts_to_string(&mut self, s: &Ts) -> String { s.to_string() }
    fn ts_from_token_tree(&mut self, t: Tree) -> Ts { back(t).into() }
    fn ts_concat_trees(&mut self, b: Option<Ts>, l: Vec<Tree>) -> Ts { let mut r = b.unwrap_or_default(); r.extend(l.into_iter().map(back)); r }
    fn ts_concat_streams(&mut self, b: Option<Ts>, l: Vec<Ts>) -> Ts { let mut r = b.unwrap_or_default(); r.extend(l); r }
    fn ts_into_trees(&mut self, s: Ts) -> Vec<Tree> { s.into_iter().map(theirs).collect() }
    fn span_debug(&mut self, s: Sp) -> String { format!("{:?}", s.o()) }
    fn span_parent(&mut self, _: Sp) -> Option<Sp> { None }
    fn span_source(&mut self, s: Sp) -> Sp { s }
    fn span_byte_range(&mut self, _: Sp) -> Range<usize> { 0..0 }
    fn span_start(&mut self, s: Sp) -> Sp { s.o().start().into() }
    fn span_end(&mut self, s: Sp) -> Sp { s.o().end().into() }
    fn span_line(&mut self, s: Sp) -> usize { s.o().line() }
    fn span_column(&mut self, s: Sp) -> usize { s.o().column() }
    fn span_file(&mut self, s: Sp) -> String { s.o().file() }
    fn span_local_file(&mut self, s: Sp) -> Option<String> { s.o().local_file().map(|p| p.to_string_lossy().into_owned()) }
    fn span_join(&mut self, a: Sp, b: Sp) -> Option<Sp> { a.o().join(b.o()).map(Sp::from) }
    fn span_subspan(&mut self, _: Sp, _: Bound<usize>, _: Bound<usize>) -> Option<Sp> { None }
    fn span_resolved_at(&mut self, s: Sp, a: Sp) -> Sp { s.o().resolved_at(a.o()).into() }
    fn span_source_text(&mut self, s: Sp) -> Option<String> { s.o().source_text() }
    fn span_save_span(&mut self, s: Sp) -> usize { self.saved.push(s); self.saved.len() - 1 }
    fn span_recover_proc_macro_span(&mut self, _: usize) -> Sp { ours::Span::mixed_site().into() }
    fn symbol_normalize_and_validate_ident(&mut self, t: &str) -> Result<u32, ()> { let mut c = t.chars(); if c.next().is_some_and(|c| c == '_' || c.is_alphabetic()) && c.all(|c| c == '_' || c.is_alphanumeric() || !c.is_ascii()) { Ok(ours::number(t)) } else { Err(()) } }
}

fn fail(t: &str) -> ! { eprintln!("macrohost: {t}"); std::process::exit(2) }
fn find(b: &[u8], x: &[u8], from: usize) -> Option<usize> { b[from..].windows(x.len()).position(|w| w == x).map(|i| i + from) }
/// The macros of the crate, in the order of its functions: (0 derive, 1 attribute, 2 call; name; helpers). They are only in the metadata, each as a byte for the kind, the name and the helpers.
fn names(m: &[u8]) -> Vec<(u8, String, Vec<String>)> {
    let text = |p: usize| -> Option<(String, usize)> { let n = *m.get(p)? as usize; let t = m.get(p + 1..p + 1 + n)?; (n > 0 && n < 128 && m.get(p + 1 + n) == Some(&0xc1)).then_some(())?; let t = std::str::from_utf8(t).ok()?; (!t.starts_with(|c: char| c.is_ascii_digit()) && t.chars().all(|c| c == '_' || c.is_alphanumeric())).then(|| (t.to_string(), p + 2 + n)) };
    // What could be one at `p`; 6 and 7 in front: the name of a definition.
    let at = |p: usize| -> Option<(u8, String, Vec<String>)> {
        if m[p] > 2 || p > 0 && matches!(m[p - 1], 6 | 7) { return None; }
        let (n, mut e) = text(p + 1)?;
        let mut h = vec![];
        if m[p] == 0 { let k = *m.get(e)?; e += 1; for _ in 0..k { let (t, x) = text(e)?; h.push(t); e = x; } }
        Some((m[p], n, h))
    };
    // Behind each, perhaps after its attributes, is the head of its definition: in the root, a macro.
    let (mut l, mut p, mut first, mut end) = (vec![], 0, vec![], 0);
    while let Some(e) = find(m, &[1, 0, 7], p) {
        let mut c = (p..e).filter_map(|q| at(q).map(|x| (q, x)));
        if first.is_empty() { first = c.collect(); if let Some(x) = first.first() { l.push(x.clone()); end = e; } } else if let Some(x) = c.next() { l.push(x); end = e; }
        p = e + 3;
    }
    // Behind them is a list: of each the number of its definition and how far it is, the first from the list and the others from the one before. Only there it can be seen where they begin.
    let num = |p: &mut usize| -> Option<usize> { let (mut r, mut s) = (0, 0); loop { let b = *m.get(*p)?; *p += 1; r |= ((b & 127) as usize) << s; s += 7; if b < 128 { return Some(r); } if s > 28 { return None; } } };
    // It follows the last definition: its name and two places.
    let is = |x: usize| (end..end + 200).any(|a| {
        let mut p = a;
        let mut last = None;
        std::iter::once(x).chain(l[1..].iter().map(|y| y.0)).all(|q| { let d = num(&mut p).and_then(|_| num(&mut p)); let ok = d == Some(match last { None => a.wrapping_sub(q), Some(l) => q - l }); last = Some(q); ok })
    });
    let f: Vec<_> = first.into_iter().filter(|x| is(x.0)).collect();
    if let [x] = &f[..] { l[0] = x.clone(); } else if !l.is_empty() { fail(&format!("which is the first macro of {f:?}?")); }
    l.into_iter().map(|x| x.1).collect()
}
extern "C" { fn dlopen(p: *const std::ffi::c_char, f: i32) -> *mut std::ffi::c_void; fn dlsym(h: *mut std::ffi::c_void, n: *const std::ffi::c_char) -> *mut std::ffi::c_void; }
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (list, path) = match &a[..] { [l, p] if l == "--list" => (true, p), [p] => (false, p), _ => fail("[--list] FILE") };
    let b = std::fs::read(path).unwrap_or_else(|e| fail(&format!("{path}: {e}")));
    let Some(d) = find(&b, b"__rustc_proc_macro_decls_", 0) else { fail(&format!("{path} is no crate of macros")) };
    let id = &b[d..d + b[d..].iter().position(|c| *c == 0).unwrap_or(0)];
    // A header with the length, and then the metadata, which begin with the same.
    let head = b"rust\0\0\0";
    let mut at = 0;
    let m = loop {
        let Some(i) = find(&b, head, at) else { fail("no metadata") };
        let n = b.get(i + 8..i + 16).map_or(0, |n| u64::from_le_bytes(n.try_into().unwrap()) as usize);
        if let Some(m) = b.get(i + 16..).and_then(|m| m.get(..n)) { if m.starts_with(head) { break m; } }
        at = i + 1;
    };
    // Another version may lay out everything in another way.
    if find(m, env!("HOST_RUSTC").trim().as_bytes(), 0).is_none() { fail(&format!("{path} was not made by {}", env!("HOST_RUSTC"))); }
    let c = |t: &[u8]| std::ffi::CString::new(t).unwrap();
    let full = std::fs::canonicalize(path).unwrap();
    // SAFETY: the version is the same, so this is what rustc itself does with it.
    let macros: &'static [Client] = unsafe {
        let h = dlopen(c(full.to_string_lossy().as_bytes()).as_ptr(), 2);
        let s = if h.is_null() { h } else { dlsym(h, c(id).as_ptr()) };
        if s.is_null() { fail(&format!("cannot load {path}")) }
        *(s as *const &'static [Client])
    };
    let names = names(m);
    if names.len() != macros.len() { fail(&format!("{path} has {} macros, but these names were found: {names:?}", macros.len())); }
    if list {
        print!("derust proc-macro 1\n");
        for (k, n, h) in names { print!("{} {n}", ["derive", "attribute", "bang"][k as usize]); for h in h { print!(" {h}"); } println!(); }
        return;
    }
    let l: Vec<(&str, Run)> = names.iter().zip(macros).map(|((k, n, _), c)| (&**n, { let (k, c) = (*k, *c); Run::Any(Box::new(move |a, b| {
        let h = Host { saved: vec![] };
        let r = if k == 1 { c.run2(&server::SAME_THREAD, h, a, b, false) } else { c.run1(&server::SAME_THREAD, h, b, false) };
        r.unwrap_or_else(|e| match e.into_string() { Some(t) => panic!("{t}"), None => std::panic::panic_any(()) })
    })) })).collect();
    ours::run(&l)
}
