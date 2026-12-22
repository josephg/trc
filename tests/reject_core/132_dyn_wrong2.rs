// E0594
fn num(n: usize) { let _ = n; }
fn main() { let mut n = 0; let f: &dyn Fn() = &|| n += 1; }
