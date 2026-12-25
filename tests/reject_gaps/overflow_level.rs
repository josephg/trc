// The level of the lint where the literal stands decides, not whether the crate allows it somewhere.
#![allow(dead_code)]

#[allow(overflowing_literals)]
fn a() -> u8 {
    256
}

fn b() -> u8 {
    257 //~ ERROR literal out of range for `u8`
}

fn main() {}
