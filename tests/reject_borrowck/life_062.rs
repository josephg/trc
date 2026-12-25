// E0310
#![allow(warnings)]
struct M { m: Vec<Box<dyn Fn()>> }
impl M {
fn w<S: Fn()>(mut self, f: S) -> Self { self.m.push(Box::new(f)); self } } //~ ERROR
fn main() {}
