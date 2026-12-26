// E0597
use std::ops::*; use std::collections::BTreeMap;
fn e() { let r; { let x = 1; r = ..=&x; } drop(r); } //~ E0597
fn main() {}
