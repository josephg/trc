// E0057
fn num(n: usize) { let _ = n; }
fn main() { let f: &dyn Fn(usize) -> usize = &|x| x; f(); }
