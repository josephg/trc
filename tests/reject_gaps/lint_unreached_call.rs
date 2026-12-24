#![deny(unreachable_code)]
fn leave() -> ! { std::process::exit(3) }
fn add(a: u8, b: u8) -> u8 { a + b }
fn main() { println!("{}", add(1, leave())); }
