// Enums around niches in constant evaluation: a niche may hold an address there, which is a number for nobody, but surely not 0.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: u64) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: u64) { num(n); unsafe { putchar(32); } }
#[derive(PartialEq, Eq, Clone, Copy)] enum K { R(&'static u8), A, B, S(&'static str) }
#[derive(PartialEq, Eq, Clone, Copy)] struct S { a: u8, o: Option<&'static u16>, b: Option<bool> }
static X: u8 = 5;
const R: Option<&u8> = Some(&9); const N: Option<&u8> = None; const K1: K = K::R(&3); const K2: K = K::B; const K3: K = K::S("ab");
const S1: S = S { a: 1, o: Some(&700), b: None }; const OO: Option<Option<&str>> = Some(None); const O3: [Option<&str>; 3] = [Some("x"), None, Some("")];
const fn len(o: Option<&str>) -> usize { match o { None => 100, Some(s) => s.len() } }
const fn k(x: &K) -> usize { match x { K::R(r) => **r as usize, K::A => 20, K::B => 30, K::S(s) => 40 + s.len() } }
const fn set(mut x: Option<&'static u8>, y: Option<&'static u8>) -> Option<&'static u8> { if x.is_some() { x = None; } else { x = y; } x }
const fn mk<T: Copy>(x: T, b: bool) -> Option<Option<T>> { if b { Some(Some(x)) } else { Some(None) } }
const fn has<T: Copy>(x: &Option<Option<T>>) -> u8 { match x { None => 0, Some(None) => 1, Some(Some(_)) => 2 } }
const L: [usize; 7] = [len(O3[0]), len(O3[1]), len(O3[2]), k(&K1), k(&K2), k(&K3), k(&K::A)];
const G: [u8; 6] = [has(&mk(1u8, true)), has(&mk(true, false)), has(&mk("a", true)), has(&mk('a', false)), has::<bool>(&None), has(&mk(f as fn(), true))];
static ST: [Option<&u8>; 3] = [set(None, Some(&X)), set(Some(&X), Some(&X)), set(None, None)];
const fn f() {}
const E: Result<&u8, bool> = Err(true); const E2: Result<&u8, bool> = Ok(&4); const U: [u8; match E { Ok(_) => 1, Err(_) => 2 }] = [1; 2];
fn pat(o: Option<&u8>) -> u64 { match o { R => 1, N => 2, _ => 3 } }
fn kp(x: K) -> u64 { match x { K1 => 1, K2 => 2, K3 => 3, _ => 4 } }
fn sp(x: S) -> u64 { match x { S1 => 1, S { o: None, .. } => 2, _ => 3 } }
fn op(x: Option<Option<&str>>) -> u64 { match x { OO => 1, None => 2, Some(Some("q")) => 3, _ => 4 } }
struct T<A>(A); impl<A: 'static> T<A> { const N: Option<&'static A> = None; const Z: Option<fn(A) -> usize> = Some(g::<A>); const Q: Option<Option<fn(A) -> usize>> = Some(None); } fn g<A>(_: A) -> usize { std::mem::size_of::<A>() }
fn gen<A: 'static>(a: A) -> u64 { let x = if T::<A>::N.is_none() { 10 } else { 0 }; let y = if let Some(None) = T::<A>::Q { 100 } else { 0 }; x + y + T::<A>::Z.unwrap()(a) as u64 }
fn main() {
    for x in L.iter() { p(*x as u64); } for x in G.iter() { p(*x as u64); } for x in ST.iter() { p(match x { Some(v) => **v as u64, None => 0 }); } p(U.len() as u64);
    p(pat(Some(&9))); p(pat(None)); p(pat(Some(&8))); p(kp(K::R(&3))); p(kp(K::R(&4))); p(kp(K::A)); p(kp(K::B)); p(kp(K::S("ab"))); p(kp(K::S("ac")));
    p(sp(S { a: 1, o: Some(&700), b: None })); p(sp(S { a: 1, o: None, b: None })); p(sp(S { a: 1, o: Some(&700), b: Some(true) })); p(sp(S { a: 1, o: Some(&701), b: None }));
    p(op(Some(None))); p(op(None)); p(op(Some(Some("q")))); p(op(Some(Some("r")))); p(gen(1u8)); p(gen("a".len() as u32)); p(gen(()));
    match E2 { Ok(x) => p(*x as u64), Err(_) => p(0) } p((E == Err(true)) as u64); p((K1 == K::R(&3)) as u64); p((K2 == K3) as u64); p((S1 == S { a: 1, o: Some(&700), b: None }) as u64);
}
