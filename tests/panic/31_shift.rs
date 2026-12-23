//! A check for overflow of the program, though the code around it is of the library, which has none.
use std::hint::black_box as b;
fn main() { let n = b(33u32); println!("{}", 1u32.wrapping_shl(n)); println!("{}", 1u32 << n); }
