// E0369: the other crate does not derive it
//@ a.rs
#[derive(Clone)] pub struct S;
//@ main.rs: a
fn main() { let _ = a::S == a::S; } //~
