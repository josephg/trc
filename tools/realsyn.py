#!/usr/bin/env python3
"""realsyn.py COMPILER [--target T] [--keep DIR] : proc-macro2, quote and syn (all of it) as ordinary libraries, by derust and by rustc.

The crates come from the local cargo registry, the newest versions there that fit together; nothing of them is kept in the repository. A program with them reads
every source file of the four crates, prints them again as tokens, and tries some `quote!`, `parse_quote!`, `split_for_impl` and errors. All that it prints
must be the same, byte for byte, with and without -O. proc-macro2 is built without the compiler's `proc_macro`, so its own tokens are used.
What our library does not have yet is replaced by a few lines (STUBS), in the same way for both compilers, and is listed. The times are those of one run each.
"""
import glob, os, re, resource, shutil, subprocess, sys, tempfile, time
import rustversion  # rustc of the version that we follow
STUBS = { # name: what it becomes, the text, in which crates
    'std::error::Error': ('crate::stubs::Error', '''pub trait Error: core::fmt::Debug + core::fmt::Display { fn source(&self) -> Option<&(dyn Error + 'static)> { None } fn description(&self) -> &str { "" } fn cause(&self) -> Option<&dyn Error> { None } }''', 'proc-macro2 syn'),
    'std::sync::Once': ('crate::stubs::Once', '''pub struct Once(core::sync::atomic::AtomicBool); impl Once { pub const fn new() -> Once { Once(core::sync::atomic::AtomicBool::new(false)) }
        pub fn call_once<F: FnOnce()>(&self, f: F) { if !self.0.swap(true, core::sync::atomic::Ordering::SeqCst) { f() } } }''', 'proc-macro2'),
    'std::thread::ThreadId': (None, '''#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct ThreadId(u32); pub struct Thread; impl Thread { pub fn id(&self) -> ThreadId { ThreadId(1) } } pub fn current() -> Thread { Thread }''', 'syn'),
    'alloc::ffi::CString': ('crate::stubs::CString', '''pub struct CString(alloc::vec::Vec<u8>); impl CString { pub fn as_c_str(&self) -> &core::ffi::CStr { core::ffi::CStr::from_bytes_with_nul(&self.0).unwrap() }
        pub fn new<T: Into<alloc::vec::Vec<u8>>>(t: T) -> Result<CString, ()> { let mut v = t.into(); if v.contains(&0) { return Err(()); } v.push(0); Ok(CString(v)) } }
        impl core::ops::Deref for CString { type Target = core::ffi::CStr; fn deref(&self) -> &core::ffi::CStr { self.as_c_str() } }''', 'quote syn'),
    'alloc::collections::btree_set': ('crate::stubs::btree_set', '''pub mod btree_set { pub struct BTreeSet<T>(alloc::vec::Vec<T>); impl<T> BTreeSet<T> { pub fn iter(&self) -> Iter<'_, T> { self.0.iter() } } pub type Iter<'a, T> = core::slice::Iter<'a, T>; }''', 'quote')}
