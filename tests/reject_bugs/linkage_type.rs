#![feature(linkage)]
extern "C" { #[linkage = "extern_weak"] static X: i32; }
fn main() {}
