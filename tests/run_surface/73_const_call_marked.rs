// Constants call parameters that have a bound with `const`, whichever way it is written.
#![feature(const_closures, const_trait_impl)]
const fn a(g: impl [const] Fn(u32) -> u32 + Copy) -> u32 { g(1) }
const fn b<const N: usize, F: Copy + [const] FnOnce(u32) -> u32>(g: F) -> u32 { g(N as u32) }
const fn c<F: Copy>(mut g: F) -> u32 where F: [const] FnMut(u32) -> u32 { g(3) }
fn main() {
    const X: [u32; 3] = [a(const |i| i + 1), b::<7, _>(const |i| i * 2), c(const |i| i + 5)];
    assert!(X[0] == 2 && X[1] == 14 && X[2] == 8);
}