MAIN = r'''use quote::{format_ident, quote, ToTokens}; use syn::{parse_quote, spanned::Spanned, Data, DeriveInput, Expr, File, Item};
fn show(name: &str, text: &str) {
    match syn::parse_file(text) {
        Ok(f) => {
            let (mut fns, mut types, mut impls, mut other) = (0, 0, 0, 0);
            for i in &f.items { match i { Item::Fn(_) => fns += 1, Item::Struct(_) | Item::Enum(_) => types += 1, Item::Impl(x) => impls += x.items.len(), _ => other += 1 } }
            println!("{name}: {fns} {types} {impls} {other} {}", f.to_token_stream());
        }
        Err(e) => println!("{name}: {e}"),
    }
}
fn main() {
    for (name, text) in FILES { show(name, text); }
    let d: DeriveInput = parse_quote! { #[derive(Clone)] #[repr(C)] struct S<'a, T: 'a + Copy, const N: usize> where T: Default { x: &'a [T; N], y: Vec<u8>, r#type: u8 } };
    let (i, t, w) = d.generics.split_for_impl(); let n = &d.ident; let new = format_ident!("make_{}_{}", n, 7u8);
    if let Data::Struct(s) = &d.data {
        let (f, ty): (Vec<_>, Vec<_>) = s.fields.iter().map(|f| (f.ident.clone().unwrap(), &f.ty)).unzip(); let k = 0..f.len();
        println!("{}", quote! { impl #i Foo for #n #t #w { fn #new(#(#f: #ty),*) -> Self { #(let _ = #k;)* Self { #(#f),* } } } });
        for (a, f) in d.attrs.iter().zip(&s.fields) { println!("{} {:?}", a.path().to_token_stream(), f.span()); }
    }
    for e in ["1 + 2 * 3 - -4", "a.b(c)?.d::<u8>[1..=2]", "|x: u8| -> u8 { x }", "if let Some(x) = y && z { 1.5e3 } else { b'a' }", "\"a\\n\\u{e9}\" as &str", "c\"x\\x01\"", "1 +", "let", "a b", "0xffu8 << 3", "match x { 1 | 2 if y => {} _ => return }"] {
        match syn::parse_str::<Expr>(e) { Ok(x) => println!("{e} => {}", x.to_token_stream()), Err(x) => println!("{e} => error: {x}") }
    }
    for l in ["1_000i64", "1.0f32", "'\\''", "r#\"a\"b\"#", "b\"\\xff\"", "true"] {
        match syn::parse_str::<syn::Lit>(l).unwrap() { syn::Lit::Int(x) => println!("{} {}", x.base10_digits(), x.suffix()), syn::Lit::Float(x) => println!("{} {}", x.base10_digits(), x.suffix()), syn::Lit::Char(x) => println!("{:?}", x.value()),
            syn::Lit::Str(x) => println!("{:?}", x.value()), syn::Lit::ByteStr(x) => println!("{:?}", x.value()), x => println!("{}", x.to_token_stream()) }
    }
    println!("{:?}", syn::parse_str::<File>("fn a( { }").err().map(|e| e.to_string()));
}
'''
a = sys.argv[1:]
def opt(n):
    if n not in a: return None
    i = a.index(n); v = a[i + 1]; del a[i:i + 2]; return v
target, keep = opt('--target'), opt('--keep')
if len(a) != 1: sys.exit(__doc__)
cc = os.path.abspath(a[0]); T = keep or tempfile.mkdtemp(); os.makedirs(T, exist_ok=True)
limit = lambda: resource.setrlimit(resource.RLIMIT_CPU, (120, 120))
def run(c, **k): return subprocess.run(c, capture_output=True, text=True, timeout=300, preexec_fn=limit, cwd=T, **k)
def newest(name, major):
    l = [d for r in glob.glob(os.path.join(os.environ.get('CARGO_HOME', os.path.expanduser('~/.cargo')), 'registry/src/*')) for d in glob.glob(f'{r}/{name}-{major}.*') if re.fullmatch(r'[\d.]+', d.rsplit('-', 1)[1])]
    if not l: sys.exit(f'{name} {major} is not in the local registry: cargo fetch something that uses it')
    return max(l, key=lambda d: [int(x) for x in d.rsplit('-', 1)[1].split('.')])
CRATES = [('unicode-ident', 1, '', ''), ('proc-macro2', 1, '', 'unicode_ident'), ('quote', 1, '', 'proc_macro2'), ('syn', 2, 'derive parsing printing clone-impls full', 'unicode_ident proc_macro2 quote')]
lacks = []
for n in STUBS:
    open(f'{T}/probe.rs', 'w').write(f'extern crate alloc;\n#[allow(unused_imports)] use {n} as _x;\n')
    if run([cc, '--crate-type', 'lib', '--edition', '2021', 'probe.rs', '-o', 'probe.rlib']).returncode: lacks.append(n)
