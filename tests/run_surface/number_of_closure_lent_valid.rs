pub trait Pk: Sized { fn pk(&self) -> &Self { self } } impl<T> Pk for T {} pub fn bo<A, B>(a: A, b: B) -> (A, B) { (a, b) }
fn a(b: bool, c: bool) { bo(((|| (c && b))() as i32).pk(), 0); }
fn main() {}
