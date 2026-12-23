// Edition 2015: `use a::b` and `::a::b` start at the root, or name another crate; `*` and `::*` alone are the root. Until 2018 `$p:pat` takes no `|`, and
// a user of 2021 keeps what the macro had. `use $p::{..}` with a path that a macro was given.
//@ old.rs:; --edition 2015
#[macro_export] macro_rules! or { ($e:expr, $($p:pat)|+) => { match $e { $($p)|+ => 1, _ => 0 } } }
pub mod a { pub mod b { pub fn f() -> i64 { ::c::g() } } }
pub mod c {
    use a::b; use {S, top};
    pub fn g() -> i64 { 3 } pub fn h() -> i64 { b::f() + top() }
    pub(in c) fn i() -> i64 { 40 }
    pub fn gen<T>(_: T) -> i64 { i() + ::a::b::f() }
    pub fn k(_: ::S) -> ::S { S }
    pub mod g1 { use *; pub fn f() -> i64 { top() } } pub mod g2 { use ::*; pub fn f() -> i64 { top() + a::b::f() } }
    pub mod core_ { use std::mem::size_of; pub fn f() -> i64 { size_of::<u16>() as i64 + ::std::mem::size_of::<u8>() as i64 } }
}
pub struct S; pub fn top() -> i64 { 100 }
//@ mid.rs: old; --edition 2018
use old::a;
#[macro_export] macro_rules! or18 { ($e:expr, $($p:pat)|+) => { match $e { $($p)|+ => 1, _ => 0 } } }
pub mod c { use crate::a::b; pub fn f() -> i64 { b::f() + ::old::top() } }
//@ last.rs: old io; --edition 2015
extern crate old; extern crate io;
mod m { use old::c; use io; pub fn f() { io::n(c::h()); ::io::n(::old::top()); ::io::n(::n()); } }
fn n() -> i64 { 7 }
pub fn run() { m::f(); }
//@ main.rs: old mid last io
use old::or;
macro_rules! imp { (1 $p:path) => { use $p; }; (2 $p:path) => { use $p::{h, g as gg}; }; (3 $p:path) => { pub(crate) use $p::*; }; (4 $p:path) => { use $p as other; } }
imp!(1 old::c::gen); imp!(2 old::c); imp!(3 ::old::a); imp!(4 old::S);
macro_rules! new { ($p:pat) => { matches!(3, $p) } }
fn main() {
    io::n(or!(3, 1 | 3) + mid::or18!(3, 1 | 3)); io::n(new!(1 | 3) as i64);
    io::n(gen(1)); io::n(h()); io::n(gg()); io::n(b::f()); let _ = old::c::k(other);
    io::n(old::c::g1::f()); io::n(old::c::g2::f()); io::n(old::c::core_::f()); io::n(mid::c::f()); last::run();
}
//@ expected
2
1
43
103
3
3
100
103
3
103
103
100
7
