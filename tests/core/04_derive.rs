extern "C" { fn putchar(c: i32) -> i32; }
fn put(c: u8) { unsafe { putchar(c as i32); } }
fn dig(n: u64) { if n >= 10 { dig(n / 10); } put(b'0' + (n % 10) as u8); }
fn pr(n: i64) { if n < 0 { put(b'-'); dig((n as u64).wrapping_neg()); } else { dig(n as u64); } put(b' '); }
fn pb(b: bool) { pr(b as i64); }
fn nl() { put(b'\n'); }
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Kind { A, B, C }
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
struct S { a: u32, b: (i8, bool), c: Option<u16> }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum T<X> { None, One(X), Two { a: X, k: Kind } }
#[derive(Default, Clone, Copy, PartialEq)]
struct Unit;
#[derive(Default, PartialEq, Clone)]
struct G<A, B> { a: A, b: Option<B>, u: Unit }
struct H(u64);
impl Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = self.0.wrapping_mul(31).wrapping_add(*x as u64); } } }
fn o(c: Ordering) { put(match c { Ordering::Less => b'<', Ordering::Equal => b'=', Ordering::Greater => b'>' }); }
fn same<T: Hash>(a: &T, b: &T) -> bool { let mut x = H(1); a.hash(&mut x); let mut y = H(1); b.hash(&mut y); x.finish() == y.finish() }
fn all<T: Ord + Hash>(a: &T, b: &T) { pb(a == b); pb(a != b); pb(a < b); pb(a >= b); o(a.cmp(b)); o(b.partial_cmp(a).unwrap()); pb(same(a, a)); pb(same(a, b)); nl(); }
fn main() {
    let l = [Kind::A, Kind::B, Kind::C]; let mut i = 0; while i < 3 { let mut j = 0; while j < 3 { all(&l[i], &l[j]); pb(l[i] == l[j]); pb(l[i] < l[j]); j += 1; } i += 1; } nl();
    let s = S { a: 1, b: (2, true), c: Some(3) }; let mut t = s.clone(); all(&s, &t); t.c = None; all(&s, &t); t.b.0 = 3; all(&s, &t); t.a = 0; all(&s, &t);
    let l = [T::None, T::One(1u8), T::One(2), T::Two { a: 1, k: Kind::A }, T::Two { a: 1, k: Kind::C }]; let mut i = 0; while i < 5 { let mut j = 0; while j < 5 { all(&l[i], &l[j]); j += 1; } i += 1; }
    let d = S::default(); pr(d.a as i64); pr(d.b.0 as i64); pb(d.b.1); pb(d.c.is_none()); nl();
    let g: G<u8, i32> = Default::default(); pb(g == g.clone()); pr(g.a as i64); pb(g.u == Unit); nl();
    pb((1, 2) < (1, 3)); pb([1, 2] == [1, 2]); pb("ab" == "ab"); pb("ab" != "abc"); pb("ab" < "b"); pr(3.max(7)); pr(std::cmp::min(3, 7)); nl();
}
