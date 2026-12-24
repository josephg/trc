#![deny(unsafe_code)]
fn main() { let x = 1; println!("{}", unsafe { *&raw const x }); }
