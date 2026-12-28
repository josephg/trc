#!/usr/bin/env python3
"""featstress.py OUTDIR [-n FACTOR | --grow COMPILER] [FEATURE..] : one program per feature that uses it far more than real code does, so that a slow one shows.
Each is a few items that use the feature, again and again with other names and numbers, called from main, which prints one number. `plain` has no feature
at all and is the measure for the others: compare ns per token (`--time` of the compiler). -n multiplies the number of copies (default 1: 10 to 40 ms at -j 1).
--grow COMPILER: compiles each at 1/4, 1/2, 1 and 2 times that number and says how much the time (ms, -j 1, best of 3) grows per doubling: 2 is fine, `<<<` marks what is over 2.3.
`let_chains` needs --edition 2024, `async_*` 2021. Later: HashMap (when the compiler has it)."""
import os, re, subprocess, sys
os.environ['RUSTC_BOOTSTRAP'] = '1'  # some of the programs need a feature
# name: (copies, text). In the text @ is the number of the copy (but ` @ ` is itself), #1 to #9 numbers that differ from copy to copy; each has `fn f@(x: u64) -> u64`.
F = {
'plain': (4000, '''
pub struct A@ { a: u64, b: u32 }
impl A@ { fn get(&self, k: u64) -> u64 { if k > #1 { self.a ^ k } else { self.a.wrapping_add(self.b as u64) } } }
fn f@(x: u64) -> u64 {
    let v = A@ { a: x ^ #2, b: #3 };
    let mut n = v.get(x);
    let mut i = 0;
    while i < 3 { n = n.wrapping_mul(#4) ^ v.get(i); i += 1; }
    n
}'''),
'operators': (2500, '''
#[derive(Clone, Copy)] pub struct A@(u64);
impl std::ops::Add for A@ { type Output = A@; fn add(self, o: A@) -> A@ { A@(self.0.wrapping_add(o.0)) } }
impl std::ops::Mul<u64> for A@ { type Output = A@; fn mul(self, o: u64) -> A@ { A@(self.0.wrapping_mul(o)) } }
impl std::ops::BitXorAssign for A@ { fn bitxor_assign(&mut self, o: A@) { self.0 ^= o.0 } }
impl std::ops::Neg for A@ { type Output = A@; fn neg(self) -> A@ { A@(!self.0) } }
fn f@(x: u64) -> u64 {
    let (a, b) = (A@(x), A@(#1));
    let mut c = a + b * #2 + -a * #3 + b;
    c ^= a + b + a * #4;
    c ^= -c + a;
    (c + a + b).0
}'''),
'for_loops': (3000, '''
fn f@(x: u64) -> u64 {
    let a = [x, #1, #2, #3];
    let mut n = 0u64;
    for v in &a { n ^= v; }
    for v in a.iter() { n = n.wrapping_mul(31) ^ v; }
    for (i, v) in a.iter().enumerate() { n ^= v >> i; }
    for i in 0..#4u64 % 7 { n = n.rotate_left(i as u32); }
    for i in (1..=3u64).rev() { n ^= i; }
    for v in a { n = n.wrapping_add(v); }
    n
}'''),
'adapters': (1500, '''
fn f@(x: u64) -> u64 {
    let a = [x, #1, #2, #3];
    let n = a.iter().map(|v| v ^ #4).filter(|v| v % 3 != 1).fold(0u64, |s, v| s.wrapping_mul(7) ^ v);
    let m = a.iter().zip(a.iter().rev()).map(|(p, q)| p & q).max().unwrap_or(#5);
    let k = a.iter().copied().enumerate().skip(1).take(2).filter_map(|(i, v)| if i as u64 != x { Some(v >> i) } else { None }).count();
    if a.iter().any(|v| *v == #6) || a.iter().all(|v| *v > n) { return m; }
    n ^ m ^ k as u64
}'''),
'question_mark': (2500, '''
pub enum E@ { A, B(u64) }
pub enum D@ { X(E@), Y }
impl From<E@> for D@ { fn from(e: E@) -> D@ { D@::X(e) } }
fn g@(x: u64) -> Result<u64, E@> { if x == #1 { Err(E@::A) } else if x % 97 == 5 { Err(E@::B(x)) } else { Ok(x ^ #2) } }
fn h@(x: u64) -> Result<u64, D@> { let a = g@(x)?; let b = g@(a ^ #3)?; if b == 7 { return Err(D@::Y); } Ok(g@(b)? ^ g@(a)? ^ g@(g@(x)?)?) }
fn o@(x: u64) -> Option<u64> { let a = x.checked_sub(#4)?; let b = a.checked_mul(3)?; Some(a.checked_add(b)? ^ b) }
fn f@(x: u64) -> u64 { match h@(x) { Ok(v) => v ^ o@(x).unwrap_or(1), Err(D@::X(E@::B(v))) => v, Err(_) => #5 } }'''),
'option_methods': (1500, '''
fn f@(x: u64) -> u64 {
    let a = if x > #1 { Some(x) } else { None };
    let b = a.map(|v| v ^ #2).filter(|v| v % 5 != 0).unwrap_or(#3);
    let c = a.and_then(|v| v.checked_add(b)).or_else(|| Some(#4)).unwrap_or_default();
    let d: Result<u64, u32> = a.ok_or(#5u32 as u32);
    let e = d.map(|v| v / 2).map_err(|e| e as u64 + 1).unwrap_or_else(|e| e);
    b ^ c ^ e ^ a.map_or(0, |v| v >> 3) ^ a.is_some_and(|v| v > 9) as u64
}'''),
'derive_copy_eq': (3000, '''
#[derive(Clone, Copy, PartialEq, Eq)] pub struct A@ { a: u64, b: u32, c: (u8, bool) }
#[derive(Clone, Copy, PartialEq, Eq)] pub enum B@ { X, Y(A@), Z { p: u16, q: u64 } }
fn f@(x: u64) -> u64 {
    let a = A@ { a: x, b: #1, c: (3, x > 5) };
    let b = [B@::X, B@::Y(a), B@::Z { p: 1, q: x }];
    (b[1] == B@::Y(a.clone())) as u64 + (b[2] != b[0]) as u64 * #2
}'''),
'derive_ord_hash': (1500, '''
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)] pub struct A@ { a: u64, b: u32, c: (u8, bool), d: Option<u16> }
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)] pub enum B@ { #[default] X, Y(A@), Z { p: u16, q: u64 } }
fn f@(x: u64) -> u64 {
    let a = B@::Y(A@ { a: x, b: #1, ..A@::default() });
    let b = B@::Z { p: 7, q: #2 };
    let mut h = Sum(#3);
    std::hash::Hash::hash(&a, &mut h);
    (a < b) as u64 ^ (a.cmp(&b) as i8 as u64) ^ h.0 ^ (B@::default() == b) as u64
}'''),
'impl_trait_arg': (2500, '''
trait T@ { fn t(&self, n: u64) -> u64; }
impl T@ for u64 { fn t(&self, n: u64) -> u64 { self ^ n } }
impl T@ for (u32, u32) { fn t(&self, n: u64) -> u64 { self.0 as u64 * n % 1001 } }
fn g@(a: impl T@, b: &impl T@) -> u64 { a.t(#1) ^ b.t(#2) }
fn f@(x: u64) -> u64 { g@(x, &(#3u32, 4)) ^ g@((1, #4), &x) ^ g@(x, &x) }'''),
'impl_trait_result': (2000, '''
fn g@(x: u64) -> impl Fn(u64) -> u64 { move |v| v ^ x.rotate_left(#1 % 64) }
fn h@(n: u64) -> impl Iterator<Item = u64> + Clone { (0..n % 5).map(move |v| v * 3 ^ n) }
fn f@(x: u64) -> u64 { let k = g@(x); let mut n = k(#2) ^ k(#3); for v in h@(x) { n ^= k(v); } for v in h@(#4) { n = n.wrapping_add(v); } n }'''),
'dyn_calls': (2500, '''
trait T@ { fn a(&self, n: u64) -> u64; fn b(&self) -> u64 { self.a(#1) } }
struct P@(u64); struct Q@ { k: u32 }
impl T@ for P@ { fn a(&self, n: u64) -> u64 { self.0 ^ n } }
impl T@ for Q@ { fn a(&self, n: u64) -> u64 { self.k as u64 & n } fn b(&self) -> u64 { #2 } }
fn g@(v: &[&dyn T@]) -> u64 { let mut n = 0; let mut i = 0; while i < v.len() { n ^= v[i].a(i as u64) ^ v[i].b(); i += 1; } n }
fn f@(x: u64) -> u64 { let (p, q) = (P@(x), Q@ { k: #3 }); g@(&[&p, &q, &p]) }'''),
'box_dyn': (2000, '''
trait T@ { fn a(&mut self, n: u64) -> u64; }
struct P@(u64); struct Q@ { k: Box<u32> }
impl T@ for P@ { fn a(&mut self, n: u64) -> u64 { self.0 ^= n; self.0 } }
impl T@ for Q@ { fn a(&mut self, n: u64) -> u64 { *self.k as u64 & n } }
fn g@(x: u64) -> Box<dyn T@> { if x % 2 == 0 { Box::new(P@(x)) } else { Box::new(Q@ { k: Box::new(#1) }) } }
fn f@(x: u64) -> u64 { let mut a = g@(x); let mut b = g@(x + 1); let c: Box<dyn Fn(u64) -> u64> = Box::new(move |v| v ^ x); a.a(#2) ^ b.a(#3) ^ c(#4) }'''),
'gats': (2000, '''
trait L@ { type Item<'a> where Self: 'a; type Of<T: Copy>: Copy; fn next<'a>(&'a mut self) -> Option<Self::Item<'a>>; fn of<T: Copy>(&self, t: T) -> Self::Of<T>; }
struct W@ { d: [u64; 4], i: usize }
impl L@ for W@ { type Item<'a> = &'a mut [u64]; type Of<T: Copy> = (T, u64); fn next<'a>(&'a mut self) -> Option<&'a mut [u64]> { let i = self.i; self.i += 1; if i > 2 { None } else { Some(&mut self.d[i..i + 2]) } } fn of<T: Copy>(&self, t: T) -> (T, u64) { (t, self.d[0]) } }
fn f@(x: u64) -> u64 { let mut w = W@ { d: [x, #1, #2, #3], i: 0 }; let mut n = w.of(3u8).1; while let Some(s) = w.next() { s[1] ^= s[0]; n ^= s[1]; } n ^ w.of(x).0 }'''),
'const_generics': (2000, '''
struct R@<T, const N: usize> { d: [T; N], n: usize }
impl<T: Copy, const N: usize> R@<T, N> { const CAP: usize = N * 2; fn new(t: T) -> Self { R@ { d: [t; N], n: 0 } } fn put(&mut self, t: T) -> &mut Self { self.d[self.n % N] = t; self.n += 1; self } fn cap(&self) -> usize { Self::CAP + N } }
fn s@<const N: usize>(a: &[u64; N]) -> u64 { let mut i = 0; let mut n = N as u64; while i < N { n = n.wrapping_mul(3) ^ a[i]; i += 1; } n }
fn f@(x: u64) -> u64 { let mut a = R@::<u64, 3>::new(x); a.put(#1).put(#2); let mut b = R@::<u8, 5>::new(1); b.put(7); s@(&a.d) ^ s@(&[x, #3]) ^ b.d[0] as u64 ^ (a.cap() + b.cap()) as u64 }'''),
'floats': (3500, '''
fn f@(x: u64) -> u64 {
    let a = (x % 1000) as f64 * 0.#1;
    let b = #2.5f64 - a / 3.0;
    let mut c = if a < b { a.sqrt() + b.abs() } else { b * b + 1.0 };
    let d = c as f32 * 1.#3;
    c += (d as f64).max(#4.25).floor() * 0.5;
    if c > 1e9 || d.is_nan() { return 1; }
    c.to_bits() ^ d.to_bits() as u64
}'''),
'wide_integers': (3000, '''
fn f@(x: u64) -> u64 {
    let a = x as u128 * #1 + (#2u128 << 70);
    let b = (a >> 5) ^ (a & 0xffff_ffff_ffff_ffff_ffff) | #3;
    let c = b / (x as u128 | 1) + a % #4;
    let d = -(#5i128) * (x as i128 & 0xffff) - 7;
    if a > b && d < 0 { (c ^ d as u128) as u64 } else { (c >> 64) as u64 }
}'''),
'str_methods': (2500, '''
fn f@(x: u64) -> u64 {
    let s = if x % 2 == 0 { "key#1 = value, other" } else { " #2 words here " };
    let t = s.trim();
    let n = match t.split_once(" = ") { Some((a, b)) => a.len() * 3 + b.len(), None => t.len() };
    let k = t.strip_prefix("key").and_then(|r| r.find(' ')).unwrap_or(#3);
    let c = s.chars().filter(|c| c.is_alphabetic()).count() + s.split(' ').count() + s.as_bytes()[1] as usize;
    if s.starts_with("key") || s.contains("#4") { n as u64 } else { (n ^ k ^ c) as u64 ^ "#5".parse::<u64>().unwrap_or(3) }
}'''),
'slices': (2500, '''
fn f@(x: u64) -> u64 {
    let mut a = [x, #1, #2, #3, 4, 5];
    a[1..4].reverse();
    a.swap(0, 5);
    let (l, r) = a.split_at(2);
    let n = l.first().copied().unwrap_or(0) ^ r.last().copied().unwrap_or(1) ^ a.get(#4).copied().unwrap_or(9);
    let k = a[2..].len() + a[..3].iter().position(|v| *v == x).unwrap_or(7);
    if a.contains(&#5) || r.starts_with(&[1, 2]) || a[1..3] == [1, 2] { n } else { n ^ k as u64 }
}'''),
'slice_patterns': (3000, '''
fn g@(v: &[u64]) -> u64 {
    match v { [] => #1, [a] => *a, [0, .., 0] => 5, [a, b] if a > b => a - b, [a, .., #2] => a ^ 1, [a, rest @ ..] => a ^ rest.len() as u64 }
}
fn f@(x: u64) -> u64 { let a = [x, #3, x ^ 1, 9]; let [p, .., q] = a; let mut n = p ^ q; if let [_, m @ .., _] = &a[..] { n ^= g@(m); } n ^ g@(&a) ^ g@(&a[1..2]) }'''),
'patterns': (3000, '''
enum E@ { A(u32), B { p: Option<u8>, q: i16 }, C(char, bool), D }
fn g@(e: &E@) -> u64 {
    match e { E@::A(0..=9) => 1, E@::A(n @ (10..=99 | 200..)) => *n as u64, E@::A(n) if n % 2 == 0 => 2, E@::A(_) => 3, E@::B { p: Some(1 | 3 | 77), .. } => 4, E@::B { p: None, q: ..=-1 } => 5, E@::B { q, .. } => *q as u64, E@::C('a'..='f' | '0'..='9', true) => 6, E@::C(c, false) => *c as u64, E@::C(..) | E@::D => 7 }
}
fn f@(x: u64) -> u64 { let k = match (x % 7, x & 1 == 0) { (0, _) => 1, (n @ 1..=3, true) => n, (_, false) => #2, (4.., _) => 3, }; k ^ g@(&E@::A(x as u32)) ^ g@(&E@::B { p: Some(x as u8), q: -5 }) ^ g@(&E@::C('x', k > 2)) ^ g@(&E@::D) }'''),
'let_else': (3000, '''
fn f@(x: u64) -> u64 {
    let a = if x > #1 { Some(x) } else { None };
    let Some(b) = a else { return #2; };
    let r: Result<u64, u64> = if b % 3 == 1 { Err(b) } else { Ok(b ^ #3) };
    let (Ok(c) | Err(c)) = r;
    let Ok(d) = r else { return c; };
    let Some((e, true)) = Some((c ^ d, d % 2 == 0)) else { return d; };
    e
}'''),
'let_chains': (2500, '''
fn f@(x: u64) -> u64 {
    let a = if x > #1 { Some(x) } else { None };
    if let Some(b) = a && b % 3 != 1 && let Some(c) = b.checked_sub(#2) && c > 5 { return c; }
    if x > 3 && let Some(b) = a { return b ^ #3; }
    let mut n = x % 9;
    while n > 0 && let Some(m) = n.checked_sub(2) { n = m; }
    n
}'''),
'unions_repr': (3000, '''
#[repr(C)] #[derive(Clone, Copy)] union U@ { a: u64, b: [u16; 4], c: (u32, u32) }
#[repr(C, packed)] struct P@ { a: u8, b: u64, c: u16 }
#[repr(u8)] #[derive(Clone, Copy)] enum E@ { A = 7, B = 101, C = 200 }
#[repr(align(16))] struct Q@(u32);
fn f@(x: u64) -> u64 { let mut u = U@ { a: x }; let p = P@ { a: 1, b: x, c: 3 }; let b = p.b; u.b = unsafe { let mut t = u.b; t[1] ^= #2; t }; let e = [E@::A, E@::B, E@::C][(x % 3) as usize]; let q = Q@(#3); unsafe { u.a ^ u.c.0 as u64 ^ b ^ e as u8 as u64 ^ q.0 as u64 ^ (std::mem::size_of::<P@>() + std::mem::align_of::<Q@>()) as u64 } }'''),
'statics': (3000, '''
static S@: [(u32, &str); 5] = [(#1, "one"), (#2, "two"), (3, "three"), (#3, "x"), (5, "#4")];
static mut C@: u64 = #5;
const K@: &[u64] = &[#1, #2, LEN@ as u64];
const LEN@: usize = S@.len() * 8 + 3;
struct N@; impl N@ { const X: u64 = LEN@ as u64 ^ #3; const T: [u8; 3] = [1, 2, 3]; }
fn f@(x: u64) -> u64 { let s = &S@[x as usize % S@.len()]; unsafe { C@ ^= x; s.0 as u64 ^ s.1.len() as u64 ^ C@ ^ K@[x as usize % 3] ^ N@::X ^ N@::T[1] as u64 } }'''),
'const_eval': (1200, '''
const fn g@(mut n: u64) -> u64 { let mut i = 0; while i < 6 { n = if n % 2 == 0 { n / 2 } else { n.wrapping_mul(3).wrapping_add(#1) }; i += 1; } n }
const fn t@() -> [u8; 12] { let mut a = [0; 12]; let mut i = 0; while i < 12 { a[i] = (g@(i as u64) % 251) as u8; i += 1; } a }
static T@: [u8; 12] = t@();
const N@: u64 = g@(#2) ^ TWO@.len() as u64;
const TWO@: [u8; 12] = t@();
fn f@(x: u64) -> u64 { T@[x as usize % 12] as u64 ^ N@ ^ const { g@(#3) } }'''),
'cfg_attributes': (3500, '''
#[cfg(feature = "a#1")] mod off@ { pub fn x(a: u64) -> u64 { let b = a.foo(1, 2, "x"); b.bar::<u8>()[3].baz } pub struct S { a: u32, b: Vec<String> } }
#[cfg(all(not(feature = "b"), any(unix, target_pointer_width = "64")))] #[inline] #[must_use] #[allow(clippy::many, unused)] #[doc(hidden)] pub fn g@(x: u64) -> u64 { x ^ #2 }
#[cfg(not(all(not(feature = "b"), any(unix, target_pointer_width = "64"))))] pub fn g@(x: u64) -> u64 { missing(x) }
#[cfg_attr(feature = "serde", derive(Serialize))] #[cfg_attr(docsrs, doc(cfg(feature = "x")))] #[non_exhaustive] pub struct A@ { #[cfg(windows)] w: Handle, #[allow(dead_code)] a: u64 }
#[inline(always)] #[cold] #[track_caller] fn f@(x: u64) -> u64 { let a = A@ { #[cfg(windows)] w: 0, a: x }; #[cfg(windows)] return a.w; if cfg!(debug_assertions) { g@(a.a) } else { #3 } }'''),
'macro_items': (900, '''
macro_rules! m@ {
    ($($(#[$a:meta])* $n:ident: $t:ty = $e:expr),* $(,)?) => { $( $(#[$a])* #[derive(Clone, Copy, PartialEq)] pub struct $n($t); impl $n { pub const FIRST: $n = $n($e); pub fn get(self) -> $t { self.0 } } impl From<$t> for $n { fn from(x: $t) -> $n { $n(x) } } )*
        fn all@(x: u64) -> u64 { let mut n = x; $( n ^= $n::FIRST.get() as u64 ^ $n::from(x as $t).get() as u64; )* n } };
}
m@! { #[allow(dead_code)] A@: u32 = #1, B@: u64 = #2, C@: u8 = 3, D@: usize = #3, E@: i64 = 5, }
fn f@(x: u64) -> u64 { all@(x) }'''),
'macros_2': (2000, '''
macro m@ { ($x:expr) => { h@($x) ^ #1 }, ($x:expr, $($y:expr),+) => { m@!($x).wrapping_add(m@!($($y),+)) } }
fn h@(x: u64) -> u64 { x.rotate_left(#2 % 60) }
fn f@(x: u64) -> u64 { m@!(x) ^ m@!(x, 1, #3) ^ m@!(m@!(x), x + 1) }'''),
'assoc_bounds': (1800, '''
trait C@ { type Item: Copy + Into<u64>; type Other; const N: u64; fn at(&self, i: usize) -> Self::Item; }
struct A@([u32; 3]); struct B@<T>(T, T);
impl C@ for A@ { type Item = u32; type Other = u8; const N: u64 = #1; fn at(&self, i: usize) -> u32 { self.0[i % 3] } }
impl<T> C@ for B@<T> where T: Copy + Into<u64> { type Item = T; type Other = A@; const N: u64 = 2; fn at(&self, i: usize) -> T { if i == 0 { self.0 } else { self.1 } } }
fn g@<X, I>(x: &X, i: I) -> u64 where X: C@, I: IntoIterator, I::Item: Into<u64> + Copy, X::Other: Sized { let mut n = X::N; for v in i { n = n.wrapping_mul(5) ^ v.into(); } n ^ x.at(1).into() }
fn f@(x: u64) -> u64 { g@(&A@([1, #2, x as u32]), [1u8, 2, 3]) ^ g@(&B@(x, #3), Some(4u32)) ^ g@(&B@(1u16, 2), [x]) }'''),
'traits_std': (2000, '''
#[derive(Clone, Copy)] pub struct A@(u32);
impl Default for A@ { fn default() -> Self { A@(#1) } }
impl From<A@> for u64 { fn from(a: A@) -> u64 { a.0 as u64 } }
impl From<u32> for A@ { fn from(a: u32) -> A@ { A@(a) } }
impl TryFrom<u64> for A@ { type Error = (); fn try_from(a: u64) -> Result<A@, ()> { if a > #2 { Err(()) } else { Ok(A@(a as u32)) } } }
impl AsRef<u32> for A@ { fn as_ref(&self) -> &u32 { &self.0 } }
impl std::ops::Index<usize> for A@ { type Output = u32; fn index(&self, _: usize) -> &u32 { &self.0 } }
impl std::ops::Deref for A@ { type Target = u32; fn deref(&self) -> &u32 { &self.0 } }
fn f@(x: u64) -> u64 { let a: A@ = (x as u32).into(); let b: u64 = a.into(); let c = A@::try_from(x).unwrap_or_default(); let d: Result<A@, _> = b.try_into(); b ^ c[0] as u64 ^ *a.as_ref() as u64 ^ d.is_ok() as u64 ^ a.count_ones() as u64 ^ u64::from(*c) }'''),
'derive_debug': (2000, '''
#[derive(Debug)] pub struct A@ { a: u64, b: u32, c: (u8, bool), d: Option<u16> }
#[derive(Debug)] pub enum B@ { X, Y(A@), Z { p: u16, q: u64 } }
fn f@(x: u64) -> u64 {
    let mut s = Sum(#1);
    let _ = std::fmt::Write::write_fmt(&mut s, format_args!("{:?}", if x % 2 == 0 { B@::Y(A@ { a: x, b: #2, c: (1, true), d: None }) } else { B@::Z { p: 3, q: x } }));
    s.0
}'''),
'display_write': (2000, '''
pub struct A@ { a: u64, b: u32 }
impl std::fmt::Display for A@ { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "a #1 {} of {}", self.a, self.b)?; if self.b > 5 { f.write_str("; ")?; } Ok(()) } }
fn f@(x: u64) -> u64 {
    use std::fmt::Write;
    let mut s = Sum(#2);
    let v = A@ { a: x, b: #3 };
    let _ = write!(s, "{v} and {}: {x:#x} {:>8} {:?}", v.b, x % 100, "t#4");
    let _ = writeln!(s, "{:.2} {:05}", x as f64 / 3.0, #5);
    if s.0 == 1 { eprintln!("never {} {x}", s.0); }
    s.0
}'''),
'panic_messages': (3000, '''
fn f@(x: u64) -> u64 {
    let n = x ^ #1;
    assert!(n < u64::MAX, "n is {n} at #2");
    assert_eq!(n ^ #1, x);
    debug_assert_ne!(n, u64::MAX, "not {}", x);
    if n == u64::MAX - #3 { panic!("bad value {:?} of {}", n, x); }
    match n % 4 { 0 => 1, 1 | 2 => n, 3 => n / 3, _ => unreachable!("{n}") }
}'''),
'vec_one_type': (1500, '''
fn f@(x: u64) -> u64 {
    let mut v: Vec<u64> = Vec::new();
    v.push(x); v.push(#1);
    let w = v.clone();
    v.extend_from_slice(&w);
    v.insert(1, #2);
    let mut n = v.pop().unwrap_or(3);
    for a in &v { n = n.rotate_left(3) ^ a; }
    let u: Vec<u64> = v.iter().map(|a| a ^ #3).collect();
    n ^ v.len() as u64 ^ u[1]
}'''),
'vec_many_types': (400, '''
#[derive(Clone)] pub struct A@ { a: u64, b: u32 }
fn f@(x: u64) -> u64 {
    let mut v: Vec<A@> = Vec::new();
    v.push(A@ { a: x, b: #1 }); v.push(A@ { a: #2, b: 4 });
    let w = v.clone();
    v.extend_from_slice(&w);
    v.insert(1, A@ { a: #3, b: 5 });
    let mut n = v.pop().map_or(3, |a| a.a);
    for a in &v { n = n.rotate_left(3) ^ a.a; }
    let u: Vec<A@> = v.iter().map(|a| A@ { a: a.a ^ #4, b: a.b }).collect();
    n ^ v.len() as u64 ^ u[1].a
}'''),
'vec_sort': (150, '''
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)] pub struct A@ { a: u64, b: u32 }
fn f@(x: u64) -> u64 {
    let mut v = vec![A@ { a: x, b: #1 }, A@ { a: #2, b: 4 }, A@ { a: 5, b: #3 }];
    v.sort();
    let n = v[0].a;
    v.sort_by_key(|a| a.b);
    n ^ v[1].a
}'''),
'vec_box_dyn': (500, '''
trait T@ { fn a(&self, n: u64) -> u64; }
struct P@(u64); struct Q@ { k: Vec<u32> }
impl T@ for P@ { fn a(&self, n: u64) -> u64 { self.0 ^ n } }
impl T@ for Q@ { fn a(&self, n: u64) -> u64 { self.k.len() as u64 & n } }
fn f@(x: u64) -> u64 {
    let mut v: Vec<Box<dyn T@>> = vec![Box::new(P@(x)), Box::new(Q@ { k: vec![1, 2, #1] })];
    v.push(Box::new(P@(#2)));
    let mut n = #3;
    for t in &v { n ^= t.a(x); }
    n ^ v.iter().map(|t| t.a(5)).fold(0, |a, b| a ^ b)
}'''),
'async_fn': (1200, '''
async fn g@(x: u64) -> u64 { x.rotate_left(#1 % 60) ^ #2 }
async fn h@(x: u64) -> u64 { let a = g@(x).await; let b = g@(a ^ #3).await; let c = [a, b]; let d = g@(c[1]).await; d ^ c[0] }
fn f@(x: u64) -> u64 { block(h@(x)) ^ block(async move { g@(x).await ^ #4 }) }'''),
'async_trait': (900, '''
trait T@ { async fn a(&self, n: u64) -> u64; async fn b(&self) -> u64 { self.a(#1).await } }
struct P@(u64); struct Q@ { k: u32 }
impl T@ for P@ { async fn a(&self, n: u64) -> u64 { self.0 ^ n } }
impl T@ for Q@ { async fn a(&self, n: u64) -> u64 { self.k as u64 & n } async fn b(&self) -> u64 { #2 } }
async fn g@(p: &impl T@, x: u64) -> u64 { p.a(x).await ^ p.b().await }
fn f@(x: u64) -> u64 { block(g@(&P@(x), #3)) ^ block(g@(&Q@ { k: #4 }, x)) }'''),
'string': (900, '''
fn f@(x: u64) -> u64 {
    let mut s = String::from("a#1");
    s.push_str("bc#2"); s.push('d');
    let t = s.clone() + "ef";
    let u: Vec<&str> = t.split('d').collect();
    let w = u.join("-").to_uppercase().replace("B", "xy");
    if w.contains("xy#3") || w == "#4" { return x; }
    s.len() as u64 ^ w.trim().len() as u64 ^ t.find('e').unwrap_or(3) as u64 ^ x
}'''),
'format_string': (900, '''
fn f@(x: u64) -> u64 {
    let s = format!("{x} and {:>8} #1", x % 1000);
    let t = x.to_string() + &format!("{:?}:{}", Some(#2u32), s.to_owned());
    s.len() as u64 ^ t.parse::<u64>().unwrap_or(#3)
}'''),
'arc_rc': (600, '''
struct A@ { a: std::cell::Cell<u64>, s: String }
struct B@ { a: std::rc::Rc<A@>, b: std::sync::Arc<str>, w: std::rc::Weak<A@> }
fn f@(x: u64) -> u64 {
    let a = std::rc::Rc::new(A@ { a: std::cell::Cell::new(x), s: String::from("#1") });
    let b = B@ { a: a.clone(), b: std::sync::Arc::from("#2"), w: std::rc::Rc::downgrade(&a) };
    let c = std::sync::Arc::clone(&b.b);
    b.a.a.set(x ^ #3);
    a.a.get() ^ c.len() as u64 ^ std::rc::Rc::strong_count(&a) as u64 ^ b.w.upgrade().map_or(0, |x| x.s.len() as u64)
}'''),
'box_dyn_error': (500, '''
#[derive(Debug)] pub struct E@ { a: u64 }
impl std::fmt::Display for E@ { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "bad {}", self.a) } }
impl std::error::Error for E@ {}
fn g@(s: &str, x: u64) -> Result<u64, Box<dyn std::error::Error>> {
    let n: u64 = s.parse()?;
    if n ^ x == #1 { return Err(Box::new(E@ { a: x })); }
    if n > #2 { return Err("too large".into()); }
    Ok(n.checked_add(#3).ok_or_else(|| format!("no {n}"))?)
}
fn f@(x: u64) -> u64 { let a = match g@("#4", x) { Ok(n) => n, Err(e) => e.to_string().len() as u64 }; a ^ match g@("z", x) { Err(e) if e.is::<E@>() => 1, Err(_) => 2, Ok(n) => n } }'''),
# One long fn each: LINE stands in it as often as the number of copies says. What a panic has to drop was once worked out again at each call.
'long_moved': (1000, ('LINE', 'let b = Box::new(D(@)); let v: Vec<D> = Vec::new(); drop((b, v));')),
'long_alive': (1500, ('LINE', 'let a@ = own(@);')),
'long_boxes': (1500, ('LINE', 'let a@ = Box::new(@u64); hide(@);')),
'long_maybe': (1000, ('LINE', 'let a@ = own(@); if hide(x) == @ { drop(a@); }')),
'long_loops': (1000, ('LINE', 'let a@ = own(@); while n < @ { let q = own(n); n += q.0; }')),
}
HEAD = '''#![feature(decl_macro)]
#![allow(warnings)]
unsafe extern "C" { fn putchar(c: i32) -> i32; }
struct Sum(u64);
impl std::hash::Hasher for Sum { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = (self.0 ^ *x as u64).wrapping_mul(0x100000001b3); } } }
impl std::fmt::Write for Sum { fn write_str(&mut self, s: &str) -> std::fmt::Result { std::hash::Hasher::write(self, s.as_bytes()); Ok(()) } }
fn block<F: std::future::Future>(f: F) -> F::Output { let mut f = std::pin::pin!(f); let mut c = std::task::Context::from_waker(std::task::Waker::noop()); loop { if let std::task::Poll::Ready(x) = f.as_mut().poll(&mut c) { return x; } } }
#[inline(never)] fn hide(x: u64) -> u64 { x }
'''
def make(name, factor):
    n, t = F[name]; n = max(1, int(n * factor)); out = [HEAD]; seed = 12345
    if t[0] == 'LINE': return HEAD + 'struct D(u64); impl Drop for D { fn drop(&mut self) { hide(self.0); } }\n#[inline(never)] fn own(x: u64) -> D { if x > 1 << 40 { panic!(); } D(x) }\nfn main() { let (x, mut n) = (hide(1), 1);\n' + '\n'.join(t[1].replace('@', str(i)) for i in range(n)) + '\nprintln!("{n}"); }'
    for m in range(0, n, 100): # modules of a hundred, as many files have
        k = min(100, n - m); out.append(f'mod m{m // 100} {{ use super::*;')
        for i in range(m, m + k):
            s = t.replace(' @ ', '\0').replace('@', str(i)).replace('\0', ' @ ')
            for d in '123456789':
                if '#' + d in s: seed = (seed * 1103515245 + 12345) % 2**31; s = s.replace('#' + d, str(1 + (seed >> 12) % 60000))
            out.append(s)
        out.append('pub fn all(x: u64) -> u64 { let mut n = x;' + ' '.join(f'n = n.rotate_left(5) ^ f{i}(x.wrapping_add({i}));' for i in range(m, m + k)) + ' n } }')
    out.append('fn main() { let mut n = 0u64; ' + ' '.join(f'n ^= m{m // 100}::all(hide({m}));' for m in range(0, n, 100)) + ' let mut i = 64; while i > 0 { i -= 4; unsafe { putchar(b"0123456789abcdef"[(n >> i) as usize & 15] as i32); } } unsafe { putchar(10); } }\n')
    return '\n'.join(out)
