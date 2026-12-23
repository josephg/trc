// Parameters without a name, `...` in patterns and `$x:pat` before a `|`, also in a macro that a program of 2021 uses.
//@ old.rs: io; --edition 2015
extern crate io;
pub struct D(pub i64); impl Drop for D { fn drop(&mut self) { io::n(self.0); } }
pub trait T { fn a(&self, D, u8, (D, D), &u8) -> i64 { io::s("a "); 5 } fn b(D); fn c(&self, [u8; 2], u8) -> u8; }
impl T for u8 { fn b(_: D) { io::s("b "); } fn c(&self, x: [u8; 2], y: u8) -> u8 { x[1] + y + *self } }
pub fn f(x: u8) -> i64 { match x { 0...4 => 1, b'a'...b'z' | 7 => 2, _ => match &x { &10...20 => 3, _ => 4 } } }
#[macro_export] macro_rules! any { ($($x:pat)|+ => $e:expr) => { match $e { $($x)|+ => 1, _ => 0 } } }
// The library is an item of the root.
pub mod inner { use super::std; pub fn big(a: u8, b: u8) -> u8 { std::cmp::max(a, b) } pub mod deep { use super::super::*; pub fn small(a: u8, b: u8) -> u8 { std::cmp::min(a, b) } } }
//@ main.rs: io old; --edition 2021
use old::{T, D};
macro_rules! one { ($x:pat => $e:expr) => { match $e { $x => 1, _ => 0 } } }
fn main() {
    io::n(5u8.a(D(1), 2, (D(3), D(4)), &3)); u8::b(D(6)); io::n(5u8.c([1, 2], 3) as i64);
    for x in [4, 5, b'c', 7, 11, 200] { io::n(old::f(x)); }
    io::n(old::inner::big(8, 9) as i64); io::n(old::inner::deep::small(8, 9) as i64);
    io::n(old::any!(1 | 2 | 7 => 7)); io::n(one!(1 | 2 | 7 => 7)); io::n(old::any!(3 => 7));
}
//@ expected
a 3
4
1
5
b 6
10
1
4
2
2
3
4
9
8
1
1
0
