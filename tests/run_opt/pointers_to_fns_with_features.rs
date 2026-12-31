// Where the features of the processor are there, fns that ask for them become safe pointers.
#![cfg_attr(not(target_arch = "x86_64"), allow(dead_code))]
#[cfg(target_arch = "x86_64")] mod x {
#[target_feature(enable = "sse2")] fn low(x: u32) -> u32 { x + 1 }
fn high(x: u32) -> u32 { x + 2 }
#[target_feature(enable = "sse2")] pub fn pick(b: bool) -> u32 { let f = if b { low } else { high }; let g: fn(u32) -> u32 = low; f(1) + g(1) }
}
#[cfg(target_arch = "x86_64")] fn main() { println!("{}", unsafe { x::pick(true) }); }
#[cfg(not(target_arch = "x86_64"))] fn main() { println!("4"); }
