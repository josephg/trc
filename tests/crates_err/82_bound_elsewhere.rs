// E0277: a bound of a struct of another crate, behind an alias of it
//@ a.rs
pub trait Tr {}
pub struct B<T: Tr>(pub T);
pub type Al<T> = B<T>;
//@ main.rs: a
fn f(_: &a::Al<u8>) {} //~
fn main() {}
