//! A check for overflow of the program, though the code around it is of the library, which has none.
use std::hint::black_box as b;
fn main() { let l = [200u8, 50, b(6)]; println!("{}", l.iter().fold(0u8, |a, x| a + x)); }
