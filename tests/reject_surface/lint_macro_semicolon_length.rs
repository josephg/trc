#![deny(semicolon_in_expressions_from_macros)] macro_rules! n { () => { 0; } } fn main() { let _: [u8; n!()] = []; }
