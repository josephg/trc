use core::primitive::{i32 as c_int, u8 as b}; type R = unsafe extern "C" fn(*mut u8) -> u8;
fn main() { let x: c_int = 5; let y: b = 6; let z: core::primitive::bool = true; println!("{x} {y} {z} {}", core::mem::size_of::<R>() == core::mem::size_of::<usize>()); }
