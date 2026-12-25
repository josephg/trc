// E0499
#![allow(warnings)]
fn f48(s: &mut String) -> usize { let r = &mut *s; s.push('a'); r.len() } //~ ERROR
fn main() {}
