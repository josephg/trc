//@ a.rs
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)] pub struct P { pub x: i32, y: u8 }
#[derive(Clone, PartialEq, PartialOrd, Default)] pub struct G<T>(pub T);
#[derive(PartialEq, Clone, Copy)] pub enum E { A, B(i32) }
pub struct H(pub u64);
impl Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { let mut i = 0; while i < b.len() { self.0 = self.0.wrapping_mul(31).wrapping_add(b[i] as u64); i += 1; } } }
impl P { pub fn new(x: i32, y: u8) -> P { P { x, y } } }
pub fn hash<T: Hash>(t: &T) -> u64 { let mut h = H(7); t.hash(&mut h); h.finish() }
pub fn half(x: i32) -> Option<i32> { if x % 2 == 0 { Some(x / 2) } else { None } }
pub fn twice(x: i32) -> Option<i32> { let y = half(x)?; half(y) }
pub fn odd(x: i32) -> Result<i32, E> { if x % 2 != 0 { Ok(x) } else { Err(E::B(x)) } }
pub fn evens(l: &[i32]) -> impl_iter::Evens<'_> { impl_iter::Evens { l, i: 0 } }
pub mod impl_iter { pub struct Evens<'a> { pub(crate) l: &'a [i32], pub(crate) i: usize } impl<'a> Iterator for Evens<'a> { type Item = i32; fn next(&mut self) -> Option<i32> { while self.i < self.l.len() { self.i += 1; if self.l[self.i - 1] % 2 == 0 { return Some(self.l[self.i - 1]); } } None } } }
pub fn less<T: PartialOrd>(a: &T, b: &T) -> bool { a.partial_cmp(b) == Some(Ordering::Less) }
#[macro_export] macro_rules! some { ($e:expr) => { Some($e) } }
//@ b.rs: a
#[derive(PartialEq, Clone, Copy, PartialOrd)] pub struct Q(pub a::P, pub Option<i32>);
pub fn sum(l: &[i32]) -> i32 { let mut s = 0; for x in a::evens(l) { s += x; } s }
pub fn get(x: i32) -> Result<i32, a::E> { let y = a::odd(x)?; Ok(y + 1) }
//@ main.rs: a b io
extern crate core as c;
extern crate std;
use a::{E, G, P};
#[derive(Hash)] struct W(u8, i32);
struct V(i32);
impl core::ops::Add<P> for V { type Output = i32; fn add(self, p: P) -> i32 { self.0 + p.x } }
fn main() {
    io::n((a::hash(&W(1, 2)) == a::hash(&(1u8, 2i32))) as i64);
    let (p, q) = (P::new(1, 2), P::new(1, 3));
    io::n((p == q) as i64); io::n((p < q) as i64); io::n((p.max(q) == q) as i64); io::n((P::default().x) as i64);
    io::n((a::hash(&p) == a::hash(&p.clone())) as i64); io::n((a::hash(&p) == a::hash(&q)) as i64);
    io::n((G(5) == G(5).clone()) as i64); io::n(a::less(&G(1), &G(2)) as i64); io::n(G::<i32>::default().0 as i64);
    io::n(a::twice(12).unwrap() as i64); io::n(a::twice(6).is_none() as i64); io::n(a::twice(6).unwrap_or(-1) as i64);
    io::n(b::sum(&[1, 2, 3, 4]) as i64); io::n(a::evens(&[2, 4, 5]).map(|x| x * 10).fold(0, |a, b| a + b) as i64);
    io::n(match b::get(4) { Err(E::B(x)) => x, Err(E::A) => -1, Ok(x) => x * 100 } as i64); io::n((b::get(3) == Ok(4)) as i64);
    let x = b::Q(p, Some(1)); io::n((x == b::Q(p, None)) as i64); io::n((x > b::Q(p, None)) as i64);
    io::n((V(4) + p) as i64); io::n((a::some!(3) == c::option::Option::Some(3)) as i64); io::n(::std::cmp::min(4, 3) as i64);
}
//@ expected
1
0
1
1
0
1
0
1
1
0
3
1
-1
6
60
4
1
0
1
5
1
3
