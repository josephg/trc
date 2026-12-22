// Every `}` in column 0 may end a chunk: modules begin in one and end in another, some start several modules deep.
extern "C" { fn putchar(c: i32) -> i32; }
pub fn num(n: i32) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n >= 10 { num(n / 10); } unsafe { putchar(48 + n % 10); } }
pub fn say(n: i32) { num(n); unsafe { putchar(10); } }
mod a {
use super::say as tell;
pub fn one() -> i32 {
    1
}
pub mod b {
pub fn two() -> i32 {
    super::one() + 1
}
pub mod c {
use super::super::one;
use super::*;
pub fn three() -> i32 {
    one() + two()
}
pub(in super::super) fn hidden() -> i32 {
    33
}
pub(super) struct Deep(pub i32);
impl Deep {
    pub fn get(&self) -> i32 { self.0 }
}
}
pub fn deep() -> i32 {
    c::Deep(7).get() + self::c::three()
}
pub mod empty {
}
}
pub fn after() -> i32 {
    tell(b::c::hidden()); b::deep()
}
pub mod d { pub mod e { pub mod f {
pub const K: i32 = 5;
pub fn up() -> i32 {
    super::super::super::one() + K
}
}
pub use self::f::up as lift;
}
pub trait T { const C: i32; fn f(&self) -> i32 { Self::C } fn g(&self) -> i32; }
impl T for super::super::S {
    const C: i32 = 4;
    fn g(&self) -> i32 { self.x + self.f() }
}
}
}
struct S {
    x: i32,
}
mod z {
pub use crate::a::d::e::*;
pub(crate) use crate::later::{self, Kind::{self, *}};
pub fn k(k: Kind) -> i32 {
    match k { Red => 1, Kind::Blue(n) => n }
}
}
use a::d::T;
use z::{later::*, lift, k};
impl S {
    fn new() -> S { S { x: 3 } }
}
fn main() {
    say(a::one()); say(a::b::two()); say(a::b::c::three()); say(a::after()); say(z::f::up()); say(lift());
    say(S::new().g()); say(k(Kind::Red)); say(k(z::Blue(9))); say(last());
}
mod later {
pub enum Kind {
    Red,
    Blue(i32),
}
pub fn last() -> i32 {
    crate::S::twice(21)
}
}
impl S {
    fn twice(n: i32) -> i32 { n * 2 }
}
