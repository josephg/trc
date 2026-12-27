// Where a fn that asks for its caller was called from, if a derive wrote the call: not at what the same thread of the compiler read before.
use std::panic::Location; use std::hash::*;
static mut LOG: Vec<(u32, u32)> = vec![];
fn list() -> &'static mut Vec<(u32, u32)> { unsafe { &mut *(&raw mut LOG) } }
fn log(l: &Location) { if l.file() == file!() { list().push((l.line(), l.column())); } }
pub struct T(u8);
impl PartialEq for T { #[track_caller] fn eq(&self, o: &T) -> bool { log(Location::caller()); self.0 == o.0 } }
impl PartialOrd for T { #[track_caller] fn partial_cmp(&self, o: &T) -> Option<std::cmp::Ordering> { log(Location::caller()); self.0.partial_cmp(&o.0) } }
impl Clone for T { fn clone(&self) -> T { T(self.0) } }
impl Hash for T { #[track_caller] fn hash<H: Hasher>(&self, h: &mut H) { log(Location::caller()); h.write_u8(self.0) } }
impl Default for T { #[track_caller] fn default() -> T { log(Location::caller()); T(3) } }
struct H(u64); impl Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = self.0 * 31 % 1000003 + *x as u64; } } }
#[derive(::std::clone::Clone, std::cmp::PartialEq, PartialOrd, Hash, Default)] pub(crate) struct A { a: u8, t: T }
#[derive(Clone, PartialEq,
    PartialOrd, Hash, Default)]
struct G<X> { t: X, u: T }
#[derive(Clone, PartialEq, PartialOrd, Hash)] enum E<X> { P(X, u8), Q { t: T } }
macro_rules! m { ($n:ident) => { #[derive(Clone, PartialEq)] struct $n(T); } }
m! { M }
fn show(what: &str) { println!("{what}: {:?}", std::mem::take(list())); }
fn all<X: Clone + PartialEq + PartialOrd + Hash>(n: &str, x: &X) {
    println!("{n}"); let y = x.clone(); if !n.starts_with('E') { let _ = *x == y; show("eq"); } let _ = x.partial_cmp(&y); show("partial_cmp");
    let mut h = H(1); x.hash(&mut h); show("hash");
}
macro_rules! many { ($($n:ident)*) => { $( mod $n { #[derive(PartialEq, PartialOrd, Hash)] pub struct S<A>(pub A, pub super::T, pub Vec<super::T>); pub fn f(v: &[u32]) -> u32 { let mut s = 0; for i in 0..v.len() { s += v[i] / v[0]; } let a = S(v[0], super::T(1), vec![super::T(2)]); s + (a == a) as u32 + (a < a) as u32 } } )*
    fn sum() -> u32 { 0 $( + $n::f(&[1, 2]) )* } } }
many! { a b c d e f g h i j k l m n o p q r s t u v w x y z a1 b1 c1 d1 e1 f1 g1 h1 i1 j1 k1 l1 m1 n1 o1 p1 q1 r1 s1 t1 u1 v1 w1 x1 y1 z1 }
#[inline(always)] #[track_caller] fn place(x: Option<u32>) -> u32 { match x { Some(x) => x, None => std::panic::Location::caller().line() } }
fn main() {
    println!("{}", sum()); let mut l = std::mem::take(list()); println!("{}", l.len()); l.dedup(); println!("{l:?}");
    let a = A::default(); show("default"); all("A", &a);
    let g = G::<T>::default(); show("default"); all("G", &g); all("E", &E::P(T(1), 2)); all("E", &E::<T>::Q { t: T(1) });
    let m = M(T(1)); let n = m.clone(); let _ = m == n; show("eq");
    println!("{} {}", place(Some(1)), place(None));
}
// prints places
