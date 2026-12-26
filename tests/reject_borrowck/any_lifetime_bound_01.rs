// E0506
#![allow(warnings)]
trait Fl<A, R> { fn call(&self, a: A) -> R; } trait Ge<'a, T> { fn get(&self, t: &'a T) -> &'a T; } trait Two<A> { type Out; fn two(&self, a: A) -> Self::Out; }
pub fn drop2<T>(t: T) {}
fn a<F: for<'a> Fl<&'a u8, &'a u8>>(f: F) { let mut x = 3; let y = f.call(&x); x = 5; drop2(y); } //~ ERROR
fn main() {}
