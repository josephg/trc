// E0621
#![allow(warnings)]
fn u2<'a>(mut a: std::pin::Pin<&mut &'a [u8]>, b: &[u8]) { *a = b; } //~ ERROR
fn main() {}
