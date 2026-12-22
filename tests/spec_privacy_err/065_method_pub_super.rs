// E0624: a `pub(super)` method from the grandparent
mod a { pub mod b { pub struct S; impl S { pub(super) fn m(&self) {} } } pub fn ok() { b::S.m() } }
fn main() {
    a::ok();
    a::b::S.m(); //~
}
