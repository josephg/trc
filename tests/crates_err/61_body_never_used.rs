// E0308: bodies of a library are checked though nobody calls them
//@ a.rs
pub fn f<T>(x: T) -> T { x }
fn g() -> i32 { "x" } //~
//@ main.rs: a
fn main() {}
