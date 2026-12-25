#![allow(warnings)]
trait Fl<A, R> { fn call(&self, a: A) -> R; } trait Ge<'a, T> { fn get(&self, t: &'a T) -> &'a T; } trait Two<A> { type Out; fn two(&self, a: A) -> Self::Out; }
pub fn drop2<T>(t: T) {}
fn e<F: for<'a, 'c> Fl<&'a u8, &'c u8>>(f: F) { let mut x = 3; let y = f.call(&x); x = 5; drop2(y); }
fn f<F: for<'a> Fl<&'a u8, &'a u8>>(f: F) { let mut x = 3; let y = *f.call(&x); x = 5; f.call(&x); x = 6; drop2(y); }
fn g<'b, F: for<'a> Fl<&'a u8, &'b u8>>(f: F) -> &'b u8 { let mut x = 3; let y = f.call(&x); x = 5; y }
fn h<'b, F: for<'a> Fl<&'a u8, &'a u8> + Clone>(f: F, x: &'b u8) -> &'b u8 { let g = f.clone(); let n = 1; g.call(&n); g.call(x) }
fn i<F: for<'a> Fl<fn(&'a u8) -> &'a u8, u8>>(f: F) { fn k(x: &u8) -> &u8 { x } f.call(k); }
fn j<F: for<'a> Fl<&'a mut Vec<&'static u8>, &'a u8>>(f: F) { let mut v = vec![]; let a = *f.call(&mut v); v.push(&1); f.call(&mut v); }
fn k<F: for<'a> Fl<&'a str, &'a str> + for<'a> Fl<&'a u8, &'a u8>>(f: F) { let mut x = 3; let y = *f.call(&x); let z = f.call("a").len(); x = 5; drop2(y); }
fn main() {}
