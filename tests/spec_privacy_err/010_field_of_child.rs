// E0616: a parent does not see private fields of its child
mod a {
    pub mod b { pub struct S { x: i32 } pub fn s() -> S { S { x: 1 } } }
    pub fn f() -> i32 { b::s().x } //~
}
fn main() { a::f(); }
