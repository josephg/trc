// lifetimes
#![allow(warnings)]
pub struct S { v: Vec<u8> }
impl S {
fn i(&self, o: &u8) ->
impl Iterator<Item = &u8> { Some(o).into_iter() } } //~ ERROR
fn main() {}
