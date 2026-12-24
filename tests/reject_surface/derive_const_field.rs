#![feature(derive_const, const_default)]
pub struct A;
impl Default for A { fn default() -> A { A } }
#[derive_const(Default)]
pub struct S(A); //~ ERROR cannot call the non-const
fn main() {}
