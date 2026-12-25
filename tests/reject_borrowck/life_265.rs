// lifetimes
#![allow(warnings)]
fn i(b: &mut [u8], f:
impl FnOnce(&mut [u8]) -> usize) -> usize { f(b) }
fn o(b: &mut [u8], g:
impl FnOnce(&mut [u8]) -> usize) -> usize { let c = |b| g(b); i(b, c) } //~ ERROR
fn main() {}
