// E0624: the module of the type does not see private methods of impls elsewhere
mod a { pub struct S; pub fn f() { S.m() } } //~
mod b { impl super::a::S { fn m(&self) {} pub fn n(&self) { self.m() } } }
fn main() { a::f(); a::S.n(); }
