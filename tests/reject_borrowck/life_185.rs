// lifetimes
#![allow(warnings)]
pub trait T {
fn s(&self) -> &'static u8; }
impl<'a> T for &'a u8 {
fn s(&self) -> &'static u8 { *self } } //~ ERROR
fn main() {}
