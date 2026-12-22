// E0616: `pub(super)` seen from the grandparent
mod a { pub mod b { pub struct S { pub(super) x: i32 } pub fn s() -> S { S { x: 1 } } } pub fn ok() -> i32 { b::s().x } }
fn main() {
    a::ok();
    a::b::s().x; //~
}
