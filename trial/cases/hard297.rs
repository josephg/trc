use lab::*; fn inc(n: &mut u8) -> &mut u8 { *n += 1; n } fn two(a: &mut u8, b: u8) { *a += b }
fn main() { let mut n = 1; *inc(inc(&mut n)) += 10; show!(n); let r = &mut n; two(r, 1); two(r, *r); let q = &mut *r; *q += 1; show!(*r); let mut t = (1, 2); let (a, b) = (&mut t.0, &mut t.1); let c = *a; *a = *b; *b = c; show!(t.0, t.1); }
