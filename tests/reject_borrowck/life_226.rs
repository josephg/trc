// E0277
#![allow(warnings)]
pub trait Foo<'t> {
fn foo(&'t self) -> &'t isize; }
fn any<F: for<'t> Foo<'t>>(f: &F) {}
fn some<'x, F: Foo<'x>>(f: &'x F) { any(f); } //~ ERROR
fn main() {}
