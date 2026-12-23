// `const` closures.
#![feature(const_closures, const_trait_impl, const_destruct)]
const fn f<F: [const] Fn(u8) -> u8>(f: &F) -> u8 { f(1) }
const X: u8 = f(&const |x| x + 1);
const Y: u8 = f(&const move |x| x + 2);
fn main() { assert!(X == 2 && Y == 3); }
const fn plus(x: u8) -> u8 { x + 3 }
const fn twice<F: [const] Fn(u8) -> u8 + Copy>(f: F, n: u8) -> u8 { if n == 0 { 0 } else { f(n) + twice(f, n - 1) } }
const fn with(k: &'static u16) -> u16 { let f = const move |x: u16| x + *k; g(f) }
const fn g<F: [const] FnOnce(u16) -> u16 + [const] std::marker::Destruct>(f: F) -> u16 { f(300) }
const Z: u8 = f(&plus) + twice(const |x| x * 2, 3) + twice(&const |x| x, 2);
const W: u16 = with(&7);
const _: () = assert!(Z == 19 && W == 307);
