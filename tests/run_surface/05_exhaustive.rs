#![allow(dead_code, unused, unreachable_patterns)]
extern "C" { fn putchar(c: i32) -> i32; }
fn out(n: i32) { if n > 9 { out(n / 10); } unsafe { putchar(48 + n % 10); } }
fn o(n: i32) { out(n); unsafe { putchar(32); } }
#[derive(Clone, Copy)] enum E { A, B(u8), C { x: bool, y: u8 } }
enum O<T> { S(T), N }
enum R<T, U> { Ok(T), Err(U) }
#[derive(Clone, Copy)] enum V {}
#[derive(Clone, Copy)] struct Z(V, u8);
mod m { pub struct Hid { pub a: u8, b: super::V } pub struct Vis { pub b: super::V } pub fn f() -> super::O<Hid> { super::O::N } }
#[derive(Clone, Copy)] struct Big([u64; 9]);
#[derive(Clone, Copy)] struct S { a: bool, b: E }
const K: u8 = 128;
fn e(x: E) -> i32 { match x { E::B(0..=100) => 1, E::A => 2, E::C { x: true, .. } => 3, E::B(K..) => 4, E::C { y: 0, x: false } => 5, E::C { y: 1.., .. } => 6, E::B(101..K) => 7 } }
fn b(a: bool, b: bool, c: bool) -> i32 { match (a, b, c) { (true, _, false) => 1, (_, true, true) => 2, (false, false, _) => 3, (_, false, true) => 4, (false, true, false) => 5 } }
fn i(x: i8) -> i32 { match x { -128..=-1 => 1, 0 => 2, 1..=126 => 3, 127 => 4 } }
fn i6(x: i64, y: u64) -> i32 { match (x, y) { (i64::MIN..0, 0..=0xffff_ffff_ffff_ffff) => 1, (0.., 0) => 2, (0..=i64::MAX, 1..) => 3 } }
fn c(x: char) -> i32 { match x { '\0'..='\u{d7ff}' => 1, '\u{e000}'..='\u{10ffff}' => 2 } }
fn us(x: usize, y: isize) -> i32 { match (x, y) { (0..5, ..0) => 1, (5.., ..0) => 2, (_, 0..) => 3 } }
fn sl(x: &[bool]) -> i32 { match x { [] => 0, [true, .., false] => 1, [false, ..] => 2, [.., true] => 3, [false] | [true, false] => 4 } }
fn ar(x: [bool; 3]) -> i32 { match x { [true, ..] => 1, [.., true] => 2, [false, _, false] => 3 } }
fn ar0(x: [u8; 0]) -> i32 { match x { [] => 1 } }
fn big(x: &[u8; 100000]) -> i32 { match x { [1, ..] => 1, [.., 2] => 2, [r @ ..] => 3 } }
fn refs(x: &&O<&bool>) -> i32 { match x { O::S(true) => 1, O::S(false) => 2, O::N => 3 } }
fn nev(x: O<V>) -> i32 { match x { O::N => 1 } }
fn nev2(x: R<Big, V>) -> u64 { match x { R::Ok(b) => b.0[8] } }
fn nev3(x: R<u8, !>) -> u8 { let R::Ok(b) = x; b }
fn nev4(R::Ok(b): R<Big, V>) -> u64 { b.0[0] }
fn nev5(x: O<(u8, V)>) { let O::N = x; }
fn nev6(x: O<[V; 2]>) { let O::N = x; let f = |O::N: O<V>| 1; f(O::N); }
fn nev7(x: V) -> i32 { match x {} }
fn nev8(x: &V) -> i32 { match *x {} }
fn nev9(x: O<Z>) { let O::N = x; }
fn hid(x: O<m::Hid>) -> i32 { match x { O::N => 1, O::S(m::Hid { a, .. }) => 2 } }
fn vis(x: O<m::Vis>) -> i32 { match x { O::N => 1 } }
fn emp(x: O<[V; 0]>) -> i32 { match x { O::N => 1, O::S([]) => 2 } }
fn slv(x: &[V]) -> i32 { match x { [] => 1, [_, ..] => 2 } }
fn gen<T>(x: (O<T>, bool)) -> i32 { match x { (O::S(_), true) => 1, (O::N, _) => 2, (O::S(ref t), false) => 3 } }
fn st(x: &str, y: bool) -> i32 { match (x, y) { ("a", true) => 1, (_, false) => 2, ("b", _) => 3, (_, true) => 4 } }
fn by(x: &[u8; 1]) -> i32 { match x { b"a" => 1, [0..=96 | 98..] => 2, b"a" => 3 } }
fn strct(x: S) -> i32 { match x { S { a: true, .. } => 1, S { b: E::A | E::B(_), .. } => 2, S { a, b: E::C { .. } } => 3 } }
fn orr(x: (O<bool>, bool)) -> i32 { match x { (O::S(true | false) | O::N, true) => 1, (O::S(_) | O::N, false) => 2 } }
fn irr(x: O<u8>) -> i32 { let (O::S(_) | O::N) = x; let (R::Ok(a) | R::Err(a)): R<i32, i32> = R::Err(3); a }
fn grd(x: O<i32>) -> i32 { match x { O::S(n) if n > 3 => n, O::S(0 | 1) => 7, O::S(..=-1 | 2..) => 8, O::N => 9 } }
fn unit(x: ()) -> i32 { match x { () => 1 } }
fn cl() -> i32 { let v = (true, 3u8); let f = || match v { (true, 0..=9) => 1, (true, 10..) => 2, (false, n) => n as i32 }; f() }
fn atb(x: (bool, bool)) -> i32 { match x { y @ (true, _) => y.1 as i32, (z @ false, w @ (true | false)) => 5 } }
fn late() -> i32 { let mut x = O::N; let r = match x { O::S(0..=127) => 1, O::S(128..) => 2, O::N => 3 }; x = O::S(3u8); r }
fn main() {
    o(e(E::A)); o(e(E::B(3))); o(e(E::B(120))); o(e(E::B(200))); o(e(E::C { x: false, y: 0 })); o(e(E::C { x: false, y: 4 })); o(e(E::C { x: true, y: 4 }));
    for x in 0..8 { o(b(x & 4 != 0, x & 2 != 0, x & 1 != 0)); }
    o(i(-128)); o(i(0)); o(i(5)); o(i(127)); o(i6(-3, 5)); o(i6(3, 0)); o(i6(0, 1)); o(c('a')); o(c('\u{ffff}')); o(us(3, -1)); o(us(6, -1)); o(us(6, 1));
    o(sl(&[])); o(sl(&[true, true, false])); o(sl(&[false])); o(sl(&[true])); o(sl(&[true, false]));
    o(ar([false, true, false])); o(ar([false, true, true])); o(ar0([])); o(refs(&&O::S(&false))); o(nev(O::N)); o(nev2(R::Ok(Big([4; 9]))) as i32); o(nev3(R::Ok(6)) as i32); o(nev4(R::Ok(Big([7; 9]))) as i32);
    nev5(O::N); nev6(O::N); nev9(O::N); o(hid(m::f())); o(emp(O::S([]))); o(slv(&[])); o(gen((O::S(1), false))); o(gen::<u8>((O::N, false)));
    o(st("a", true)); o(st("b", true)); o(st("b", false)); o(st("c", true)); o(by(b"a")); o(by(b"b")); o(strct(S { a: false, b: E::A })); o(orr((O::N, false))); o(irr(O::N)); o(grd(O::S(9))); o(grd(O::S(2))); o(grd(O::S(1))); o(unit(())); o(cl()); o(atb((true, true))); o(atb((false, true))); o(late());
}
