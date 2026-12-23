#![feature(const_closures, const_trait_impl)]
const fn f(g: impl FnMut(usize) -> u32 + Copy) -> u32 { let mut g = g; g(1) }
fn main() { const { f(const |i| i as u32) }; }
