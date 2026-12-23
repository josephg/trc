//! A check for overflow of the program, though the code around it is of the library, which has none.
use std::hint::black_box as b;
fn main() { println!("{}", b(i32::MIN).abs()); }
