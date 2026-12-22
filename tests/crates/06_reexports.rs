//@ a.rs
pub mod m { pub fn f() -> i64 { 1 } pub struct S { pub x: i64 } pub struct T(pub i64); pub enum E { A, B(i64), C { y: i64 } } pub trait Tr { fn go(&self) -> i64; } impl Tr for S { fn go(&self) -> i64 { self.x } } pub(crate) fn no() {} pub const K: i64 = 50; }
pub use m::*;
pub type Al = Pair<u8, i64>;
pub struct Pair<A, B>(pub A, pub B);
#[macro_export] macro_rules! mac { () => { 99 } }
mod hidden { pub fn out() -> i64 { 31 } pub struct Priv(pub i64); impl Priv { pub fn get(&self) -> i64 { self.0 } } pub fn priv_() -> Priv { Priv(32) } }
pub use hidden::out as shown;
pub use hidden::priv_;
//@ b.rs: a
pub use a;
pub use a::m::E::{self, *};
pub use a::{m::f as g, mac, m::Tr as _};
pub extern crate a as again;
pub mod all { pub use a::*; pub fn f() -> i64 { 2 } }
pub mod inner { pub use crate::a::S; pub use super::all; }
//@ main.rs: b io
use b::*;
use b::a::m;
use b::all::{Al, S};
fn main() {
    io::n(g()); io::n(b::all::f()); io::n(b::a::f()); io::n(b::again::m::f()); io::n(mac!()); io::n(b::mac!());
    let s = S { x: 5 }; io::n(s.go()); let s: b::inner::S = m::S { x: 6 }; io::n(s.go());
    let l = [A, B(3), E::C { y: 4 }]; let mut i = 0; while i < 3 { io::n(match l[i] { A => 0, B(x) => x, C { y } => y }); i += 1; }
    let p: Al = b::a::Pair(1, 2); io::n(p.1); io::n(b::inner::all::K); io::n(b::a::T(7).0);
    io::n(b::a::shown()); io::n(b::a::priv_().get());
}
//@ expected
1
2
1
1
99
99
5
6
0
3
4
2
50
7
31
32
