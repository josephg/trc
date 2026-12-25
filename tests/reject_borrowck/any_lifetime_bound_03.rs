// E0499
#![allow(warnings)]
trait Fl<A, R> { fn call(&self, a: A) -> R; } trait Ge<'a, T> { fn get(&self, t: &'a T) -> &'a T; } trait Two<A> { type Out; fn two(&self, a: A) -> Self::Out; }
pub fn drop2<T>(t: T) {}
fn c<F>(f: F) where F: for<'a> Fl<&'a mut u8, &'a u8> { let mut x = 3; let y = f.call(&mut x); let z = f.call(&mut x); drop2(y); } //~ ERROR
fn main() {}
