#![deny(unreachable_code)]
fn pair() -> (u8, u8) { (return (1, 2), 3) }
fn main() { println!("{:?}", pair()); }
