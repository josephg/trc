//@ base.rs
#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat)]
// Nobody calls a macro in here.
pub fn helper() -> i64 { 100 }
pub struct Secret { x: i64, pub y: i64 }
pub mod inner {
    pub fn deep() -> i64 { 7 }
    pub macro call($e:expr) { $e + deep() + super::helper() + crate::helper() }
    pub(crate) macro hidden() { 1 }
}
pub macro make($v:expr) { Secret { x: $v, y: 2 } }
pub macro read($s:expr) { $s.x }
pub macro count($($t:tt)*) { ${count($t)} }
pub macro func($name:ident) { pub fn $name() -> i64 { helper() + 1 } }
#[macro_export] macro_rules! tag { ($a:ident, $v:expr) => { pub fn ${concat(new_, $a, _tag)}() -> i64 { $v } } }
pub macro body() {{ struct Own(i64); impl Own { fn get(&self) -> i64 { self.0 } } Own(helper()).get() }}
//@ a.rs: base io
#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat)]
pub use base::{count, make as build};
pub use base::inner::*;
pub mod sub { pub use base::func; pub macro twice($e:expr) { $e * factor() } pub fn factor() -> i64 { 2 } }
base::func!(from_a);
base::tag!(blue, helper());
pub fn helper() -> i64 { -5 }
//@ main.rs: a base io
#![feature(macro_metavar_expr, macro_metavar_expr_concat)]
fn helper() -> i64 { 1 }
fn factor() -> i64 { 50 }
a::sub::func!(mine);
base::tag!(red, helper());
use a::{call, sub::twice};
mod m { pub(super) use base::body; pub fn f() -> i64 { body!() } }
fn main() {
    io::n(call!(helper()));
    let s = a::build!(33); io::n(base::read!(s) + s.y);
    io::n(a::count!(a b (c d)));
    io::n(mine() + a::from_a() + factor());
    io::n(twice!(factor() + 1));
    io::n(new_red_tag()); io::n(a::new_blue_tag());
    io::n(m::f() + m::body!());
}
//@ expected
208
35
3
252
102
1
-5
200
