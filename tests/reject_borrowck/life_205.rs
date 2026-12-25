// lifetimes
#![allow(warnings)]
pub trait T { async
fn a(&self, x: &u8) -> &u8; }
impl T for u8 { async
fn a(&self, x: &u8) -> &u8 { x } } //~ ERROR
fn main() {}
