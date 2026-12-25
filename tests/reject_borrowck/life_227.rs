// E0277
#![allow(warnings)]
pub trait Foo<'t> {} pub trait Bar<'c>: for<'t> Foo<'t> {}
fn any<F: for<'t> Bar<'t>>(f: &F) {}
fn some<'x, F: Bar<'x>>(f: &F) { any(f); } //~ ERROR
fn main() {}
