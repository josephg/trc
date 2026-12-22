// E0277: a bound of a struct of core, in a signature
//@ a.rs
pub fn g() {}
//@ main.rs: a
struct S;
fn f(_: std::iter::FlatMap<S, S, S>) {} //~
fn main() { a::g(); }
