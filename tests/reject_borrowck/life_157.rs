// lifetimes
#![allow(warnings)]
pub struct F<'s> { b: &'s mut u8 }
impl F<'_> {
fn new(b: &mut u8) -> Self { F { b } } } //~ ERROR
fn main() {}
