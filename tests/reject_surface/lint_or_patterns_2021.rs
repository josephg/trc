// flags: --edition 2018
#![deny(rust_2021_incompatible_or_patterns)] macro_rules! a { ($($x:pat)|+) => {} } fn main() { a!(1 | 2); }
