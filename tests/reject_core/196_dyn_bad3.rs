// E0308
fn num(n: usize) { let _ = n; }
struct W<T: ?Sized>(T); fn main() { let e = Some(&[1u8, 2]); let c: Option<&[u8]> = e; }
