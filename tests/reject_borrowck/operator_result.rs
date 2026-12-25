// E0505
#![allow(warnings)]
fn eat<T>(_: T) {}
struct A(String); struct R<'a>(&'a str); impl<'a> std::ops::Add<u8> for &'a A { type Output = R<'a>; fn add(self, _: u8) -> R<'a> { R(&self.0) } } fn f() { let a = A(String::new()); let r = &a + 1; eat(a); eat(r.0); } //~ ERROR
fn main() {}
