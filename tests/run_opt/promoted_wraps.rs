// flags: -C overflow-checks=off
// Operators in borrowed constants that become statics: they wrap where the fn around them does; in the body of a constant they do not.
#![allow(arithmetic_overflow, warnings)]
trait T { const N: u8; const B: u128; const S: i64; } struct A; impl T for A { const N: u8 = 255; const B: u128 = !0; const S: i64 = i64::MIN; }
const K: i32 = 1; const W: i128 = i128::MAX; const M: i128 = i128::MIN; const P: (u8, i64) = (255, i64::MIN);
fn a() -> [&'static i32; 4] { [&(i32::MAX + K), &(i32::MIN - K), &(i32::MAX * (K + 1)), &(K << 33)] }
fn b() -> [&'static i128; 5] { [&(W + 1), &(M - 1), &(W * 3), &-M, &(W >> 129)] }
fn c() -> (&'static u8, &'static i64, &'static (u8, [u32; 2])) { (&(P.0 + 1), &-P.1, &(1, [0 - 1, 2])) }
fn g<X: T>() -> (&'static u8, &'static u8, &'static u128, &'static u128, &'static u128, &'static i64) { (&(X::N + 1), &(200 << X::N), &(X::B + 1), &(X::B * 3), &(5 << X::N), &-X::S) }
fn main() { println!("{:?}\n{:?}\n{:?}\n{:?}", a(), b(), c(), g::<A>()); }
