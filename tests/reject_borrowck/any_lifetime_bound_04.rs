// lifetime
#![allow(warnings)]
trait Fl<A, R> { fn call(&self, a: A) -> R; } trait Ge<'a, T> { fn get(&self, t: &'a T) -> &'a T; } trait Two<A> { type Out; fn two(&self, a: A) -> Self::Out; }
pub fn drop2<T>(t: T) {}
fn d<'b, F: for<'a> Fl<&'a u8, &'a u8>>(f: F, x: &'b u8) -> &'static u8 { f.call(x) } //~ ERROR
fn main() {}
