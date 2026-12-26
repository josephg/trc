// E0506
use std::ops::*; use std::collections::BTreeMap;
fn f() { let mut x = 1; let y = 2; let r = &x..&y; x = 3; drop(r); } //~ E0506
fn main() {}
