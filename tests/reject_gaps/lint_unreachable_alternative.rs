#![deny(unreachable_patterns)]
fn main() { match (3u8, 4u8) { (1 | 2 | 1, _) => {} _ => {} } }
