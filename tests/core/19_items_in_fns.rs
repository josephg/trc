// Items in fns: all kinds, their scope, what they hide.
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: i32) { if n < 0 { p(b'-'); num(-n); return; } if n > 9 { num(n / 10); } p(b'0' + (n % 10) as u8); }
fn say(n: i32) { num(n); p(b' '); }
fn helper() -> i32 { 1 }
mod other { pub fn helper() -> i32 { 50 } pub const K: i32 = 51; pub mod deep { pub fn f() -> i32 { 52 } } pub trait Tw { fn tw(&self) -> i32; } impl Tw for i32 { fn tw(&self) -> i32 { *self * 2 } } }
const OUT: i32 = 7;
fn shadow() {
    say(helper());                       // the inner one, defined below
    fn helper() -> i32 { 2 }
    { say(helper()); fn helper() -> i32 { 3 } say(helper()); { say(helper()); const OUT: i32 = 8; say(OUT); } }
    say(OUT); say(helper()); say(self::helper()); say(crate::helper());
    let helper = 5; say(helper); { say(helper()); fn helper() -> i32 { 6 } } say(helper);
}
fn kinds() -> i32 {
    struct S { a: i32, b: T } #[derive(Clone, Copy, PartialEq)] struct T(i32); struct U; enum E { A, B(i32), C { x: i32 } }
    impl S { const N: i32 = 3; fn new(a: i32) -> S { S { a, b: T(a + 1) } } fn sum(&self) -> i32 { self.a + self.b.0 + Self::N } }
    trait Area { const Z: i32 = 2; fn area(&self) -> i32; fn twice(&self) -> i32 { fn two() -> i32 { 2 } self.area() * two() * Self::Z } }
    impl Area for S { fn area(&self) -> i32 { struct Q(i32); let q = Q(self.a); q.0 * self.b.0 } } impl Area for U { const Z: i32 = 1; fn area(&self) -> i32 { 9 } }
    static mut COUNT: i32 = 0; static TEN: i32 = 10; const F: i32 = OUT * 2; type A = S; use other::{helper as h, K}; use other::deep;
    mod m { use super::OUT; pub fn f() -> i32 { OUT + g() } fn g() -> i32 { 100 } pub mod n { pub fn up() -> i32 { super::g() + super::super::helper() } } }
    let s = A::new(4); say(s.sum()); say(s.area()); say(s.twice()); say(U.twice()); unsafe { COUNT += TEN; COUNT += 1; say(COUNT); } say(F); say(h() + K); say(deep::f()); say(m::f()); say(m::n::up()); if T(1) == T(1) { say(1); }
    let e = [E::A, E::B(4), E::C { x: 5 }]; let mut t = 0; let mut i = 0; while i < 3 { t += match &e[i] { E::A => 1, E::B(x) => *x, E::C { x } => *x }; i += 1; } say(t);
    use E::*; let c = match B(3) { A => 0, B(n) => n, C { x } => x }; say(c); OUT
}
fn gen<T: Copy>(x: T) -> T { fn id<U>(u: U) -> U { u } struct W<V>(V); impl<V: Copy> W<V> { fn get(&self) -> V { self.0 } } id(W(x).get()) }
fn traits() { { use other::Tw; say(4.tw()); } trait Loc { fn loc(self) -> i32; } impl Loc for i32 { fn loc(self) -> i32 { self + 1 } } say(4i32.loc()); }
fn rec(n: i32) -> i32 { fn go(n: i32, acc: i32) -> i32 { if n == 0 { acc } else { go(n - 1, acc + n) } } go(n, 0) }
fn clos() { let k = 3; let f = |x: i32| { fn add(a: i32, b: i32) -> i32 { a + b } const M: i32 = 10; add(x, k) * M }; say(f(1)); let v = { static S: [i32; 3] = [1, 2, 3]; &S }; say(v[2]); }
fn mac() { macro_rules! sq { ($x:expr) => { $x * $x } } fn f(x: i32) -> i32 { sq!(x) } say(f(5)); say(sq!(3)); { macro_rules! sq { ($x:expr) => { $x + 1 } } fn g() -> i32 { sq!(6) } say(g()); } say(sq!(4)); }
const BLK: i32 = { const A: i32 = 4; fn _unused() {} A * A };
static ST: i32 = { struct Z(i32); const Q: Z = Z(3); Q.0 };
struct H; impl H { fn m(&self) -> i32 { fn m() -> i32 { 77 } m() } } impl Drop for H { fn drop(&mut self) { fn bye() { p(b'~'); } bye(); } }
macro_rules! mk { ($n:ident, $v:expr) => { fn $n() -> i32 { fn inner() -> i32 { $v } inner() + 1 } } } mk!(made, 41);
fn tail() -> i32 { #[allow(dead_code)] fn a() -> i32 { 1 } pub(crate) fn b() -> i32 { a() + 1 } #[cfg(any())] fn c() { nonsense } unsafe fn d() -> i32 { 3 } extern "C" fn e(x: i32) -> i32 { x } unsafe { d() + e(b()) } }
fn main() {
    shadow(); p(10); say(kinds()); p(10); say(gen(3)); say(gen(4u8) as i32); traits(); say(rec(10)); clos(); mac(); say(BLK); say(ST); say(H.m()); say(made()); say(tail()); p(10);
    extern "C" { fn abs(x: i32) -> i32; } say(unsafe { abs(-3) }); if true { fn z() -> i32 { 12 } say(z()) } else { fn z() {} z() } match 1 { 1 => { use other::helper; say(helper()) } _ => {} } p(10);
}
