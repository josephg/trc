// E0616: `pub(in crate::a)` seen from outside of `a`
mod a { pub mod b { pub mod c { pub struct S { pub(in crate::a) x: i32 } pub fn s() -> S { S { x: 1 } } } } pub fn ok() -> i32 { b::c::s().x } }
fn main() {
    a::ok();
    a::b::c::s().x; //~
}
