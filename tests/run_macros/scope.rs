extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! a { () => { 1 } }
fn f1() -> i32 { a!() }
macro_rules! a { () => { 2 } }
fn f2() -> i32 { a!() }
mod m1 { pub fn f() -> i32 { a!() } macro_rules! a { () => { 3 } } pub fn g() -> i32 { a!() } macro_rules! only { () => { 0 } } pub fn h() -> i32 { only!() } }
#[macro_use] mod m2 { macro_rules! b { () => { 20 } } macro_rules! a { () => { 21 } } }
fn f3() -> i32 { a!() + b!() }
mod exp { #[macro_export] macro_rules! ex { () => { $crate::exp::helper() }; (n) => { $crate::ex!() + 1 } } pub fn helper() -> i32 { 40 } }
mod us { pub fn u() -> i32 { crate::ex!() } use crate::ex; pub fn v() -> i32 { ex!(n) } pub mod deep { use super::super::ex as ren; pub fn w() -> i32 { ren!() + 5 } } }
macro_rules! priv_m { () => { 60 } }
pub(crate) use priv_m;
mod q { use crate::priv_m as pm; pub fn x() -> i32 { pm!() + crate::priv_m!() } }
mod g { use super::*; macro_rules! use2 { () => { 5 } } pub fn z() -> i32 { use2!() } }
fn main() { out(f1()); out(f2()); out(m1::f()); out(m1::g()); out(m1::h()); out(f3()); out(us::u()); out(us::v()); out(us::deep::w()); out(q::x()); out(g::z()); }
