// E0505
#![allow(warnings)]
fn eat<T>(_: T) {}
trait T { type O; fn go(self) -> Self::O; } impl<'a> T for &'a String { type O = &'a str; fn go(self) -> &'a str { self } } fn f() { let a = String::new(); let r = (&a).go(); eat(a); eat(r); } //~ ERROR
fn main() {}
