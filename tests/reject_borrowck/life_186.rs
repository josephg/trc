// lifetimes
#![allow(warnings)]
pub trait F<'a, 'b, T> {
fn e(u: &'b u32) -> &'a u32; }
impl<'a, 'b> F<'a, 'b, ()> for () {
fn e(u: &'b u32) -> &'a u32 { u } } //~ ERROR
fn main() {}
