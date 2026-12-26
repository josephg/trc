// E0621
use std::ops::*; use std::collections::BTreeMap;
fn i<'a>(x: &'a u8, y: &u8) -> RangeInclusive<&'a u8> { x..=y } //~ lifetime
fn main() {}
