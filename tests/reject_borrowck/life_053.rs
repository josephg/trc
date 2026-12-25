// lifetimes
#![allow(warnings)]
trait T {
fn g<'a>(&self, x: &'a u8) -> &'a u8; } struct Q;
impl T for Q {
fn g<'a>(&self, x: &'a u8) -> &'a u8 { x } }
fn f<'a, 'b>(q: Q, x: &'a u8, y: &'b u8) -> &'a u8 { q.g(y) } //~ ERROR
fn main() {}
