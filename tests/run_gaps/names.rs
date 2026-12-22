// Names bound in patterns and parameters; operands of open type.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// param underscore
mod s0 {
use super::*;
fn f(_: u8, _: u8, _a: u8) {} pub fn main() { f(1, 2, 3); }
}
// param trait decl
mod s1 {
use super::*;
trait T { fn f(a: u8, a: u8); }

pub fn main() {}
}
// param trait decl method
mod s2 {
use super::*;
trait T { fn f(&self, a: u8, b: (u8, u8), a: u8); }

pub fn main() {}
}
// param trait decl fine
mod s3 {
use super::*;
trait T { fn f(&self, a: u8, _: u8, _: u8, b: fn(a: u8, a: u8)); } pub fn main() {}
}
// param shadow const fn
mod s4 {
use super::*;
const A: u8 = 3; fn f(a: u8, b: u8) -> u8 { let a = a; let a = a + b; a } pub fn main() { say(f(1, 2) as i64); }
}
// let at fine
mod s5 {
use super::*;
pub fn main() { let a @ (b, _) = (1u8, 2u8); say(a.1 as i64 + b as i64); }
}
// for twice
mod s6 {
use super::*;
pub fn main() { for i in 0..3u8 { let i = i; say(i as i64); } }
}
// let shadow
mod s7 {
use super::*;
pub fn main() { let a = 1i64; let (a, b) = (a + 1, a); let (b, a) = (a, b); say(a * 10 + b); }
}
// alt fine
mod s8 {
use super::*;
enum E { A(i64), B(u8, i64), C } pub fn main() { for i in 0..3u8 { let e = if i == 0 { E::A(3) } else if i == 1 { E::B(1, 4) } else { E::C }; match e { E::A(x) | E::B(_, x) => say(x), E::C => say(0) } } }
}
// alt nested fine
mod s9 {
use super::*;
pub fn main() { match ((2i64, 3i64), 1i64) { ((x, 2) | (2, x), y) | (_, x @ y) => say(x * 10 + y) } }
}
// alt nested fine 2
mod s10 {
use super::*;
pub fn main() { for i in 0..4i64 { match ((i, 3i64 - i), 1i64) { ((0, x) | (x, 0), y) | (((1, x) | (x, 1)), y) => say(x * 10 + y), ((x, _), y) => say(x) } } }
}
// alt in params paren
mod s11 {
use super::*;
fn f(((x, 1) | (x, _)): (i64, i64)) -> i64 { x } fn g((((x, 1) | (x, _)), y): ((i64, i64), i64)) -> i64 { x + y } pub fn main() { say(f((3, 4))); say(g(((3, 4), 5))); }
}
// alt drop
mod s12 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } enum E { A(D, D), B(D), C } fn f(e: E) { match e { E::A(_, x) | E::B(x) => say(x.0 + 100), E::C => say(0) } } pub fn main() { f(E::A(D(1), D(2))); f(E::B(D(3))); f(E::C); }
}
// open conv single impl
mod s13 {
use super::*;
trait Conv<T> { fn conv(&self) -> T; } impl Conv<u8> for i64 { fn conv(&self) -> u8 { 1 } } pub fn main() { let x = 3i64; let y = 1u8 + x.conv(); say(y as i64); }
}
// open conv cmp
mod s14 {
use super::*;
trait Conv<T> { fn conv(&self) -> T; } impl Conv<u8> for i64 { fn conv(&self) -> u8 { 1 } } impl Conv<u16> for i64 { fn conv(&self) -> u16 { 2 } } pub fn main() { let x = 3i64; let y = 1u8 == x.conv(); }
}
// open conv lt
mod s15 {
use super::*;
trait Conv<T> { fn conv(&self) -> T; } impl Conv<u8> for i64 { fn conv(&self) -> u8 { 1 } } impl Conv<u16> for i64 { fn conv(&self) -> u16 { 2 } } pub fn main() { let x = 3i64; let y = 1u8 < x.conv(); }
}
// open conv andand
mod s16 {
use super::*;
trait Conv<T> { fn conv(&self) -> T; } impl Conv<bool> for i64 { fn conv(&self) -> bool { true } } impl Conv<u16> for i64 { fn conv(&self) -> u16 { 2 } } pub fn main() { let x = 3i64; let y = true && x.conv(); say(y as i64); }
}
// open closure param later
mod s17 {
use super::*;
pub fn main() { let f = |x| 1u8 + x; say(f(2u8) as i64); }
}
// open closure param later literal
mod s18 {
use super::*;
pub fn main() { let f = |x| 1u8 + x; say(f(2) as i64); }
}
// open closure lhs
mod s19 {
use super::*;
pub fn main() { let f = |x| x + 1u8; say(f(2u8) as i64); }
}
// open let var later
mod s20 {
use super::*;
pub fn main() { let mut v; let c = true; if c { v = 3u8; } else { v = 4; } say((1u8 + v) as i64); }
}
// open let var later 2
mod s21 {
use super::*;
fn d<T: Mk>() -> T { T::mk() } trait Mk { fn mk() -> Self; } impl Mk for u8 { fn mk() -> u8 { 4 } } impl Mk for u16 { fn mk() -> u16 { 5 } } pub fn main() { let v = d(); let w = 1u8 + v; let z: u8 = v; say(w as i64); }
}
// open block tied
mod s22 {
use super::*;
fn d<T: Mk>() -> T { T::mk() } trait Mk { fn mk() -> Self; } impl Mk for u8 { fn mk() -> u8 { 4 } } impl Mk for u16 { fn mk() -> u16 { 5 } } pub fn main() { let mut v = d(); let w = 1u8 + { let q = d(); v = q; q }; let z: u8 = v; say(w as i64); }
}
// open if
mod s23 {
use super::*;
fn d<T: Mk>() -> T { T::mk() } trait Mk { fn mk() -> Self; } impl Mk for i8 { fn mk() -> i8 { 4 } } impl Mk for u16 { fn mk() -> u16 { 5 } } pub fn main() { let w = 1i8 - if true { 3 } else { d() }; say(w as i64); }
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
    s21::main(); ch(10);
    s22::main(); ch(10);
    s23::main(); ch(10);
}
