pub trait Pk: Sized { fn pk(&self) -> &Self { self } } impl<T> Pk for T {} pub fn bo<A, B>(a: A, b: B) -> (A, B) { (a, b) }
fn a(b: &i32) -> i32 { *((|| *b)() as i64).pk() as i32 }
fn main() {}
