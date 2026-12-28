use lab::*; fn swap(a: &mut u8, b: &mut u8) { let t = *a; *a = *b; *b = t; }
fn main() { let mut t = (1, 2); swap(&mut t.0, &mut t.1); show!(t.0, t.1); }
