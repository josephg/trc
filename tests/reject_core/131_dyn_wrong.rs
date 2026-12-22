// E0631
fn num(n: usize) { let _ = n; }
fn main() { let f: &dyn Fn(usize) = &|x: u8| {}; }
