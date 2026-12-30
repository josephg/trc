fn a(#[inline] x: u8) {} //~ ERROR
fn b(#[nothing] x: u8) {} //~ ERROR
fn c(#[allow(unused)] x: u8) {}
fn main() {}
