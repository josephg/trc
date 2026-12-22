// Builtin methods as fn values, methods of one name for different arguments.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// fn values
mod s0 {
use super::*;
fn ap<T, U, F: Fn(T) -> U>(f: F, x: T) -> U { f(x) } fn ap2<T, U, V, F: Fn(T, U) -> V>(f: F, x: T, y: U) -> V { f(x, y) }
pub fn main() { say(ap(i64::wrapping_neg, 5)); say(ap2(i64::wrapping_add, 5, 6)); say(ap2(u8::wrapping_mul, 50, 6) as i64); let f: fn(i64, i64) -> i64 = i64::wrapping_sub; say(f(3, 4)); let g = i32::wrapping_add; say(g(3, 4) as i64); let l = [i64::wrapping_add as fn(i64, i64) -> i64, i64::wrapping_mul]; say(l[1](6, 7)); }
}
// fn value size
mod s1 {
use super::*;
fn sz<T>(x: T) -> i64 { core::mem::size_of::<T>() as i64 } pub fn main() { say(sz(i64::wrapping_neg)); }
}
// fn value str len
mod s2 {
use super::*;
fn ap<T, U, F: Fn(T) -> U>(f: F, x: T) -> U { f(x) } pub fn main() { say(ap(str::len, "abc") as i64); }
}
// fn value ptr
mod s3 {
use super::*;
fn ap<T, U, F: Fn(T) -> U>(f: F, x: T) -> U { f(x) } pub fn main() { let x = 3u8; say(ap(<*const u8>::is_null, &x as *const u8) as i64); }
}
// fn value called through path
mod s4 {
use super::*;
pub fn main() { say(i64::wrapping_neg(3)); say(<i64>::wrapping_neg(3)); let f = <i64>::wrapping_neg; say(f(3)); let g = <[u8]>::len; say(g(&[1u8, 2, 3]) as i64); }
}
// fn value copy eq
mod s5 {
use super::*;
pub fn main() { let f = u8::wrapping_add; let g = f; say(f(1, 2) as i64 + g(3, 4) as i64); let h = |k: fn(u8, u8) -> u8| k(200, 100); say(h(f) as i64); say(h(u8::wrapping_sub) as i64); }
}
// fn value generic
mod s6 {
use super::*;
fn neg<T: N>(x: T) -> T { T::n()(x) } trait N: Sized { fn n() -> fn(Self) -> Self; } impl N for i64 { fn n() -> fn(i64) -> i64 { i64::wrapping_neg } } impl N for i8 { fn n() -> fn(i8) -> i8 { i8::wrapping_neg } } pub fn main() { say(neg(4i64)); say(neg(-128i8) as i64); }
}
// fn value const
mod s7 {
use super::*;
const F: fn(i64) -> i64 = i64::wrapping_neg; struct T { f: fn(u8, u8) -> u8 } static L: [T; 2] = [T { f: u8::wrapping_add }, T { f: u8::wrapping_sub }]; pub fn main() { say(F(4)); say((L[1].f)(1, 2) as i64); }
}
// trait of same name
mod s8 {
use super::*;
trait X { fn wrapping_neg(self) -> i64; fn len(&self) -> i64; } impl X for i64 { fn wrapping_neg(self) -> i64 { 77 } fn len(&self) -> i64 { 78 } } pub fn main() { let f = i64::wrapping_neg; say(f(1)); let g = <i64 as X>::wrapping_neg; say(g(1)); let h = i64::len; say(h(&1)); }
}
// more types
mod s9 {
use super::*;
fn ap<T, U, F: Fn(T) -> U>(f: F, x: T) -> U { f(x) } type B = u8; pub fn main() { let f = B::wrapping_add; say(f(250, 10) as i64); say(ap(str::as_bytes, "abc")[1] as i64); let g = <[u16]>::len; say(g(&[1u16, 2][..]) as i64); say(ap(usize::wrapping_neg, 1usize) as i64); let mut s = 0i8; let l: [fn(i8, i8) -> i8; 3] = [i8::wrapping_add, i8::wrapping_mul, i8::wrapping_sub]; for i in 0..3usize { s = l[i](s, 100); say(s as i64); } }
}
// two impls
mod s10 {
use super::*;
struct P<T>(T); impl P<u8> { fn f(&self) -> i64 { 1 } fn g() -> i64 { 10 } } impl P<u16> { fn f(&self) -> i64 { 2 } fn g() -> i64 { 20 } } pub fn main() { say(P(1u8).f()); say(P(1u16).f()); say(P::<u8>::g()); say(P::<u16>::g()); say(<P<u16>>::g()); let h = P::<u8>::f; say(h(&P(3))); }
}
// different signatures
mod s11 {
use super::*;
struct P<T>(T); impl P<u8> { fn f(&self, x: i64) -> i64 { x } } impl P<u16> { fn f(self) -> u8 { 2 } } impl<T> P<(T, u8)> { fn f(&mut self, a: u8, b: u8) -> i64 { (a + b) as i64 } } pub fn main() { say(P(1u8).f(5)); say(P(1u16).f() as i64); say(P((1u8, 2u8)).f(3, 4)); }
}
// literal receiver
mod s12 {
use super::*;
struct P<T>(T); impl P<u8> { fn f(&self) -> i64 { 1 } } impl P<bool> { fn f(&self) -> i64 { 2 } } pub fn main() { say(P(1).f()); }
}
// later type
mod s13 {
use super::*;
struct P<T>(T); impl P<u8> { fn f(&self) -> i64 { 1 } } impl P<u16> { fn f(&self) -> i64 { 2 } } pub fn main() { let mut x = P(1); x.0 = 3u16; say(x.f()); }
}
// generic args partially
mod s14 {
use super::*;
struct P<A, B>(A, B); impl<T> P<T, u8> { fn f(&self) -> i64 { core::mem::size_of::<T>() as i64 } } impl<T> P<T, u16> { fn f(&self) -> i64 { 100 } } pub fn main() { say(P(1i64, 2u8).f()); say(P(1i64, 2u16).f()); }
}
// consts
mod s15 {
use super::*;
struct P<T>(T); impl P<u8> { const C: i64 = 1; } impl P<u16> { const C: i64 = 2; } pub fn main() { say(P::<u8>::C); say(P::<u16>::C); }
}
// const and fn
mod s16 {
use super::*;
struct P<T>(T); impl P<u8> { const C: i64 = 1; } impl P<u16> { fn C() -> i64 { 2 } } pub fn main() { say(P::<u8>::C); say(P::<u16>::C()); }
}
// with trait of same name
mod s17 {
use super::*;
struct P<T>(T); trait X { fn f(&self) -> i64; } impl<T> X for P<T> { fn f(&self) -> i64 { 9 } } impl P<u8> { fn f(&self) -> i64 { 1 } } impl P<u16> { fn f(&self) -> i64 { 2 } } pub fn main() { say(P(1u8).f()); say(P(1u16).f()); say(P(1i64).f()); }
}
// one impl with trait of same name
mod s18 {
use super::*;
struct P<T>(T); trait X { fn f(&self) -> i64; } impl<T> X for P<T> { fn f(&self) -> i64 { 9 } } impl P<u8> { fn f(&self) -> i64 { 1 } } pub fn main() { say(P(1u8).f()); say(P(1i64).f()); let mut x = P(3); say(x.f()); }
}
// within generic fn
mod s19 {
use super::*;
struct P<T>(T); impl P<u8> { fn f(&self) -> i64 { 1 } } impl P<u16> { fn f(&self) -> i64 { 2 } } impl<T> P<(T, T)> { fn f(&self) -> i64 { 3 } fn h(&self) -> i64 { self.f() + self.0.k() } } trait K { fn k(&self) -> i64; } impl<T> K for (T, T) { fn k(&self) -> i64 { 4 } } fn g<T>(x: P<(T, T)>) -> i64 { x.f() + x.h() } pub fn main() { say(g(P((1u8, 2)))); }
}
// different in module and refs
mod s20 {
use super::*;
struct P<T>(T); mod m { use super::P; impl P<&u8> { pub fn f(&self) -> i64 { *self.0 as i64 } } impl P<&mut u8> { pub fn f(&self) -> i64 { 50 } } impl P<[u8; 2]> { pub fn f(&self) -> i64 { 51 } } impl P<[u8; 3]> { pub fn f(&self) -> i64 { 52 } } impl P<fn(u8)> { pub fn f(&self) -> i64 { 53 } } } fn n(x: u8) {} pub fn main() { let mut a = 7u8; say(P(&a).f()); say(P(&mut a).f()); say(P([1u8; 2]).f()); say(P([1u8; 3]).f()); say(P(n as fn(u8)).f()); }
}
fn main() {
    s0::main(); ch(10);
    s1::main(); ch(10);
    s2::main(); ch(10);
    s3::main(); ch(10);
    s4::main(); ch(10);
    s5::main(); ch(10);
    s6::main(); ch(10);
    s7::main(); ch(10);
    s8::main(); ch(10);
    s9::main(); ch(10);
    s10::main(); ch(10);
    s11::main(); ch(10);
    s12::main(); ch(10);
    s13::main(); ch(10);
    s14::main(); ch(10);
    s15::main(); ch(10);
    s16::main(); ch(10);
    s17::main(); ch(10);
    s18::main(); ch(10);
    s19::main(); ch(10);
    s20::main(); ch(10);
}
