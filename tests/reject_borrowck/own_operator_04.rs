// E0505
#![allow(warnings)]
fn eat<T>(_: T) {}
struct A(String); struct R<'a>(&'a str);
impl<'a> std::ops::Add<u8> for &'a A { type Output = R<'a>; fn add(self, _: u8) -> R<'a> { R(&self.0) } }
impl<'a> std::ops::Neg for &'a A { type Output = R<'a>; fn neg(self) -> R<'a> { R(&self.0) } }
impl std::ops::Index<u8> for A { type Output = str; fn index(&self, _: u8) -> &str { &self.0 } }
fn d() { let a = A(String::new()); let r = std::ops::Add::add(&a, 1); eat(a); eat(r); } //~ ERROR
fn main() {}
