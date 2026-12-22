#!/usr/bin/env python3
"""pat.py COMPILER [flags]: inference patterns of real code (experiments/measure/infer.py), one small program each, against rustc: result and output."""
import subprocess, sys, tempfile, os, re, concurrent.futures as cf
PRE = '''extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: i64) { if n < 0 { unsafe { putchar(45); } return p(-n); } if n > 9 { p(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
#[derive(Clone, Copy)] struct V<T: Copy> { a: [Option<T>; 16], n: usize }
impl<T: Copy> V<T> { fn new() -> Self { V { a: [None; 16], n: 0 } } fn push(&mut self, x: T) { self.a[self.n] = Some(x); self.n += 1; } fn len(&self) -> usize { self.n } fn at(&self, i: usize) -> T { self.a[i].unwrap() } fn first(&self) -> Option<&T> { self.a[0].as_ref() } }
impl<T: Copy> Default for V<T> { fn default() -> Self { V::new() } }
impl<T: Copy> FromIterator<T> for V<T> { fn from_iter<I: IntoIterator<Item = T>>(i: I) -> Self { let mut v = V::new(); for x in i { v.push(x); } v } }
impl<T: Copy> Extend<T> for V<T> { fn extend<I: IntoIterator<Item = T>>(&mut self, i: I) { for x in i { self.push(x); } } }
#[derive(Clone, Copy, PartialEq, Debug)] struct E1(i32);
#[derive(Clone, Copy, PartialEq, Debug)] enum E2 { A(E1), B }
impl From<E1> for E2 { fn from(e: E1) -> E2 { E2::A(e) } }
struct W(i64); impl From<i32> for W { fn from(x: i32) -> W { W(x as i64) } } impl From<u8> for W { fn from(x: u8) -> W { W(x as i64 + 100) } }
fn half(x: i32) -> Result<i32, E1> { if x % 2 == 0 { Ok(x / 2) } else { Err(E1(x)) } }
fn takes(w: W) -> i64 { w.0 }
fn gen<T: Into<W>>(t: T) -> i64 { t.into().0 }
trait Parse: Sized { fn parse(s: &[u8]) -> Result<Self, E1>; } impl Parse for u8 { fn parse(s: &[u8]) -> Result<u8, E1> { Ok(s[0]) } } impl Parse for i64 { fn parse(s: &[u8]) -> Result<i64, E1> { Ok(s[0] as i64 * 2) } }
struct S<'a>(&'a [u8]); impl<'a> S<'a> { fn parse<T: Parse>(&self) -> Result<T, E1> { T::parse(self.0) } }
'''
T = {l.split(' :: ')[0]: l.split(' :: ')[1] for l in r'''
collect let :: let a = [1, 2, 3]; let v: V<i32> = a.iter().map(|x| x * 2).collect(); p(v.at(2) as i64);
collect turbofish _ :: let a = [1, 2, 3]; let v = a.iter().map(|x| x + 1).collect::<V<_>>(); p(v.at(2) as i64);
collect return :: fn f(a: &[i32]) -> V<i64> { a.iter().map(|x| *x as i64).collect() } p(f(&[4, 5]).at(1));
collect argument :: fn f(a: V<u8>) -> usize { a.len() } p(f([1u8, 2].iter().copied().collect()) as i64);
collect Result :: let r: Result<V<i32>, E1> = [2, 4].iter().map(|x| half(*x)).collect(); p(r.unwrap().at(1) as i64);
collect Result ? :: fn f(a: &[i32]) -> Result<V<i32>, E1> { let v = a.iter().map(|x| half(*x)).collect::<Result<V<_>, _>>()?; Ok(v) } p(f(&[2, 3]).is_err() as i64);
collect Option :: let r: Option<V<i32>> = [2, 4].iter().map(|x| Some(*x)).collect(); p(r.unwrap().at(1) as i64);
collect let _ then use :: let a = [1u8, 2, 3]; let v: V<_> = a.iter().collect(); p(*v.at(2) as i64);
sum let :: let a = [1, 2, 3]; let s: i32 = a.iter().sum(); p(s as i64);
sum turbofish :: let a = [1u64, 2, 3]; let s = a.iter().map(|x| x * 2).sum::<u64>(); p(s as i64);
sum return :: fn f(a: &[usize]) -> usize { a.iter().map(|x| x + 1).sum() } p(f(&[1, 2]) as i64);
into argument :: p(takes(5.into())); p(takes(5u8.into()));
into return :: fn f(x: i32) -> W { x.into() } p(f(3).0);
into let :: let w: W = 7.into(); p(w.0);
into generic :: p(gen(5)); p(gen(5u8));
into field :: struct Q { w: W } let q = Q { w: 9u8.into() }; p(q.w.0);
From path :: let w = W::from(5); p(w.0); let e = E2::from(E1(3)); p((e == E2::B) as i64);
parse turbofish :: p(S(b"a").parse::<u8>().unwrap() as i64);
parse let :: let x: i64 = S(b"a").parse().unwrap(); p(x);
parse ? :: fn f(s: S) -> Result<i64, E2> { let x: i64 = s.parse()?; Ok(x) } p(f(S(b"b")).unwrap());
parse later :: fn g(x: u8) -> i64 { x as i64 } let x = S(b"c").parse().unwrap(); p(g(x));
Default field :: struct Q { a: i32, v: V<u8>, o: Option<i32> } let q = Q { a: 1, v: Default::default(), o: Default::default() }; p(q.a as i64 + q.v.len() as i64 + q.o.is_none() as i64);
Default rest :: #[derive(Default)] struct Q { a: i32, b: u8 } let q = Q { a: 4, ..Default::default() }; p(q.a as i64 + q.b as i64);
Default type path :: let v = V::<u8>::default(); p(v.len() as i64); let x: u32 = Default::default(); p(x as i64);
Default later :: fn g(x: &V<u16>) -> i64 { x.len() as i64 } let v = Default::default(); p(g(&v));
None then Some :: let mut x = None; for i in 0..3 { if i == 1 { x = Some(i); } } p(x.unwrap() as i64);
None then method :: let mut x = None; if x.is_none() { x = Some(5u8); } p(x.unwrap() as i64);
new then push :: let mut v = V::new(); v.push(3u8); p(v.at(0) as i64);
new push lit :: let mut v = V::new(); v.push(3); v.push(4); let s: i64 = v.at(0) + v.at(1); p(s);
new, len, push :: let mut v = V::new(); if v.len() == 0 { v.push(1); } let f: &u16 = v.first().unwrap(); p(*f as i64);
push then method :: trait Ab { fn abs_(self) -> i32; } impl Ab for i32 { fn abs_(self) -> i32 { -self } } let mut v = V::new(); v.push(-3i32); p(v.at(0).abs_() as i64);
let without type :: let x; if half(4).is_ok() { x = 5u8; } else { x = 6; } p(x as i64);
closure let :: let add = |a, b| a + b; p(add(1i64, 2));
closure let lit :: let sq = |x| x * x; p(sq(5) as i64);
closure let method :: let f = |v: &V<u8>| v.len(); p(f(&V::new()) as i64);
closure capture :: let mut n = 0; let mut inc = |d| n += d; inc(2); inc(3); p(n);
fold lit :: p([1i64, 2, 3].iter().fold(0, |a, x| a + x)); p([1i32, 2].iter().fold(0i64, |a, &x| a + x as i64));
fold tuple :: let (a, b) = [1i64, 2, 3].iter().fold((0, 1), |(s, m), x| (s + x, m * x)); p(a); p(b);
fold max :: let m = [3u32, 9, 2].iter().fold(0, |a, &x| if x > a { x } else { a }); p(m as i64);
map path fn :: let r = Some(4).map(half); p(r.unwrap().unwrap() as i64);
map path method :: let v = [Some(1), None]; p(v.iter().filter(|x| x.is_some()).count() as i64); p(v.iter().map(Option::is_some).filter(|x| *x).count() as i64);
map ctor :: let r = Some(4i32).map(E1); p(r.unwrap().0 as i64); let r = Err::<i32, E1>(E1(2)).map_err(E2::A); p(r.is_err() as i64);
map into :: let r: Option<W> = Some(4i32).map(Into::into); p(r.unwrap().0); let r = Some(3u8).map(W::from); p(r.unwrap().0);
map_err closure :: fn f(x: i32) -> Result<i32, E2> { let y = half(x).map_err(|e| if e.0 > 3 { E2::B } else { E2::A(e) })?; Ok(y) } p((f(5) == Err(E2::B)) as i64);
and_then :: let r = half(8).and_then(|x| half(x)).and_then(half); p(r.unwrap() as i64);
unwrap_or_else :: let x = half(3).unwrap_or_else(|e| e.0 * 10); p(x as i64);
ok_or ? :: fn f(x: Option<i32>) -> Result<i32, E2> { let y = x.ok_or(E1(1))?; Ok(y + 1) } p(f(Some(2)).unwrap() as i64); p(f(None).is_err() as i64);
? then method :: fn f(x: Option<V<u8>>) -> Option<usize> { Some(x?.len() + 1) } p(f(Some(V::new())).unwrap() as i64);
? From :: fn f(x: i32) -> Result<i32, E2> { Ok(half(half(x)?)?) } p(f(12).unwrap() as i64); p(f(6).is_err() as i64);
? on Err literal :: fn f(x: i32) -> Result<i32, E2> { if x > 3 { Err(E1(x))?; } Ok(x) } p(f(4).is_err() as i64);
closure with ? :: fn f(a: &[i32]) -> Option<i32> { let g = |i: usize| -> Option<i32> { let x = a.get(i)?; Some(*x) }; Some(g(0)? + g(1)?) } p(f(&[3, 4]).unwrap() as i64);
closure ? in and_then :: let r = Some(4).and_then(|x| { let y = half(x).unwrap_or(1); Some(y + 1) }); p(r.unwrap() as i64);
closure ? in map collect :: let r: Result<V<i32>, E2> = [4, 8].iter().map(|x| { let y = half(*x)?; Ok(y + 1) }).collect(); p(r.unwrap().at(1) as i64);
Ok(()) closure Ok type :: fn t(f: impl Fn() -> Result<(), E2>) -> bool { f().is_ok() } p(t(|| { half(2)?; Ok(()) }) as i64);
sort-like by key :: fn mx<T: Copy, K: PartialOrd>(a: &[T], f: impl Fn(&T) -> K) -> T { let mut m = a[0]; for x in a { if f(x) > f(&m) { m = *x; } } m } p(mx(&[(1, 5), (2, 3)], |x| x.1).0 as i64);
cmp then :: let o = (1, 2).cmp(&(1, 3)); p((o == core::cmp::Ordering::Less) as i64); let o = 1.cmp(&2).then_with(|| 3.cmp(&4)); p(o.is_lt() as i64);
lit in array :: let a = [0; 4]; let i = 2; let b: [u8; 4] = a; p(b[i] as i64); let mut c = [0; 3]; c[0] = 7u64; p(c[0] as i64);
lit var later :: let mut n = 0; let m = 5; for x in [1u16, 2].iter() { n += *x; } p(n as i64 + m); fn g(x: u8) -> u8 { x } let k = 3; p(g(k) as i64);
lit op ref :: let x = &5u32; p((1 + x) as i64); p((x << 2) as i64); p((*x - 1) as i64);
lit compare :: let x = 5u8; let y = &x; p((*y > 3) as i64); p((y == &5) as i64); p((Some(3) == Some(x)) as i64);
shift mixed :: let x = 1u64; let n = 3; p((x << n) as i64); p((x << 2u8) as i64); let m: u32 = 4; p((x << m) as i64);
range lit :: let n = 5usize; let mut s = 0; for i in 1..n { s += i; } p(s as i64); let r = 2..n; p(r.end as i64); p((0..10).contains(&3) as i64);
range iter :: p((0..5).map(|x| x * 2).filter(|x| x % 4 == 0).sum::<i64>()); p((1..=3).rev().map(|i| i as i64).fold(0, |a, x| a * 10 + x));
zip enumerate :: let a = [1u8, 2]; let b = [3i64, 4]; let mut s = 0; for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() { s += i as i64 * (*x as i64 + y); } p(s);
by value array :: let mut s = 0; for x in [1i64, 2, 3] { s += x; } p(s);
impl Iterator :: fn f<'a>(a: &'a [i32], k: i32) -> impl Iterator<Item = i32> + 'a { a.iter().map(move |x| x + k).filter(|x| *x > 2) } p(f(&[1, 2, 3], 1).count() as i64); for x in f(&[5], 1) { p(x as i64); }
impl arg :: fn f(i: impl Iterator<Item = u8>) -> i64 { let mut s = 0; for x in i { s += x as i64; } s } p(f([1u8, 2].iter().copied()));
extend :: let mut v = V::new(); v.extend([1u8, 2].iter().copied()); v.extend([3u8].iter().cloned()); p(v.len() as i64); p(v.at(2) as i64);
as_ref map :: let o = Some(V::<u8>::new()); p(o.as_ref().map(|v| v.len()).unwrap_or(9) as i64); let q: Option<&i32> = Some(&3); p(q.copied().unwrap_or(1) as i64);
if let chain :: let o: Option<Result<i32, E1>> = Some(Ok(3)); if let Some(Ok(x)) = o { p(x as i64); } p(matches!(o, Some(Ok(3))) as i64);
match arms None Some :: let a = [1, 2]; let r = match a.get(5) { Some(x) => Some(*x), None => None }; p(r.unwrap_or(-1));
Some(..) coerce ref :: let a = [1u8, 2]; let s: Option<&[u8]> = Some(&a); p(s.unwrap().len() as i64);
struct lit generic :: struct P<A, B> { a: A, b: B } let q = P { a: 1, b: |x| x + 1 }; let f = q.b; p(f(q.a) as i64);
assoc const lit :: trait Z { const N: usize; } impl Z for u8 { const N: usize = 3; } fn f<T: Z>() -> usize { T::N * 2 } p(f::<u8>() as i64);
take_while peekable :: let a = [1, 2, 9, 3]; let mut i = a.iter().peekable(); let mut s = 0i64; while let Some(x) = i.next() { if let Some(&&n) = i.peek() { if n > 5 { break; } } s += x; } p(s);
min max :: p(3.max(4) as i64); p([4i64, 1, 7].iter().copied().max().unwrap()); p(*[4i64, 1, 7].iter().min().unwrap());
recv var method later :: let mut best = None; for x in [3i32, 5].iter() { match best { None => best = Some(x), Some(b) => if x > b { best = Some(x) } } } p(*best.unwrap() as i64);
deref wrapper :: struct D(V<u8>); impl core::ops::Deref for D { type Target = V<u8>; fn deref(&self) -> &V<u8> { &self.0 } } let d = D(V::new()); p(d.len() as i64); p((*d).len() as i64);
index range of index :: struct D([u8; 4]); impl core::ops::Index<core::ops::Range<usize>> for D { type Output = [u8]; fn index(&self, r: core::ops::Range<usize>) -> &[u8] { &self.0[r.start..r.end] } } impl core::ops::Index<usize> for D { type Output = u8; fn index(&self, r: usize) -> &u8 { &self.0[r] } } let d = D([1, 2, 3, 4]); p(d[1..3].len() as i64); p(d[2] as i64);
op output :: #[derive(Clone, Copy)] struct M(i64); impl core::ops::Mul<i64> for M { type Output = M; fn mul(self, o: i64) -> M { M(self.0 * o) } } impl core::ops::Mul<M> for M { type Output = i64; fn mul(self, o: M) -> i64 { self.0 * o.0 } } let m = M(3); p((m * 2 * m) + 1);
op generic :: fn dot<T: Copy + core::ops::Add<Output = T> + core::ops::Mul<Output = T>>(a: &[T], b: &[T]) -> T { let mut s = a[0] * b[0]; for i in 1..a.len() { s = s + a[i] * b[i]; } s } p(dot(&[1, 2], &[3, 4]));
const fn :: const fn sq(x: usize) -> usize { x * x } const N: usize = sq(3); static T: [u8; sq(2)] = [1; 4]; p(N as i64 + T.len() as i64);
item in fn :: fn f() -> i64 { const K: i64 = 4; struct L(i64); impl L { fn g(&self) -> i64 { self.0 + K } } fn h() -> i64 { L(1).g() } h() } p(f());
type alias generic :: type R<T> = Result<T, E1>; fn f(x: i32) -> R<i32> { let y: R<i32> = half(x); y } p(f(4).unwrap() as i64);
as _ :: let x = 300i32; fn g(x: u8) -> i64 { x as i64 } p(g(x as _)); let q: *const u8 = &3u8 as *const _; p(unsafe { *q } as i64);
Self ctor map :: struct K(i32); impl K { fn mk(a: Option<i32>) -> Option<Self> { a.map(Self) } } p(K::mk(Some(3)).unwrap().0 as i64);
fn item args :: fn ap<A, B>(a: A, f: fn(A) -> B) -> B { f(a) } p(ap(4, half).unwrap() as i64); let t = [half as fn(i32) -> _, half]; p(t[1](6).unwrap() as i64);
nested closures :: let r = (0..3).flat_map(|x| (0..x).map(move |y| x * 10 + y)).fold(0i64, |a, x| a + x); p(r);
bool then :: p(true.then(|| 5).unwrap()); p((3 > 4).then_some(1i64).is_none() as i64);
'''.strip().split('\n')}
D, fl = sys.argv[1], sys.argv[2:]; d = tempfile.mkdtemp()
def hoist(k, t):
    if k == 'item in fn': return '', t
    items, rest, i = '', '', 0
    while i < len(t):
        m = re.match(r'(?:#\[[^\]]*\] |const fn |fn |struct |enum |trait |impl\b|type |const |static )', t[i:]) if i == 0 or re.search(r'[;}] $', t[:i]) else None
        if not m: rest += t[i]; i += 1; continue
        d, j = 0, i
        while True:
            c = t[j]; j += 1
            if c in '{([': d += 1
            if c in '})]': d -= 1
            if d == 0 and (c == ';' or c == '}'): break
        items += t[i:j] + '\n'; i = j
        while i < len(t) and t[i] == ' ': i += 1
    return items, rest
