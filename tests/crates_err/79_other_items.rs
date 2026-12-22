// E0308: an Option of another type
//@ a.rs
pub fn f() -> Option<u8> { None }
//@ main.rs: a
fn main() { let _x: Option<i32> = a::f(); } //~
