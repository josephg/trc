// Alternatives inside patterns and guards.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
// nested tuple
mod s0 {
use super::*;
pub fn main() { for i in 0..5i64 { for j in 0..5i64 { let r = match (i, j) { (x @ (1 | 2), _) if x == j => 1, ((x, _) | (_, x)) if x == 3 => 2, _ => 3 }; say(r); } } }
}
// nested in ctor
mod s1 {
use super::*;
enum O<T> { N, S(T) } pub fn main() { for i in 0..4i64 { for j in 0..4i64 { match O::S((i, j)) { O::S((x, 1) | (1, x)) if { say(x + 100); x > 1 } => say(x), O::S((x, y) | (y, x)) if x < y => say(x * 10 + y), _ => say(-1) } } } }
}
// two nested order
mod s2 {
use super::*;
fn g(n: i64) -> bool { say(n); n == 24 } pub fn main() { match ((1i64, 2i64), (3i64, 4i64)) { ((x, _) | (_, x), (y, _) | (_, y)) if g(x * 10 + y) => say(x * 1000 + y), _ => say(5) } }
}
// top and nested
mod s3 {
use super::*;
fn g(n: i64) -> bool { say(n); n == 99 } pub fn main() { match ((1i64, 2i64), (3i64, 4i64)) { ((x, _) | (_, x), (y, 4)) | ((x, y), _) | (_, (x, y) | (y, x)) if g(x * 10 + y) => say(x * 1000 + y), _ => say(5) } }
}
// three levels
mod s4 {
use super::*;
fn g(n: i64) -> bool { say(n); n == 99 } pub fn main() { match (1i64, (2i64, (3i64, 4i64))) { (x, _) | (_, (x, _) | (_, (x, _) | (_, x))) if g(x) => say(0), _ => say(5) } match ((1i64, 2i64), 3i64) { (((x, _) | (_, x)), _) if g(x) => {} _ => {} } match (1i64, (2i64, (3i64, 4i64))) { (_, (x, _) | (_, (x, _) | (_, x))) if g(x) => say(0), _ => say(5) } }
}
// disjoint
mod s5 {
use super::*;
enum E { A(i64), B(i64), C } fn g(n: i64) -> bool { say(n); n == 3 } fn f(e: (E, i64)) { match e { (E::A(x) | E::B(x), 1 | 2) if g(x) => say(1), (E::A(_), 1 | 2 | 5) if g(7) => say(2), _ => say(3) } } pub fn main() { f((E::A(3), 1)); f((E::A(4), 2)); f((E::B(3), 1)); f((E::B(3), 5)); f((E::A(3), 5)); f((E::C, 1)); }
}
// ranges overlap
mod s6 {
use super::*;
fn g(n: i64) -> bool { say(n); false } pub fn main() { for i in 0..5u8 { match (i, 1u8) { (1..=3 | 2..=4, _) if g(i as i64) => {} (0..=2 | 3, 0 | 1) if g(100 + i as i64) => {} _ => say(9) } } }
}
// wildcard alt
mod s7 {
use super::*;
fn g(n: i64) -> bool { say(n); false } pub fn main() { for i in 0..3u8 { match (i, 1u8) { (1 | _, _) if g(i as i64) => {} _ => say(9) } } }
}
// consts equal
mod s8 {
use super::*;
const A: u8 = 1; const B: u8 = 1; fn g(n: i64) -> bool { say(n); false } pub fn main() { match (1u8, 1u8) { (A | B, _) if g(1) => {} _ => say(9) } }
}
// refs
mod s9 {
use super::*;
fn g(n: &i64) -> bool { say(*n); *n == 2 } pub fn main() { let t = (1i64, 2i64); match &(t, 3u8) { ((x, _) | (_, x), _) if g(x) => say(*x + 10), _ => say(9) } let mut u = ((1i64, 2i64), 3u8); match &mut u { ((x, _) | (_, x), _) if g(x) => *x = 50, _ => say(9) } say(u.0.0 + u.0.1); }
}
// struct pattern
mod s10 {
use super::*;
struct S { a: i64, b: (i64, i64) } fn g(n: i64) -> bool { say(n); n == 3 } pub fn main() { match (S { a: 1, b: (2, 3) }) { S { a: 1 | 2, b: (x, _) | (_, x) } if g(x) => say(x), S { a: x, .. } => say(9) } }
}
// drops
mod s11 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } fn g(n: &D, k: i64) -> bool { say(n.0 + 100); n.0 == k } fn f(k: i64) { match ((D(1), D(2)), 3u8) { ((x, _) | (_, x), _) if g(&x, k) => say(x.0 + 10), _ => say(9) } say(7); } pub fn main() { f(1); f(2); f(3); }
}
// drops deep
mod s12 {
use super::*;
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } enum E { A(D, D), B(D) } fn g(n: &D, m: &D) -> bool { say(n.0 * 10 + m.0); n.0 * 10 + m.0 == 23 } fn f(e: (E, E)) { match e { (E::A(x, _) | E::A(_, x) | E::B(x), E::A(y, _) | E::A(_, y) | E::B(y)) if g(&x, &y) => { say(x.0 + 10); let z = y; } _ => say(9) } say(7); } pub fn main() { f((E::A(D(1), D(2)), E::A(D(3), D(4)))); f((E::A(D(1), D(2)), E::B(D(3)))); f((E::B(D(5)), E::B(D(6)))); }
}
// guard with match inside
mod s13 {
use super::*;
fn g(n: i64) -> bool { say(n); n == 2 } pub fn main() { match ((1i64, 2i64), 3u8) { ((x, _) | (_, x), _) if match (x, 5i64) { (1, _) | (_, 1) => g(1), (y, _) | (_, y) if y > 1 => g(y), _ => false } => say(x + 10), _ => say(9) } }
}
// no guard
mod s14 {
use super::*;
pub fn main() { match ((1i64, 2i64), 3i64) { ((x, 5) | (_, x), y) => say(x + y) } }
}
// in loop with break in guard
mod s15 {
use super::*;
pub fn main() { let mut n = 0i64; loop { n += 1; match ((n, n + 1), 3i64) { ((x, _) | (_, x), y) if { if x == 4 { break; } x == y } => say(x), _ => say(0) } } say(n); }
}
// if let else with alt
mod s16 {
use super::*;
enum O<T> { N, S(T) } pub fn main() { if let O::S((x, 1) | (1, x)) = O::S((1i64, 5i64)) { say(x); } }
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
}