files, dirs = [], {}
for n, major, _, _ in CRATES:
    d = newest(n, major); dirs[n] = f'{T}/{os.path.basename(d)}'; shutil.rmtree(dirs[n], ignore_errors=True); shutil.copytree(d + '/src', dirs[n])
    for f in sorted(glob.glob(dirs[n] + '/**/*.rs', recursive=True)):
        shutil.copy(f, f[:-3] + '.txt'); files.append((os.path.relpath(f, T), f[:-3] + '.txt')) # the text as it is, without stubs
        s = open(f).read()
        for l in lacks:
            to, _, where = STUBS[l]
            if n not in where.split(): continue
            s = s.replace('use std::thread::{self, ThreadId};', 'use crate::stubs::{self as thread, ThreadId};') if to is None else re.sub(r'\b' + l + r'\b', to, s)
        if f.endswith('/src/lib.rs') or f == dirs[n] + '/lib.rs': s += '\n#[doc(hidden)] #[allow(warnings)] mod stubs { ' + ' '.join(STUBS[l][1] for l in lacks if n in STUBS[l][2].split()) + ' }\n'
        open(f, 'w').write(s)
open(f'{T}/main.rs', 'w').write(MAIN + 'const FILES: &[(&str, &str)] = &[' + ', '.join(f'("{n}", include_str!("{p}"))' for n, p in files) + '];\n')
print('versions:', ' '.join(os.path.basename(dirs[c[0]]) for c in CRATES)); print('replaced, for lack of it here:', ' '.join(lacks) or 'nothing')
def build(who, compiler, flags):
    out, times = f'{T}/{who}', []; os.makedirs(out, exist_ok=True)
    ext = lambda deps: [x for d in deps.split() for x in ('--extern', f'{d}={out}/lib{d}.rlib')]
    for n, _, feats, deps in CRATES + [('main', 0, '', 'unicode_ident proc_macro2 quote syn')]:
        m = n.replace('-', '_'); t = time.time()
        r = run([compiler, *flags, '--edition', '2021', *ext(deps), *(['-L', out] if deps else []), *(x for f in feats.split() for x in ('--cfg', f'feature="{f}"')), *(['main.rs', '-o', f'{out}/main'] if n == 'main' else ['--crate-type', 'rlib', '--crate-name', m, f'{dirs[n]}/lib.rs', '-o', f'{out}/lib{m}.rlib'])])
        times.append((m, time.time() - t))
        if r.returncode: print(f'BAD {who}: {n} does not compile\n' + r.stderr[:1500]); return None, times
    r = run(['wasmtime', f'{out}/main'] if target and 'wasm' in target else [f'{out}/main'])
    if r.returncode: print(f'BAD {who}: ends with {r.returncode}\n' + r.stderr[:500])
    return (r.returncode, r.stdout), times
cross = ['--target', target] if target else []
bad = 0; want, t0 = build('rustc', 'rustc', ['--cap-lints', 'allow'])
got = [('derust', *build('derust', cc, cross)), ('derust-O', *build('derust-O', cc, ['-O', *cross]))]
if want is None or want[0]: sys.exit(1)
for n, t in [('rustc', t0)] + [(n, t) for n, _, t in got]: print(f'{n:9}', '  '.join(f'{m} {x * 1000:.0f} ms' for m, x in t))
for n, g, _ in got:
    if g == want: print(f'{n}: the same output, {len(want[1])} bytes, {len(files)} files')
    else:
        bad = 1
        if g: k = next((i for i, (x, y) in enumerate(zip(g[1], want[1])) if x != y), min(len(g[1]), len(want[1]))); print(f'BAD {n}: differs at byte {k} of {len(want[1])}: {g[1][max(0, k - 60):k + 60]!r}, rustc: {want[1][max(0, k - 60):k + 60]!r}')
if not keep: shutil.rmtree(T)
sys.exit(bad)
