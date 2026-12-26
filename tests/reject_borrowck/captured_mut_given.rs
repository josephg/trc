// E0525
#![allow(warnings)]
fn eat<T>(_: T) {}
fn f(m: &mut String) { let mut c = || { let x = m; eat(x); }; call(&mut c); } fn call(f: &mut dyn FnMut()) { f() } //~ ERROR
fn main() {}
