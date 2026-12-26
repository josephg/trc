// Where a lint gets its level from: an attribute, a group, itself. Said once for each.
#![deny(unused)]
#![deny(non_camel_case_types)]
#![warn(non_snake_case)]
struct lower_case;
pub fn f(a: u8) {
    let b = 1;
    let _: u8 = 255 + 1;
    let _ = 1u8 << 8;
    let _: lower_case = lower_case;
}
#[allow(dead_code)]
fn BadName() {}
fn main() {}
