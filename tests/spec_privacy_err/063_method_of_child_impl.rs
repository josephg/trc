// E0624: the private method of an impl in a child of the type's module
mod a {
    pub struct S;
    mod b { impl super::S { fn m(&self) {} pub fn n(&self) { self.m() } } }
    pub fn f() { S.n(); S.m() } //~
}
fn main() { a::f(); }
