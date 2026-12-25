// E0597
#![allow(warnings)]
fn u4(mut a: std::pin::Pin<&mut &[u8]>, n: usize) { let b = [1u8]; *a = &b[n..]; } //~ ERROR
fn main() {}