def one(k):
    f = f'{d}/{re.sub(r"[^a-z0-9]", "_", k.lower())}'; open(f + '.rs', 'w').write(PRE + hoist(k, T[k])[0] + 'pub fn main() { ' + hoist(k, T[k])[1] + ' }\n')
    a = subprocess.run(['rustc', '--edition', '2021', '-A', 'warnings', '-C', 'overflow-checks=on', f + '.rs', '-o', f + '.a'], capture_output=True, text=True, timeout=60)
    if a.returncode: return k, 'RUSTC ' + ' '.join(a.stderr.split('\n')[:6])[:300]
    b = subprocess.run([D] + fl + [f + '.rs', '-o', f + '.b'], capture_output=True, text=True, timeout=20)
    if b.returncode: return k, 'no: ' + ' '.join(b.stderr.split('\n')[:2])[:230]
    x, y = (subprocess.run([f + e], capture_output=True, timeout=10) for e in ('.a', '.b'))
    return k, 'ok' if x.stdout == y.stdout and x.returncode == y.returncode else f'WRONG {x.stdout} {y.stdout} {y.returncode}'
with cf.ThreadPoolExecutor(3) as ex: r = list(ex.map(one, T))
print(sum(x == 'ok' for _, x in r), 'of', len(r))
for k, x in r:
    if x != 'ok': print(f'{k:28} {re.sub(re.escape(d) + "/", "", x)}')
subprocess.run(['rm', '-r', d])
