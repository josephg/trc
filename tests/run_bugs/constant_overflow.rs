// Borrowed constants in which an operator overflows: the place panics, and only if it is reached.
#![allow(arithmetic_overflow, warnings)]
mod m { pub const K: i32 = 1; pub const W: i128 = i128::MAX; pub const P: (u8, i64) = (255, i64::MIN); }
trait T { const N: u8; const B: u128; }
impl T for u8 { const N: u8 = 255; const B: u128 = !0; } impl T for u16 { const N: u8 = 254; const B: u128 = 4; }
fn a() -> &'static i32 { &(i32::MAX + m::K) }
fn b() -> &'static i128 { &(m::W + 1) }
fn c() -> &'static u8 { &(m::P.0 + 1) }
fn d() -> &'static i64 { &-m::P.1 }
fn e() -> &'static (u8, [u32; 2]) { &(1, [0 - 1, 2]) }
fn f<X: T>() -> &'static u8 { &(X::N + 1) }
fn g<X: T>() -> &'static u128 { &(X::B + 1) }
fn h<X: T>() -> &'static u8 { &(200 << X::N) }
fn i<X: T>(n: bool) -> u8 { let r = &(X::N + 1); if n { *r } else { *r / 2 } }
fn j(n: u32) -> i32 { let mut s = 0; for k in 0..n { let p = if k > 9 { &(i32::MAX + m::K) } else { &(i32::MIN + 1) }; s ^= *p; } s }
fn k(n: u32) -> u32 { match n { 0 => 1, 1 => *&(0u32 - 1), _ => n } }
fn run(n: u32) { match n { 0 => { a(); } 1 => { b(); } 2 => { c(); } 3 => { d(); } 4 => { e(); } 5 => { f::<u8>(); } 6 => { g::<u8>(); } 7 => { h::<u16>(); } 8 => { i::<u8>(true); } 9 => { j(12); } 10 => { k(1); } _ => {} } }
fn main() {
    assert!(*f::<u16>() == 255 && *g::<u16>() == 5 && i::<u16>(false) == 127 && k(0) == 1 && k(7) == 7 && j(3) == i32::MIN + 1);
    run(WHICH);
}
const WHICH: u32 = 99;
