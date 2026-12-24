#![deny(unreachable_patterns)]
fn main() { match 3u8 { 0..=9 => {} 5 => {} _ => {} } }
