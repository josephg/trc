//@ a.rs
pub fn f() -> i64 { 1 }
pub mod sub { pub fn f() -> i64 { 2 } }
//@ long_name.rs
pub fn f() -> i64 { 3 }
//@ main.rs: a other=long_name io
extern crate a as z;
extern crate self as me;
extern crate a;
use ::a::sub;
use z::sub::f as zf;
pub fn here() -> i64 { 4 }
mod a2 { extern crate a as q; pub use self::q::f; pub fn up() -> i64 { crate::z::f() + ::other::f() + super::here() } pub mod io { pub fn n(x: i64) -> i64 { ::io::n(x); x } } }
mod other2 { pub mod other { pub fn f() -> i64 { 50 } } pub fn t() -> i64 { other::f() + ::other::f() } }
fn main() {
    io::n(a::f()); io::n(z::f()); io::n(::a::f()); io::n(sub::f()); io::n(zf()); io::n(me::here()); io::n(crate::me::a2::up());
    a2::io::n(a2::f()); io::n(other2::t()); io::n(other::f());
}
//@ expected
1
1
1
2
2
4
8
1
53
3
