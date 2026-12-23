#![feature(const_heap, const_trait_impl)]
const A: usize = { let mut v: Vec<u32> = Vec::with_capacity(6); let c = v.capacity(); std::mem::forget(v); c };
const L: usize = { let mut v: Vec<u32> = Vec::with_capacity(6); v.push(3); let c = v.len(); std::mem::forget(v); c };
fn main() { println!("{A}"); println!("{L}"); }
