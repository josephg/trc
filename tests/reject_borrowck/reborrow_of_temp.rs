// E0716
#![allow(warnings)]
fn eat<T>(_: T) {}
struct Edit<'a> { r: &'a mut String } impl<'a> Edit<'a> { fn short(&mut self) -> &mut String { self.r } } fn f(r: &mut String) { let x = Edit { r }.short(); x.push('a'); } //~ ERROR
fn main() {}
