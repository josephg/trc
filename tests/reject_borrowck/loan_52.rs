// E0499
#![allow(warnings)]
fn f52(f: &mut std::fmt::Formatter<'_>) { let a = &mut *f; let b = f.write_str("a"); a.write_str("b").unwrap(); drop(b); } //~ ERROR
fn main() {}
