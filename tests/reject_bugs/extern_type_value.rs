#![feature(extern_types)]
extern "C" { type A; }
fn main() { let x: &A = unsafe { &*(1usize as *const A) }; std::mem::size_of_val(x); }
