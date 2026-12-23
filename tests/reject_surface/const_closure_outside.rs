#![feature(const_closures)]
fn main() { let f = const |x: u8| x; f(1); }
