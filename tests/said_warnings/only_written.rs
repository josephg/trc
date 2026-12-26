// Variables that are only written, or not even that.
#![allow(unused_parens)]
pub fn a() { let mut x = 1; x = 2; }
pub fn b() { let mut x = 1; }
pub fn c() { let x; x = 2; }
pub fn d() { let x: u8; }
pub fn e(mut x: u8) { x = 3; }
pub fn f(mut x: u8) { }
pub fn g() { let mut x = 1; x += 1; }
pub fn h(v: &[u8]) { let mut x = 0; for i in v { x += *i; } }
pub fn i(v: &[u8]) { let mut x = 0; for i in v { x = *i; } }
pub fn j() { let (mut x, y) = (1, 2); x = 2; }
pub fn m(o: Option<u8>) { if let Some(mut x) = o { x = 1; } match o { Some(mut y) => { y += 1; } None => {} } }
pub fn n() { let mut x = 1; let _ = || { x = 2; }; }
pub fn p() { let mut x = String::new(); x = String::from("a"); }
pub fn q() { let x = 1; { let x = 2; } }
pub fn r(b: bool) { let x; if b { x = 1; } else { x = 2; } }
pub fn s() { let mut x = 1; x = x + 1; }
pub fn t() { let ref mut x = 1; let ref y = 2; }
pub fn u() { let mut _x = 1; _x = 2; }
pub struct S { a: u8, b: u8 } pub fn v(s: S) { let S { mut a, b: mut c } = s; a = 1; c = 1; let S { a, b } = S { a: 1, b: 2 }; }
pub fn w() { let mut i = 0; loop { i += 1; } }
pub fn x() -> u8 { let mut r = 0; r = 5; return 1; }
pub fn y(mut n: u8) { while n > 0 { n -= 1; } n = 7; }
pub fn z(mut n: u8) { n = 7; let _ = n; }
fn main() {}
