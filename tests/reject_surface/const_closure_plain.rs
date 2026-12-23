#![feature(const_closures, const_trait_impl)]
const fn f<F: [const] Fn(u8) -> u8>(f: &F) -> u8 { f(1) }
const X: u8 = f(&|x| x + 1);
fn main() { let _ = X; }