def grow(compiler, out, name):
    ms = []
    for n in (.25, .5, 1, 2):
        f = f'{out}/{name}.rs'; open(f, 'w').write(make(name, n)); best = float('inf')
        for _ in range(3):
            r = subprocess.run([compiler, f, '-o', f'{out}/{name}', '-j', '1', '--time', '--edition', '2024'], capture_output=True, text=True, timeout=60)
            if r.returncode: sys.exit(f'{name}: {r.stderr[:300]}')
            best = min(best, float(re.search(r'total ([\d.]+)', r.stderr)[1]))
        ms.append(best); tokens = int(re.search(r'(\d+) tokens', r.stderr)[1])
    g = [b / a for a, b in zip(ms, ms[1:])]
    print(f'{name:18}' + ''.join(f'{x:9.1f}' for x in ms) + '   x' + ''.join(f'{x:6.2f}' for x in g) + f'{ms[-1] * 1e6 / tokens:8.0f} ns/token' + ('  <<<' if max(g) > 2.3 else ''), flush=True)
if __name__ == '__main__':
    a = sys.argv[1:]; factor = 1.0; compiler = None
    if '--grow' in a: i = a.index('--grow'); compiler = a[i + 1]; del a[i:i + 2]
    if '-n' in a: i = a.index('-n'); factor = float(a[i + 1]); del a[i:i + 2]
    if not a or a[0].startswith('-'): sys.exit(__doc__)
    os.makedirs(a[0], exist_ok=True)
    for f in a[1:] or F:
        if compiler: grow(compiler, a[0], f); continue
        open(f'{a[0]}/{f}.rs', 'w').write(make(f, factor))
