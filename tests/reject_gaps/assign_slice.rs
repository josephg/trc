// rustc: error[E0005]: refutable pattern in assignment
fn main() { let mut a = 1; let s: &[u8] = &[1, 2]; [a, _] = *s; }
