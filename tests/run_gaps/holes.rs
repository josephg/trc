// `_` inside written types.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// tuple
mod s0 {
use super::*;
pub fn main() { let a: (i64, _) = (3, 4u8); let (b, c): (_, i64) = (5u16, 6); say(a.1 as i64 + a.0); say(b as i64 + c); let d: (_, _) = (1u8, 2u8); let e: ((_, u8), _) = ((1u8, 2), 3u16); say(e.1 as i64); }
}
// app
mod s1 {
use super::*;
struct P<T> { x: T } struct Q<A, B>(A, B); pub fn main() { let a: P<_> = P { x: 3u8 }; let b: Q<_, i64> = Q(1u8, 2); let c: P<P<_>> = P { x: P { x: 4u16 } }; let d: &P<_> = &a; let e: P<&_> = P { x: &5u8 }; let f: P<(_, u8)> = P { x: (1i64, 2) }; say(a.x as i64); say(b.1); say(c.x.x as i64); say(d.x as i64); say(*e.x as i64); say(f.x.0); }
}
// refs
mod s2 {
use super::*;
pub fn main() { let a: &_ = &3u8; let mut m = 4i64; let b: &mut _ = &mut m; *b += 1; let c: &[_] = &[1u8, 2]; let d: &&_ = &&3u16; let e: *const _ = &m; let f: *const _ = c; say(*a as i64); say(c.len() as i64); say(**d as i64); say(unsafe { *e }); }
}
// arrays
mod s3 {
use super::*;
pub fn main() { let a: [_; 3] = [1u8, 2, 3]; let b: [(_, u8); 2] = [(1u16, 2), (3, 4)]; let c: [_; 2] = [1, 2u8]; let d: [_; 1 + 1] = [0i64; 2]; say(a[2] as i64); say(b[1].0 as i64); say(d.len() as i64); let e: [[_; 2]; 2] = [[1u8, 2], [3, 4]]; say(e[1][0] as i64); }
}
// array hole length
mod s4 {
use super::*;
pub fn main() { let a: [u8; 3] = [1, 2, 3]; let b: [_; 3] = a; say(b[1] as i64); }
}
// deferred
mod s5 {
use super::*;
struct P<T> { x: T } pub fn main() { let a: _; a = 4u8; let b: (_, u8); b = (3i64, 4); let c: P<_>; c = P { x: 5u16 }; say(a as i64); say(b.0); say(c.x as i64); let d: [_; 2]; d = [1u8, 2]; say(d[1] as i64); }
}
// casts args
mod s6 {
use super::*;
fn t(a: u8, b: i64) -> i64 { a as i64 + b } fn u() -> u16 { 70000i64 as _ } pub fn main() { let x = 300i64; say(t(x as _, a() as _)); say(u() as i64); let r = x + a() as i64; say(r); } fn a() -> u8 { 3 }
}
// cast operand
mod s7 {
use super::*;
fn a() -> u8 { 3 } pub fn main() { let x = 300i64; let r = x + a() as i64;  }
}
// fn ptr
mod s8 {
use super::*;
fn t(a: u8, b: i64) -> i64 { a as i64 + b } pub fn main() { let f: fn(_, _) -> _ = t; say(f(1, 2)); let g: fn(u8, i64) -> _ = t; say(g(1, 2)); }
}
// closures
mod s9 {
use super::*;
pub fn main() { let f = |x: &_, y: (_, u8)| -> (_, u8) { let z: u8 = *x; (y.0 + 1u16, z) }; let r = f(&3, (4, 5)); say(r.0 as i64); say(r.1 as i64); let g = |a: [_; 2]| a[0] + 1u8; say(g([1, 2]) as i64); }
}
// turbofish
mod s10 {
use super::*;
fn sz<T>(x: T) -> i64 { core::mem::size_of::<T>() as i64 } fn sz2<T, U>(x: T, y: U) -> i64 { core::mem::size_of::<(T, U)>() as i64 } pub fn main() { say(sz::<_>(3u8)); say(sz2::<_, i64>(1u8, 2)); say(sz2::<(_, u8), _>((1i64, 2), 2u8)); say(sz::<&_>(&2u8)); say(sz::<[_; 2]>([2u8, 3])); }
}
// paths
mod s11 {
use super::*;
struct P<T> { x: T } impl<T> P<T> { fn new(x: T) -> Self { P { x } } fn s(&self) -> i64 { core::mem::size_of::<T>() as i64 } } trait Tr { fn t(&self) -> i64; } impl<T> Tr for P<T> { fn t(&self) -> i64 { 5 } } pub fn main() { say(P::<_>::new(3u8).s()); say(<P<_>>::new(3u16).s()); say(<P<_> as Tr>::t(&P { x: 1u8 })); say(<_ as Tr>::t(&P { x: 1u8 })); say(P::<(_, _)>::new((3u8, 1u8)).s()); say(<(_, u8) as Sz>::sz(&(1i64, 2u8))); } trait Sz { fn sz(&self) -> i64; } impl<T> Sz for T { fn sz(&self) -> i64 { core::mem::size_of::<T>() as i64 } }
}
// struct lit
mod s12 {
use super::*;
struct P<T> { x: T } pub fn main() { let p = P::<_> { x: 3u8 }; let P::<_> { x } = p; say(x as i64); }
}
// unsize
mod s13 {
use super::*;
trait X { fn n(&self) -> i64; } impl X for u8 { fn n(&self) -> i64 { 4 } } pub fn main() { let a: &[_] = &[1u8, 2, 3]; let b: &mut [_] = &mut [1u8, 2, 3]; let c: &[(_, u8)] = &[(1i64, 2)]; let d: &[_] = b"abc"; say(a.len() as i64 + b.len() as i64 + c[0].0 + d[1] as i64); let e: &_ = "abc"; say(e.len() as i64); }
}
// closure in let
mod s14 {
use super::*;
pub fn main() { let f: _ = |x| x + 1u8; say(f(3) as i64); let g: &_ = &|x: u8| x; say(g(4) as i64); }
}
// drops
mod s15 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } struct P<T> { x: T } pub fn main() { let a: (_, _) = (D(1), D(2)); let b: P<_>; b = P { x: D(3) }; let c: P<_> = P { x: D(4) }; let d: &_ = &D(5); let _: _ = D(6); let e: _ = c.x; let f: [_; 2] = [D(7), D(8)]; say(9); }
}
// generic fn
mod s16 {
use super::*;
struct P<T> { x: T } fn f<T>(x: T, y: T) -> (P<T>, T) { let a: (_, _) = (x, y); let b: P<_> = P { x: a.0 }; let c: (P<_>, _); c = (b, a.1); c } pub fn main() { let r = f(3u8, 4); say(r.0.x as i64); say(r.1 as i64); }
}
// in loops
mod s17 {
use super::*;
pub fn main() { let mut t: (_, i64) = (0u8, 0); for i in 0..5u8 { let (a, b): (_, _) = (i, 2 * i as i64); t = (a, t.1 + b); } say(t.0 as i64 + t.1); }
}
// later use settles
mod s18 {
use super::*;
pub fn main() { let mut t: (_, _) = (0, 0); t.0 = 5u8; t.1 = -3i64; let f: &mut (_, _) = &mut t; f.0 += 1; say(t.0 as i64 + t.1); }
}
// refs nested
mod s19 {
use super::*;
pub fn main() { let x = 3u8; let r = &x; let rr = &r; let a: &&_ = rr;  let c: (&&_, u8) = (rr, 1); say(**a as i64 + **c.0 as i64); }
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
}
