// E0515
pub trait Pk: Sized { fn pk(&self) -> &Self { self } } impl<T> Pk for T {} pub fn bo<A, B>(a: A, b: B) -> (A, B) { (a, b) }
fn a(b: &i32) -> &'static i64 { ((|| *b)() as i64).pk() } //~ ERROR
fn main() {}
