// E0716
#![allow(warnings)]
fn f35() { struct D(Vec<i32>); impl D { fn a(&self) -> &i32 { &self.0[0] } } fn f() -> D { D(vec![1]) } let (x, _) = (f().a(), 1); drop(x); } //~ ERROR
fn main() {}
