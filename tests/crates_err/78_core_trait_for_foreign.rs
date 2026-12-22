// E0117: a trait of core for a type of another crate
//@ a.rs
pub struct S;
//@ main.rs: a
impl PartialEq for a::S { fn eq(&self, _: &a::S) -> bool { true } } //~
fn main() {}
