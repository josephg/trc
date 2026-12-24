//! macrohost FILE | --list FILE : lets derust use macro crates that rustc compiled (`.so`, `.dylib`). For tests only: derust never needs it, and it works only with files made by the very rustc
//! that compiled it, as the interface inside is not stable. With `--list` it prints what macros there are, otherwise it answers calls as a macro crate with our `proc_macro` does.
//!     RUSTC_BOOTSTRAP=1 HOST_RUSTC="$(rustc -V)" rustc -O --edition 2021 tools/macrohost.rs -o macrohost; DERUST_MACRO_HOST=$PWD/macrohost derust ..
#![feature(proc_macro_internals, proc_macro_diagnostic)]
#![allow(internal_features)]
extern crate proc_macro;
#[path = "../core/src/lib/proc_macro.rs"]
#[allow(dead_code, unused_macros, unused_imports)]
mod ours;
include!("../core/src/lib/pm_server.rs");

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
    let l: Vec<(&str, Run)> = names.iter().zip(macros).map(|((k, n, _), c)| (&**n, call(*k, *c))).collect();
    ours::run(&l)
}
