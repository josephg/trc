// E0521
#![allow(warnings)]
pub trait T {
fn s(&self) -> u8 where Self: 'static; }
impl<'a> T for &'a u8 {
fn s(&self) -> u8 where Self: 'static { 1 } }
fn f<'a>(x: &'a u8) { (&x).s(); } //~ ERROR
fn main() {}
